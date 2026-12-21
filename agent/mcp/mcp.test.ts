import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm, readFile, writeFile, mkdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { InMemoryTransport } from "@modelcontextprotocol/sdk/inMemory.js";
import { ConfigStore, parseSourceInput, splitCommand, importCandidates } from "./config.ts";
import { SourceManager, isReadTool, type ServerView } from "./manager.ts";
import { MemorySecrets } from "./keychain.ts";
import { libraryServer } from "./fixtures/library-server.ts";
import { fakeOAuthServer, browse } from "./fixtures/fake-oauth.ts";

const temp = () => mkdtemp(join(tmpdir(), "verso-mcp-"));
const until = async (check: () => boolean, ms = 5000) => {
  const end = Date.now() + ms;
  while (!check()) { if (Date.now() > end) throw new Error("Timed out waiting"); await new Promise(r => setTimeout(r, 20)); }
};

test("mcp.json keeps unknown fields and leaves a broken file untouched", async () => {
  const dir = await temp();
  try {
    const file = join(dir, "mcp.json");
    await writeFile(file, JSON.stringify({ theme: "dark", mcpServers: { blogs: { command: "blogs-mcp", args: ["--x"], extra: 1 } } }));
    const store = new ConfigStore(file);
    await store.load();
    const [blogs] = store.servers();
    assert.equal(blogs!.name, "blogs");
    assert.equal(blogs!.enabled, true);
    store.update(blogs!.id, { enabled: false });
    await store.save();
    const saved = JSON.parse(await readFile(file, "utf8"));
    assert.equal(saved.theme, "dark");
    assert.equal(saved.mcpServers.blogs.extra, 1);
    assert.equal(saved.mcpServers.blogs.verso.enabled, false);
    assert.equal(saved.mcpServers.blogs.verso.id, blogs!.id);

    await writeFile(file, "{ not json");
    await store.load();
    assert.match(store.error!, /left untouched/);
    assert.throws(() => store.add({ url: "https://x.dev/mcp" }, "x", true));
    await assert.rejects(store.save());
    assert.equal(await readFile(file, "utf8"), "{ not json");
  } finally { await rm(dir, { recursive: true, force: true }); }
});

test("add-source input accepts URLs and command lines", () => {
  assert.deepEqual(parseSourceInput("https://mcp.reading.dev/mcp"), { entry: { type: "http", url: "https://mcp.reading.dev/mcp" }, name: "reading" });
  assert.equal(parseSourceInput("http://127.0.0.1:8765/mcp").entry.url, "http://127.0.0.1:8765/mcp");
  assert.throws(() => parseSourceInput("http://example.com/mcp"), /https/);
  assert.deepEqual(parseSourceInput("npx -y @acme/notes-mcp"), { entry: { command: "npx", args: ["-y", "@acme/notes-mcp"] }, name: "notes" });
  assert.deepEqual(splitCommand(`node "/Users/me/My Server/index.js" --dir 'a b'`), ["node", "/Users/me/My Server/index.js", "--dir", "a b"]);
  assert.throws(() => parseSourceInput("  "));
  assert.equal(parseSourceInput(`node "/Users/me/dev/blogs-mcp/dist/index.js"`).name, "blogs");
  assert.equal(parseSourceInput(`node /x/fixtures/library-server.ts`).name, "library");
  assert.equal(parseSourceInput(`uvx mcp-server-fetch`).name, "server-fetch");
});

test("import finds Claude servers that are not configured yet", async () => {
  const dir = await temp();
  try {
    await mkdir(join(dir, "Library", "Application Support", "Claude"), { recursive: true });
    await writeFile(join(dir, "Library", "Application Support", "Claude", "claude_desktop_config.json"), JSON.stringify({ mcpServers: { files: { command: "files-mcp" } } }));
    await writeFile(join(dir, ".claude.json"), JSON.stringify({ mcpServers: { takt: { type: "http", url: "https://takt.dev/mcp" } }, projects: { "/Users/me/dev/app": { mcpServers: { files: { command: "files-mcp" }, db: { command: "db-mcp", args: ["--ro"] } } } } }));
    const store = new ConfigStore(join(dir, "mcp.json"));
    await store.load();
    store.add({ type: "http", url: "https://takt.dev/mcp" }, "takt", true);
    const found = await importCandidates(store, dir);
    assert.deepEqual(found.map(c => [c.name, c.origin]), [["files", "Claude Desktop"], ["db", "Claude Code · app"]]);
  } finally { await rm(dir, { recursive: true, force: true }); }
});

test("write tools are never offered", () => {
  const tool = (name: string, annotations?: object) => ({ name, inputSchema: { type: "object" as const }, annotations });
  assert.equal(isReadTool(tool("search_posts")), true);
  assert.equal(isReadTool(tool("get_post")), true);
  assert.equal(isReadTool(tool("create_post")), false);
  assert.equal(isReadTool(tool("createIssue")), false);
  assert.equal(isReadTool(tool("addComment")), false);
  assert.equal(isReadTool(tool("address_lookup")), true);
  assert.equal(isReadTool(tool("post_message", { readOnlyHint: true })), true);
  assert.equal(isReadTool(tool("search", { destructiveHint: true })), false);
});

async function manager(dir: string, transport?: ConstructorParameters<typeof SourceManager>[0]["transport"], extra: Partial<ConstructorParameters<typeof SourceManager>[0]> = {}) {
  let views: ServerView[] = [];
  const opened: URL[] = [];
  const m = new SourceManager({ config: new ConfigStore(join(dir, "mcp.json")), secrets: new MemorySecrets(), onChange: v => { views = v; }, openUrl: u => { opened.push(u); }, transport, ...extra });
  await m.start();
  return { m, views: () => views, opened };
}

