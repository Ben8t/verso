import { readFile, writeFile, rename, open, mkdir } from "node:fs/promises";
import { dirname, join, basename } from "node:path";
import { homedir } from "node:os";
import { randomUUID } from "node:crypto";

export type ServerConfig = {
  /** Key in `mcpServers`, shown as the source's name. */
  name: string;
  id: string;
  transport: "stdio" | "http";
  url?: string;
  headers?: Record<string, string>;
  command?: string;
  args?: string[];
  env?: Record<string, string>;
  cwd?: string;
  enabled: boolean;
  /** What the writer uses this source for; added to the Margin prompt. */
  hint?: string;
};

type Raw = { mcpServers?: Record<string, Record<string, unknown>>; [key: string]: unknown };

const strings = (value: unknown): string[] | undefined =>
  Array.isArray(value) && value.every(v => typeof v === "string") ? value as string[] : undefined;
const record = (value: unknown): Record<string, string> | undefined =>
  value && typeof value === "object" && !Array.isArray(value) && Object.values(value).every(v => typeof v === "string")
    ? value as Record<string, string> : undefined;

/** One entry of a Claude-style `mcpServers` map, or undefined if it has neither a URL nor a command. */
export function readEntry(name: string, entry: Record<string, unknown>): Omit<ServerConfig, "id" | "enabled"> | undefined {
  if (typeof entry.url === "string") {
    const type = entry.type;
    if (type !== undefined && type !== "http" && type !== "streamable-http" && type !== "sse") return undefined;
    return { name, transport: "http", url: entry.url, headers: record(entry.headers) };
  }
  if (typeof entry.command === "string" && entry.command.trim()) {
    return { name, transport: "stdio", command: entry.command, args: strings(entry.args) ?? [], env: record(entry.env), cwd: typeof entry.cwd === "string" ? entry.cwd : undefined };
  }
  return undefined;
}

/** `mcp.json`, owned by the helper. Unknown fields survive rewrites; a broken file is never overwritten. */
export class ConfigStore {
  raw: Raw = { mcpServers: {} };
  error: string | undefined;
  readonly file: string;
  constructor(file: string) { this.file = file; }

  async load() {
    let text: string;
    try { text = await readFile(this.file, "utf8"); }
    catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") { this.raw = { mcpServers: {} }; this.error = undefined; return; }
      throw error;
    }
    try {
      const data: unknown = JSON.parse(text);
      if (!data || typeof data !== "object" || Array.isArray(data)) throw new Error("the top level is not an object");
      const raw = data as Raw;
      if (raw.mcpServers !== undefined && (typeof raw.mcpServers !== "object" || Array.isArray(raw.mcpServers))) throw new Error("mcpServers is not an object");
      raw.mcpServers ??= {};
      this.raw = raw; this.error = undefined;
      // Give every entry a stable id; written back on the next save.
      for (const entry of Object.values(raw.mcpServers)) {
        const verso = (entry.verso && typeof entry.verso === "object" ? entry.verso : {}) as Record<string, unknown>;
        if (typeof verso.id !== "string") verso.id = randomUUID();
        entry.verso = verso;
      }
    } catch (error) {
      this.error = `mcp.json could not be read: ${error instanceof Error ? error.message : String(error)}. It was left untouched.`;
      this.raw = { mcpServers: {} };
    }
  }

  servers(): ServerConfig[] {
    return Object.entries(this.raw.mcpServers ?? {}).flatMap(([name, entry]) => {
      const base = readEntry(name, entry);
      if (!base) return [];
      const verso = entry.verso as Record<string, unknown>;
      return [{ ...base, id: verso.id as string, enabled: verso.enabled !== false, hint: typeof verso.hint === "string" ? verso.hint : undefined }];
    });
  }

  server(id: string) { return this.servers().find(s => s.id === id); }

  private entry(id: string): [string, Record<string, unknown>] | undefined {
    return Object.entries(this.raw.mcpServers ?? {}).find(([, e]) => (e.verso as { id?: string } | undefined)?.id === id);
  }

  private uniqueName(wanted: string) {
    const base = wanted.replace(/[^\p{L}\p{N} ._-]/gu, "").trim().slice(0, 40) || "source";
    let name = base;
    for (let i = 2; this.raw.mcpServers?.[name]; i++) name = `${base} ${i}`;
    return name;
  }

  add(entry: Record<string, unknown>, name: string, enabled: boolean): ServerConfig {
    this.assertWritable();
    const id = randomUUID();
    const key = this.uniqueName(name);
    this.raw.mcpServers![key] = { ...entry, verso: { ...(entry.verso as object | undefined), id, enabled } };
    return this.server(id)!;
  }

  update(id: string, change: { enabled?: boolean }) {
    this.assertWritable();
    const found = this.entry(id);
    if (!found) throw new Error("This source no longer exists");
    const verso = found[1].verso as Record<string, unknown>;
    if (change.enabled !== undefined) verso.enabled = change.enabled;
    return this.server(id)!;
  }

  remove(id: string) {
    this.assertWritable();
    const found = this.entry(id);
    if (found) delete this.raw.mcpServers![found[0]];
  }

  private assertWritable() {
    if (this.error) throw new Error("Fix or remove mcp.json before changing sources here.");
  }

  async save() {
    this.assertWritable();
    await mkdir(dirname(this.file), { recursive: true });
    const temp = `${this.file}.${process.pid}.tmp`;
    const handle = await open(temp, "w", 0o600);
    try { await handle.writeFile(JSON.stringify(this.raw, null, 2) + "\n"); await handle.sync(); }
    finally { await handle.close(); }
    await rename(temp, this.file);
  }
}

