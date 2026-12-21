import { createInterface } from "node:readline";
import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import { homedir } from "node:os";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { createModels, type Credential, type CredentialStore } from "@earendil-works/pi-ai";
import { openaiCodexProvider } from "@earendil-works/pi-ai/providers/openai-codex";
import { openRuntime, isLabTask } from "./runtime.ts";
import { runMargin } from "./margin.ts";
import { ConfigStore } from "./mcp/config.ts";
import { SourceManager } from "./mcp/manager.ts";
import { KeychainSecrets, MemorySecrets } from "./mcp/keychain.ts";

const exec = promisify(execFile);
const debug = process.env.VERSO_DEBUG ? (...parts: unknown[]) => process.stderr.write(`[helper] ${parts.map(p => typeof p === "string" ? p : JSON.stringify(p)).join(" ")}\n`) : () => {};
const emit = (value: object) => {
  if ("id" in value) debug("reply", (value as { id: unknown }).id, "error" in value ? (value as { error: unknown }).error : "ok");
  process.stdout.write(JSON.stringify(value) + "\n");
};
// One app process owns this store. OAuth refresh is serialized with login/logout.
class KeychainStore implements CredentialStore {
  private queue: Promise<unknown> = Promise.resolve();
  private locked<T>(fn: () => Promise<T>): Promise<T> {
    const result = this.queue.then(fn); this.queue = result.catch(() => {}); return result;
  }
  async read(id: string): Promise<Credential | undefined> {
    try { const { stdout } = await exec("/usr/bin/security", ["find-generic-password", "-s", "app.verso.providers", "-a", id, "-w"]); return JSON.parse(stdout); }
    catch (error) { if ((error as {code?: number}).code === 44) return undefined; throw new Error("Could not read the Verso credential from Keychain"); }
  }
  async list() { return (await this.read("openai-codex")) ? [{providerId:"openai-codex", type:"oauth" as const}] : []; }
  modify(id: string, fn: (credential: Credential | undefined) => Promise<Credential | undefined>) {
    return this.locked(async () => {
      const current = await this.read(id); const next = await fn(current);
      if (next) await exec("/usr/bin/security", ["add-generic-password", "-U", "-s", "app.verso.providers", "-a", id, "-w", JSON.stringify(next)]);
      return next ?? current;
    });
  }
  delete(id: string) { return this.locked(async () => { if (await this.read(id)) await exec("/usr/bin/security", ["delete-generic-password", "-s", "app.verso.providers", "-a", id]); }); }
}

const directory = process.env.VERSO_DATA_DIR ?? join(homedir(), "Library", "Application Support", "Verso");
await mkdir(directory, { recursive: true });
const models = createModels({ credentials: new KeychainStore() });
models.setProvider(openaiCodexProvider());
const catalog = models.getModels("openai-codex");
const preferred = process.env.VERSO_MODEL ?? (catalog.find(m => m.id === "gpt-5.4") ?? catalog[0])?.id;
if (!preferred) throw new Error("No Codex model is available");
const runtimes = new Map<string, Awaited<ReturnType<typeof openRuntime>>>();
let login: AbortController | undefined;
const prompts = new Map<string, (value: string) => void>();
let generating = false;

// Margin: its own model, its own run, never behind the writing lock.
const MARGIN_DEFAULT = "gpt-6-luna";
const modelIds = catalog.map(m => m.id);
function marginModel(requested: unknown) {
  const env = process.env.VERSO_MARGIN_MODEL;
  if (env) return env;
  if (typeof requested === "string" && modelIds.includes(requested)) return requested;
  return modelIds.includes(MARGIN_DEFAULT) ? MARGIN_DEFAULT : modelIds.find(id => id.includes("luna")) ?? preferred!;
}
let margin: AbortController | undefined;
const sources = new SourceManager({
  config: new ConfigStore(join(directory, "mcp.json")),
  secrets: process.env.VERSO_MCP_SECRETS === "memory" ? new MemorySecrets() : new KeychainSecrets(),
  onChange: servers => emit({ event: "sources", servers }),
  openUrl: url => { emit({ event: "auth_url", url: url.toString() }); emit({ event: "notice", message: "Finish signing in to the source in your browser" }); },
});
const sourcesStarted = sources.start().catch(error => emit({ event: "notice", message: `Sources could not start: ${error instanceof Error ? error.message : String(error)}` }));
const sourceId = (request: any) => { if (typeof request.serverId !== "string") throw new Error("Invalid source"); return request.serverId as string; };

