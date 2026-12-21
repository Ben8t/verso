import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { homedir } from "node:os";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { StreamableHTTPClientTransport, StreamableHTTPError } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { UnauthorizedError } from "@modelcontextprotocol/sdk/client/auth.js";
import type { Transport } from "@modelcontextprotocol/sdk/shared/transport.js";
import { ToolListChangedNotificationSchema, type CallToolResult, type Tool } from "@modelcontextprotocol/sdk/types.js";
import { ConfigStore, importCandidates, parseSourceInput, type ImportCandidate, type ServerConfig } from "./config.ts";
import { SourceAuth } from "./oauth.ts";
import type { SecretStore } from "./keychain.ts";

export type Status = "off" | "connecting" | "connected" | "needs_sign_in" | "error";
export type ServerView = {
  id: string; name: string; transport: "stdio" | "http"; where: string; enabled: boolean;
  status: Status; detail?: string; oauth: boolean; tools: string[]; readTools: number;
};
export type SourceTool = { server: ServerConfig; instructions?: string; tool: Tool };

const WRITE_VERBS = new Set("create update delete remove write save upsert send post put patch insert add set move archive edit publish reply submit merge close assign comment".split(" "));
const READ_VERBS = new Set("get list search find read fetch lookup query describe show view browse recall retrieve count".split(" "));
/** Margin only ever gets tools that read. */
export function isReadTool(tool: Tool) {
  const a = tool.annotations;
  if (a?.destructiveHint === true) return false;
  if (a?.readOnlyHint === true) return true;
  // createIssue, create_issue, github.create-issue → words.
  const words = tool.name.replace(/([a-z])([A-Z])/g, "$1_$2").toLowerCase().split(/[_\-.\s]+/).filter(Boolean);
  // The first verb decides: get_post reads, github_create_issue writes. No verb at all: treated as a read.
  const verb = words.find(w => READ_VERBS.has(w) || WRITE_VERBS.has(w));
  return !verb || READ_VERBS.has(verb);
}

const BACKOFF = [5_000, 30_000, 300_000];
const CONNECT_TIMEOUT = 10_000;

let loginPath: Promise<string | undefined> | undefined;
/** Apps opened from Finder get a minimal PATH; ask the login shell once for the writer's own. */
function resolvePath() {
  return loginPath ??= promisify(execFile)(process.env.SHELL || "/bin/zsh", ["-ilc", 'printf "%s" "$PATH"'], { timeout: 2000 })
    .then(r => r.stdout.trim().split("\n").pop() || undefined, () => undefined);
}

class Connection {
  client: Client | undefined;
  status: Status = "off";
  detail: string | undefined;
  tools: Tool[] = [];
  instructions: string | undefined;
  auth: SourceAuth | undefined;
  /** The server asked for OAuth, now or before (it has tokens). */
  usesOAuth = false;
  stderr: string[] = [];
  attempt = 0;
  retry: NodeJS.Timeout | undefined;
  generation = 0;
  config: ServerConfig;
  constructor(config: ServerConfig) { this.config = config; }
}

export type ManagerOptions = {
  config: ConfigStore;
  secrets: SecretStore;
  /** Status changes, as the full list. */
  onChange: (servers: ServerView[]) => void;
  /** A URL the writer must open to sign in. */
  openUrl: (url: URL) => void;
  /** Tests: build the transport for a server instead of stdio/HTTP. */
  transport?: (config: ServerConfig, auth: SourceAuth | undefined) => Transport | Promise<Transport>;
  fetchFn?: (input: string | URL, init?: RequestInit) => Promise<Response>;
  home?: string;
};

export class SourceManager {
  private connections = new Map<string, Connection>();
  private signIns = new Map<string, AbortController>();
  private closed = false;
  private readonly options: ManagerOptions;
  constructor(options: ManagerOptions) { this.options = options; }

  async start() {
    await this.options.config.load();
    this.sync();
  }

  views(): ServerView[] {
    return this.options.config.servers().map(config => {
      const c = this.connections.get(config.id);
      let where = "Local";
      if (config.url) { try { where = new URL(config.url).host; } catch { where = config.url; } }
      return {
        id: config.id, name: config.name, transport: config.transport, where, enabled: config.enabled,
        status: c?.status ?? "off", detail: c?.detail, oauth: c?.usesOAuth ?? false,
        tools: c?.tools.map(t => t.name) ?? [], readTools: c?.tools.filter(isReadTool).length ?? 0,
      };
    });
  }
  get configError() { return this.options.config.error; }

  /** Wait, at most `ms`, for sources that are still connecting, so a run right after launch sees their tools. */
  async settled(ms = 3000) {
    const end = Date.now() + ms;
    while ([...this.connections.values()].some(c => c.config.enabled && c.status === "connecting") && Date.now() < end) {
      await new Promise(r => setTimeout(r, 50));
    }
  }