/** Split a command line on spaces, keeping quoted parts together. */
export function splitCommand(line: string): string[] {
  const parts: string[] = []; let current = ""; let quote: string | null = null; let started = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i]!;
    if (quote) { if (c === quote) quote = null; else if (c === "\\" && quote === '"' && i + 1 < line.length) current += line[++i]; else current += c; }
    else if (c === '"' || c === "'") { quote = c; started = true; }
    else if (c === "\\" && i + 1 < line.length) { current += line[++i]; started = true; }
    else if (/\s/.test(c)) { if (started || current) { parts.push(current); current = ""; started = false; } }
    else { current += c; started = true; }
  }
  if (quote) throw new Error("A quote is not closed");
  if (started || current) parts.push(current);
  return parts;
}

/** "Add source" input: a URL, or a command line. Returns the `mcpServers` entry and a name for it. */
export function parseSourceInput(input: string): { entry: Record<string, unknown>; name: string } {
  const text = input.trim();
  if (!text) throw new Error("Paste a server URL or a command");
  if (/^https?:\/\//i.test(text)) {
    let url: URL;
    try { url = new URL(text); } catch { throw new Error("This URL is not valid"); }
    const loopback = ["127.0.0.1", "localhost", "[::1]"].includes(url.hostname);
    if (url.protocol !== "https:" && !loopback) throw new Error("Remote sources must use https://");
    const host = url.hostname.replace(/^(www|mcp|api)\./, "");
    return { entry: { type: "http", url: url.toString() }, name: loopback ? `localhost ${url.port}`.trim() : host.split(".")[0] || host };
  }
  const [command, ...args] = splitCommand(text);
  if (!command) throw new Error("Paste a server URL or a command");
  // The package or script that is the server: `npx -y @acme/notes-mcp` → notes, `node ~/x/blogs/server.ts` → blogs.
  const target = [...args].reverse().find(a => !a.startsWith("-")) ?? command;
  let named = target;
  if (/[/\\]/.test(target) && !target.startsWith("@")) {
    const parts = target.split(/[/\\]/).filter(Boolean);
    const file = (parts.at(-1) ?? "").replace(/\.[a-z]+$/i, "");
    named = /^(index|main|server|cli|dist|build|src)$/i.test(file) ? parts.filter(p => !/^(index|main|server|cli|dist|build|src)(\.[a-z]+)?$/i.test(p)).at(-1) ?? file : file;
  }
  const name = named.replace(/^@[^/]+\//, "").replace(/@[^@]*$/, "").replace(/[-_]?mcp([-_]server)?$/i, "").replace(/^mcp[-_]/i, "").replace(/[-_]server$/i, "") || basename(command);
  return { entry: { command, args }, name };
}

export type ImportCandidate = { key: string; name: string; origin: string; transport: "stdio" | "http"; detail: string; entry: Record<string, unknown> };

/** Servers configured in Claude Desktop and Claude Code that this store doesn't have yet. */
export async function importCandidates(store: ConfigStore, home = homedir()): Promise<ImportCandidate[]> {
  const sources: { origin: string; file: string; pick: (data: Record<string, unknown>) => [string, Record<string, Record<string, unknown>>][] }[] = [
    { origin: "Claude Desktop", file: join(home, "Library", "Application Support", "Claude", "claude_desktop_config.json"),
      pick: data => [["", (data.mcpServers ?? {}) as Record<string, Record<string, unknown>>]] },
    { origin: "Claude Code", file: join(home, ".claude.json"),
      pick: data => [["", (data.mcpServers ?? {}) as Record<string, Record<string, unknown>>],
        ...Object.entries((data.projects ?? {}) as Record<string, { mcpServers?: Record<string, Record<string, unknown>> }>)
          .map(([project, p]) => [basename(project), p.mcpServers ?? {}] as [string, Record<string, Record<string, unknown>>])] },
  ];
  const existing = store.servers().map(s => s.url ?? [s.command, ...(s.args ?? [])].join(" "));
  const seen = new Set<string>();
  const found: ImportCandidate[] = [];
  for (const source of sources) {
    let data: Record<string, unknown>;
    try { data = JSON.parse(await readFile(source.file, "utf8")); } catch { continue; }
    for (const [project, servers] of source.pick(data)) {
      if (!servers || typeof servers !== "object") continue;
      for (const [name, entry] of Object.entries(servers)) {
        if (!entry || typeof entry !== "object") continue;
        const parsed = readEntry(name, entry);
        if (!parsed) continue;
        const identity = parsed.url ?? [parsed.command, ...(parsed.args ?? [])].join(" ");
        if (existing.includes(identity) || seen.has(identity)) continue;
        seen.add(identity);
        let detail: string;
        try { detail = parsed.url ? new URL(parsed.url).host : basename(parsed.command!); } catch { detail = "invalid URL"; }
        found.push({ key: `${source.origin}:${project}:${name}`, name, origin: project ? `${source.origin} · ${project}` : source.origin, transport: parsed.transport, detail, entry });
      }
    }
  }
  return found;
}