async function handle(request: any) {
  const id = request.id;
  debug("request", request.method, id);
  try {
    switch (request.method) {
      case "status": emit({ id, result: { signedIn: !!(await models.checkAuth("openai-codex")), model: preferred } }); break;
      case "login": {
        if (login) throw new Error("Sign-in is already open");
        login = new AbortController();
        try {
          await models.login("openai-codex", "oauth", {
            signal: login.signal,
            notify(event) { if (event.type === "auth_url") { emit({ event: "auth_url", url: event.url }); } else if (event.type === "device_code") { emit({ event: "auth_url", url: event.verificationUri }); emit({ event: "notice", message: `Enter code ${event.userCode} in your browser` }); } },
            async prompt(prompt) {
              if (prompt.type === "select") return prompt.options.find(o => o.id === "browser")?.id ?? prompt.options[0]!.id;
              const promptId = crypto.randomUUID();
              return new Promise<string>((resolve, reject) => {
                prompts.set(promptId, resolve);
                const abort = () => { prompts.delete(promptId); reject(new Error("Sign-in cancelled")); };
                if (prompt.signal?.aborted) return abort();
                prompt.signal?.addEventListener("abort", abort, { once: true });
                emit({ event: "auth_prompt", promptId, message: prompt.message });
              });
            },
          });
          emit({ id, result: { signedIn: true, model: preferred } });
        } finally { login = undefined; prompts.clear(); }
        break;
      }
      case "auth_reply": prompts.get(request.promptId)?.(request.value); prompts.delete(request.promptId); emit({id,result:{}}); break;
      case "cancel": login?.abort(); await Promise.all([...runtimes.values()].map(r => r.cancel())); emit({id,result:{}}); break;
      case "logout": if (generating || login) throw new Error("Cancel the current request before signing out"); await models.logout("openai-codex"); emit({ id, result: { signedIn: false, model: preferred } }); break;
      case "suggest":
      case "lab": {
        if (generating) throw new Error("A writing request is already running");
        const lab = request.method === "lab";
        if (!/^[a-zA-Z0-9-]{1,80}$/.test(request.documentId) || typeof request.text !== "string" || !request.text.trim() || request.text.length > 200000 || (!lab && (typeof request.selected !== "string" || !request.selected.trim()))) throw new Error("Invalid writing request");
        if (lab && (!isLabTask(request.task) || (request.task === "trim" && ![10,20,30,50].includes(request.reduction)))) throw new Error("Invalid Lab request");
        generating = true;
        try {
          if (!(await models.checkAuth("openai-codex"))) throw new Error("Sign in with ChatGPT first");
          const key = `${request.documentId}${lab ? "-lab" : ""}`;
          let runtime = runtimes.get(key);
          if (!runtime) { runtime = await openRuntime(join(directory, `agent-${key}.sqlite`), models, {provider:"openai-codex", modelId:preferred}, lab ? "lab" : "alternatives"); runtimes.set(key, runtime); }
          emit({ id, result: lab ? await runtime.lab(String(id), request.text, request.task, request.reduction) : { alternatives: await runtime.suggest(String(id), request.text, request.selected, request.instruction ?? "") } });
        } finally { generating = false; }
        break;
      }
      case "sources.list": await sourcesStarted; emit({ id, result: { servers: sources.views(), models: modelIds, defaultModel: MARGIN_DEFAULT, envModel: process.env.VERSO_MARGIN_MODEL ?? null, configError: sources.configError ?? null, configFile: join(directory, "mcp.json") } }); break;
      case "sources.add": await sourcesStarted; if (typeof request.input !== "string") throw new Error("Paste a server URL or a command"); emit({ id, result: { server: await sources.add(request.input) } }); break;
      case "sources.update": emit({ id, result: { server: await sources.update(sourceId(request), { enabled: typeof request.enabled === "boolean" ? request.enabled : undefined }) } }); break;
      case "sources.remove": await sources.remove(sourceId(request)); emit({ id, result: {} }); break;
      case "sources.sign_in": await sources.signIn(sourceId(request)); emit({ id, result: {} }); break;
      case "sources.sign_in_cancel": sources.cancelSignIn(typeof request.serverId === "string" ? request.serverId : undefined); emit({ id, result: {} }); break;
      case "sources.sign_out": await sources.signOut(sourceId(request)); emit({ id, result: {} }); break;
      case "sources.reload": await sources.reload(); emit({ id, result: {} }); break;
      case "sources.import_candidates": emit({ id, result: { candidates: (await sources.candidates()).map(({ entry: _, ...c }) => c) } }); break;
      case "sources.import": if (typeof request.key !== "string") throw new Error("Invalid source"); emit({ id, result: { server: await sources.import(request.key) } }); break;
      case "margin": {
        if (typeof request.text !== "string" || !request.text.trim() || request.text.length > 200000 || !Number.isInteger(request.paragraph)) throw new Error("Invalid Margin request");
        margin?.abort();
        const controller = new AbortController();
        margin = controller;
        try {
          if (!(await models.checkAuth("openai-codex"))) throw new Error("Sign in with ChatGPT to use Margin");
          await sourcesStarted;
          await sources.settled();
          if (controller.signal.aborted) throw new Error("cancelled");
          const result = await runMargin({ models, model: { provider: "openai-codex", modelId: marginModel(request.model) }, sources, text: request.text, paragraph: request.paragraph, signal: controller.signal, requestId: String(id) });
          emit({ id, result: { margin: result } });
        } finally { if (margin === controller) margin = undefined; }
        break;
      }
      case "margin.cancel": margin?.abort(); emit({ id, result: {} }); break;
      default: throw new Error("Unknown agent method");
    }
  } catch (error) { emit({ id, error: error instanceof Error ? error.message : String(error) }); }
}

const input = createInterface({ input: process.stdin });
input.on("line", line => { try { void handle(JSON.parse(line)); } catch { emit({error:"Invalid JSON request"}); } });
input.on("close", async () => { login?.abort(); margin?.abort(); await Promise.all([...runtimes.values()].map(r => r.close())); await sources.close().catch(() => {}); process.exit(0); });
emit({ event: "ready" });