  /** Read tools of every connected source, for Margin. */
  readTools(): SourceTool[] {
    return [...this.connections.values()]
      .filter(c => c.status === "connected" && c.config.enabled)
      .flatMap(c => c.tools.filter(isReadTool).map(tool => ({ server: c.config, instructions: c.instructions, tool })));
  }

  async call(serverId: string, name: string, args: Record<string, unknown>, options: { signal?: AbortSignal; timeoutMs?: number } = {}): Promise<CallToolResult> {
    const c = this.connections.get(serverId);
    if (!c?.client || c.status !== "connected") throw new Error(`${c?.config.name ?? "This source"} is not connected`);
    const tool = c.tools.find(t => t.name === name);
    if (!tool || !isReadTool(tool)) throw new Error(`${name} is not a read tool of ${c.config.name}`);
    try {
      return await c.client.callTool({ name, arguments: args }, undefined, { signal: options.signal, timeout: options.timeoutMs ?? 8000 }) as CallToolResult;
    } catch (error) {
      if (error instanceof UnauthorizedError || c.auth?.needsSignIn) { this.setStatus(c, "needs_sign_in", "Sign in again to use this source"); }
      throw error;
    }
  }

  async add(input: string) {
    const { entry, name } = parseSourceInput(input);
    const server = this.options.config.add(entry, name, true);
    await this.options.config.save();
    this.sync();
    return this.view(server.id);
  }
  async update(id: string, change: { enabled?: boolean }) {
    this.options.config.update(id, change);
    await this.options.config.save();
    this.sync();
    return this.view(id);
  }
  async remove(id: string) {
    const c = this.connections.get(id);
    this.signIns.get(id)?.abort();
    this.options.config.remove(id);
    await this.options.config.save();
    if (c) await this.disconnect(c);
    this.connections.delete(id);
    await new SourceAuth(id, this.options.secrets).forget();
    this.emit();
  }
  async reload() {
    await this.options.config.load();
    for (const c of this.connections.values()) await this.disconnect(c);
    this.connections.clear();
    this.sync();
  }
  candidates(): Promise<ImportCandidate[]> { return importCandidates(this.options.config, this.options.home); }
  async import(key: string) {
    const candidate = (await this.candidates()).find(c => c.key === key);
    if (!candidate) throw new Error("This source is no longer available to import");
    const server = this.options.config.add(candidate.entry, candidate.name, false);
    await this.options.config.save();
    this.sync();
    return this.view(server.id);
  }

  async signIn(id: string) {
    const c = this.connections.get(id);
    if (!c?.config.url) throw new Error("Only remote sources sign in");
    this.signIns.get(id)?.abort();
    const controller = new AbortController();
    this.signIns.set(id, controller);
    c.auth ??= new SourceAuth(id, this.options.secrets);
    try {
      await c.auth.signIn(c.config.url, { openUrl: this.options.openUrl, signal: controller.signal, fetchFn: this.options.fetchFn, serverName: c.config.name });
    } finally { if (this.signIns.get(id) === controller) this.signIns.delete(id); }
    c.attempt = 0;
    await this.connect(c);
  }
  cancelSignIn(id?: string) {
    for (const [key, controller] of this.signIns) if (!id || key === id) controller.abort();
  }
  async signOut(id: string) {
    const c = this.connections.get(id);
    if (!c) return;
    await (c.auth ??= new SourceAuth(id, this.options.secrets)).signOut();
    await this.disconnect(c);
    c.usesOAuth = true;
    this.setStatus(c, "needs_sign_in");
  }

  async close() {
    this.closed = true;
    this.cancelSignIn();
    await Promise.all([...this.connections.values()].map(c => this.disconnect(c)));
  }

  private view(id: string) { return this.views().find(v => v.id === id)!; }
  private emit() { if (!this.closed) this.options.onChange(this.views()); }
  private setStatus(c: Connection, status: Status, detail?: string) {
    c.status = status; c.detail = detail; this.emit();
  }

  /** Bring connections in line with the config. */
  private sync() {
    const servers = this.options.config.servers();
    for (const [id, c] of this.connections) {
      if (!servers.some(s => s.id === id)) { void this.disconnect(c); this.connections.delete(id); }
    }
    for (const server of servers) {
      let c = this.connections.get(server.id);
      const changed = c && JSON.stringify({ ...c.config, enabled: 0, name: 0, hint: 0 }) !== JSON.stringify({ ...server, enabled: 0, name: 0, hint: 0 });
      if (c && changed) { void this.disconnect(c); this.connections.delete(server.id); c = undefined; }
      if (!c) { c = new Connection(server); this.connections.set(server.id, c); }
      const wasEnabled = c.config.enabled;
      c.config = server;
      if (!server.enabled) { if (c.status !== "off") { void this.disconnect(c); this.setStatus(c, "off"); } }
      else if (!wasEnabled || c.status === "off" || changed) { c.attempt = 0; void this.connect(c); }
    }
    this.emit();
  }