test("a source connects, lists read tools, answers calls and times out", async () => {
  const dir = await temp();
  const { server, searches } = libraryServer({ slow: 0 });
  try {
    const { m, views } = await manager(dir, async () => {
      const [client, srv] = InMemoryTransport.createLinkedPair();
      await server.connect(srv);
      return client;
    });
    const added = await m.add("npx library-mcp");
    await m.settled();
    assert.equal(views()[0]?.status, "connected", "settled waits for connecting sources");
    assert.equal(views()[0]!.readTools, 2);
    const tools = m.readTools();
    assert.deepEqual(tools.map(t => t.tool.name), ["search_posts", "get_post"]);
    assert.match(tools[0]!.instructions!, /reading library/);
    const result = await m.call(added.id, "search_posts", { query: "kubernetes" });
    assert.equal((result.structuredContent as { results: unknown[] }).results.length, 1);
    assert.deepEqual(searches, ["kubernetes"]);
    await assert.rejects(m.call(added.id, "create_post", { title: "x" }), /not a read tool/);
    await m.update(added.id, { enabled: false });
    assert.equal(views()[0]!.status, "off");
    assert.equal(m.readTools().length, 0);
    await m.close();
  } finally { await rm(dir, { recursive: true, force: true }); }
});

test("a slow tool call is cut off by its timeout and by cancel", async () => {
  const dir = await temp();
  const { server } = libraryServer({ slow: 2000 });
  try {
    const { m, views } = await manager(dir, async () => {
      const [client, srv] = InMemoryTransport.createLinkedPair();
      await server.connect(srv);
      return client;
    });
    const added = await m.add("npx library-mcp");
    await until(() => views()[0]?.status === "connected");
    await assert.rejects(m.call(added.id, "search_posts", { query: "dags" }, { timeoutMs: 100 }), /timed out/i);
    const controller = new AbortController();
    setTimeout(() => controller.abort(), 50);
    await assert.rejects(m.call(added.id, "search_posts", { query: "dags" }, { signal: controller.signal }));
    await m.close();
  } finally { await rm(dir, { recursive: true, force: true }); }
});

test("a local source starts as a process over stdio and stops with the manager", async () => {
  const dir = await temp();
  try {
    const fixture = new URL("./fixtures/library-server.ts", import.meta.url).pathname;
    const { m, views } = await manager(dir);
    await m.add(`"${process.execPath}" --experimental-strip-types --no-warnings "${fixture}"`);
    await until(() => views()[0]?.status === "connected" || views()[0]?.status === "error", 15000);
    assert.equal(views()[0]!.status, "connected", views()[0]!.detail);
    assert.equal(views()[0]!.where, "Local");
    assert.equal(views()[0]!.oauth, false);
    const result = await m.call(views()[0]!.id, "search_posts", { query: "copilots" });
    assert.equal((result.structuredContent as { results: { id: string }[] }).results[0]!.id, "p3");
    await m.close();
  } finally { await rm(dir, { recursive: true, force: true }); }
});

test("a missing command reports a clear error", async () => {
  const dir = await temp();
  try {
    const { m, views } = await manager(dir);
    await m.add("verso-no-such-command-xyz");
    await until(() => views()[0]?.status === "error", 15000);
    assert.match(views()[0]!.detail!, /verso-no-such-command-xyz|ENOENT|not found/i);
    await m.close();
  } finally { await rm(dir, { recursive: true, force: true }); }
});

test("OAuth: no browser until asked, then sign-in, refresh, revocation and sign-out", async () => {
  const dir = await temp();
  const fake = await fakeOAuthServer();
  try {
    const { m, views, opened } = await manager(dir);
    const added = await m.add(fake.url);
    await until(() => views()[0]?.status === "needs_sign_in");
    assert.equal(opened.length, 0, "connecting must never open a browser");
    assert.equal(views()[0]!.oauth, true);

    // A forged state is refused and the sign-in keeps waiting.
    const signing = m.signIn(added.id);
    await until(() => opened.length === 1);
    const forged = await browse(opened[0]!, true);
    assert.equal(forged.status, 400);
    m.cancelSignIn(added.id);
    await assert.rejects(signing, /cancelled/);

    const second = m.signIn(added.id);
    await until(() => opened.length === 2);
    const page = await browse(opened[1]!);
    assert.match(await page.text(), /Signed in/);
    await second;
    await until(() => views()[0]?.status === "connected");
    assert.equal(fake.stats.tokens, 1);
    assert.equal(views()[0]!.oauth, true);
    assert.equal((await m.call(added.id, "search_posts", { query: "dags" })).isError, undefined);

    // Expired access token: the next connection refreshes without a browser.
    fake.expireAccess();
    await m.reload();
    await until(() => views()[0]?.status === "connected" || views()[0]?.status === "needs_sign_in");
    assert.equal(views()[0]!.status, "connected");
    assert.equal(fake.stats.refreshes, 1);
    assert.equal(opened.length, 2);

    // Everything revoked: back to needing sign-in, still without a browser.
    fake.revokeAll();
    await m.reload();
    await until(() => views()[0]?.status === "needs_sign_in" || views()[0]?.status === "error");
    assert.equal(views()[0]!.status, "needs_sign_in");
    assert.equal(opened.length, 2);

    await m.signOut(added.id);
    assert.equal(views()[0]!.status, "needs_sign_in");
    await m.close();
  } finally { await fake.close(); await rm(dir, { recursive: true, force: true }); }
});