  private async disconnect(c: Connection) {
    c.generation++;
    clearTimeout(c.retry); c.retry = undefined;
    const client = c.client; c.client = undefined;
    c.tools = [];
    if (client) { try { await client.close(); } catch {} }
  }

  private async transportFor(c: Connection): Promise<Transport> {
    if (this.options.transport) return this.options.transport(c.config, c.auth);
    if (c.config.transport === "http") {
      const headers = c.config.headers ?? {};
      const fixedToken = Object.keys(headers).some(h => h.toLowerCase() === "authorization");
      if (!fixedToken) c.auth ??= new SourceAuth(c.config.id, this.options.secrets);
      return new StreamableHTTPClientTransport(new URL(c.config.url!), {
        authProvider: fixedToken ? undefined : c.auth,
        requestInit: { headers },
        fetch: this.options.fetchFn,
      });
    }
    const path = await resolvePath();
    const env: Record<string, string> = { HOME: process.env.HOME ?? homedir(), PATH: [path, process.env.PATH].filter(Boolean).join(":"), ...(c.config.env ?? {}) };
    const transport = new StdioClientTransport({ command: c.config.command!, args: c.config.args ?? [], env, cwd: c.config.cwd, stderr: "pipe" });
    transport.stderr?.on("data", (chunk: Buffer) => {
      c.stderr.push(...chunk.toString().split("\n").filter(Boolean));
      if (c.stderr.length > 50) c.stderr.splice(0, c.stderr.length - 50);
    });
    return transport;
  }

  private async connect(c: Connection) {
    if (this.closed || !c.config.enabled) return;
    await this.disconnect(c);
    const generation = c.generation;
    c.stderr = [];
    this.setStatus(c, "connecting");
    const client = new Client({ name: "Verso", version: "1" }, { capabilities: {} });
    try {
      const transport = await this.transportFor(c);
      let timer: NodeJS.Timeout | undefined;
      await Promise.race([
        client.connect(transport, { timeout: CONNECT_TIMEOUT }),
        new Promise((_, reject) => { timer = setTimeout(() => reject(new Error("The source did not answer in 10 seconds")), CONNECT_TIMEOUT); }),
      ]).finally(() => clearTimeout(timer));
      if (generation !== c.generation) { await client.close().catch(() => {}); return; }
      c.client = client;
      c.instructions = client.getInstructions()?.slice(0, 2000);
      client.onclose = () => {
        if (generation !== c.generation || this.closed) return;
        c.client = undefined;
        this.setStatus(c, "error", "The connection closed");
        this.scheduleRetry(c);
      };
      client.setNotificationHandler(ToolListChangedNotificationSchema, async () => {
        if (generation === c.generation) { c.tools = await this.listTools(client); this.emit(); }
      });
      c.tools = await this.listTools(client);
      c.usesOAuth = !!(await c.auth?.hasTokens());
      c.attempt = 0;
      this.setStatus(c, "connected", c.tools.some(isReadTool) ? undefined : "Margin can’t use this source: it has no read tools");
    } catch (error) {
      await client.close().catch(() => {});
      if (generation !== c.generation) return;
      if (error instanceof UnauthorizedError || c.auth?.needsSignIn) {
        c.usesOAuth = true;
        this.setStatus(c, "needs_sign_in", "Sign in to use this source");
        return;
      }
      this.setStatus(c, "error", this.explain(c, error));
      this.scheduleRetry(c);
    }
  }

  private async listTools(client: Client) {
    const tools: Tool[] = [];
    let cursor: string | undefined;
    do {
      const page = await client.listTools(cursor ? { cursor } : undefined);
      tools.push(...page.tools);
      cursor = page.nextCursor;
    } while (cursor && tools.length < 500);
    return tools;
  }

  private explain(c: Connection, error: unknown) {
    if (error instanceof StreamableHTTPError && (error.code === 404 || error.code === 405)) return "This server only supports the older SSE transport, which Verso doesn’t";
    const message = error instanceof Error ? error.message : String(error);
    if (/ENOENT/.test(message) && c.config.command) return `Command not found: ${c.config.command}`;
    const last = c.stderr.at(-1);
    return last ? `${message} · ${last}`.slice(0, 400) : message.slice(0, 400);
  }

  private scheduleRetry(c: Connection) {
    if (this.closed || !c.config.enabled) return;
    clearTimeout(c.retry);
    const delay = BACKOFF[Math.min(c.attempt, BACKOFF.length - 1)]!;
    c.attempt++;
    c.retry = setTimeout(() => { c.retry = undefined; void this.connect(c); }, delay);
    c.retry.unref?.();
  }
}
