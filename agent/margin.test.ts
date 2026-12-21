import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createModels } from "@earendil-works/pi-ai";
import { fauxProvider, fauxAssistantMessage, fauxToolCall } from "@earendil-works/pi-ai/providers/faux";
import { InMemoryTransport } from "@modelcontextprotocol/sdk/inMemory.js";
import { runMargin, parseMargin, numberParagraphs, type MarginSources } from "./margin.ts";
import { ConfigStore } from "./mcp/config.ts";
import { SourceManager, type ServerView } from "./mcp/manager.ts";
import { MemorySecrets } from "./mcp/keychain.ts";
import { libraryServer } from "./mcp/fixtures/library-server.ts";

const DRAFT = "What if orchestration was about reconciliation?\n\nLike DevOps did a long time ago in Kubernetes. Users declare a state, and the system runs a self-healing loop.";

async function setup() {
  const dir = await mkdtemp(join(tmpdir(), "verso-margin-"));
  const { server, searches } = libraryServer();
  let views: ServerView[] = [];
  const manager = new SourceManager({
    config: new ConfigStore(join(dir, "mcp.json")), secrets: new MemorySecrets(), onChange: v => { views = v; }, openUrl: () => {},
    transport: async () => { const [client, srv] = InMemoryTransport.createLinkedPair(); await server.connect(srv); return client; },
  });
  await manager.start();
  await manager.add("npx my-library-mcp");
  const end = Date.now() + 5000;
  while (views[0]?.status !== "connected") { if (Date.now() > end) throw new Error("not connected"); await new Promise(r => setTimeout(r, 10)); }
  const faux = fauxProvider({ tokensPerSecond: 0 });
  const models = createModels(); models.setProvider(faux.provider);
  const model = faux.getModel();
  return { dir, manager, searches, faux, models, model: { provider: model.provider, modelId: model.id },
    async close() { await manager.close(); await rm(dir, { recursive: true, force: true }); } };
}

test("Margin searches a source through Pi and keeps only items the source returned", async () => {
  const s = await setup();
  try {
    let promptSeen = "";
    let toolNames: string[] = [];
    s.faux.setResponses([
      (context) => {
        toolNames = [...new Set(JSON.stringify(context.messages).match(/mcp__my_library__\w+/g))];
        promptSeen = JSON.stringify(context.messages);
        return fauxAssistantMessage(fauxToolCall("mcp__my_library__search_posts", { query: "reconciliation kubernetes" }), { stopReason: "toolUse" });
      },
      fauxAssistantMessage(JSON.stringify({
        gist: "Orchestration could work like Kubernetes reconciliation.",
        notes: [
          { paragraph: 1, kind: "question", text: "Which orchestration do you mean: data pipelines or agents?" },
          { paragraph: 2, kind: "suggestion", text: "Say what the declared state is when the work is a task." },
          { paragraph: 9, kind: "question", text: "Out of range paragraph." },
        ],
        items: [
          { title: "Level Triggering and Reconciliation in Kubernetes", url: "https://example.com/level-triggering", why: "It argues your point.", source: "whatever", meta: "James Bowes" },
          { title: "An essay the model made up", url: "https://example.com/invented", why: "y", source: "my-library" },
          { title: "Level Triggering and Reconciliation in Kubernetes", url: "https://example.com/level-triggering", why: "dup", source: "my-library" },
        ],
      })),
    ]);
    const result = await runMargin({ models: s.models, model: s.model, sources: s.manager, text: DRAFT, paragraph: 2, requestId: "r1" });
    assert.deepEqual(toolNames, ["mcp__my_library__search_posts", "mcp__my_library__get_post"], "write tools are never offered");
    assert.match(promptSeen, /Focus paragraph: §2/);
    assert.match(promptSeen, /Answer in English/);
    assert.match(promptSeen, /in English, whatever the language/);
    assert.match(promptSeen, /my-library/);
    assert.match(promptSeen, /curated reading library/);
    assert.deepEqual(s.searches, ["reconciliation kubernetes"]);
    assert.equal(result.gist, "Orchestration could work like Kubernetes reconciliation.");
    assert.deepEqual(result.notes.map(n => n.paragraph), [1, 2, 0]);
    assert.equal(result.items.length, 1);
    assert.equal(result.items[0]!.url, "https://example.com/level-triggering");
    assert.equal(result.items[0]!.source, "my-library");
    assert.equal(result.items[0]!.meta, "James Bowes");
    assert.equal(result.items[0]!.why, "It argues your point.");
    assert.equal("snippet" in result.items[0]!, false);
  } finally { await s.close(); }
});

test("Margin stops calling sources after its budget and still answers", async () => {
  const s = await setup();
  try {
    const call = (q: string) => fauxAssistantMessage(fauxToolCall("mcp__my_library__search_posts", { query: q }), { stopReason: "toolUse" });
    let lastToolResult = "";
    s.faux.setResponses([call("a"), call("b"), call("c"),
      (context) => {
        lastToolResult = JSON.stringify(context.messages.at(-1));
        return fauxAssistantMessage(JSON.stringify({ gist: "g", notes: [], items: [] }));
      },
    ]);
    const result = await runMargin({ models: s.models, model: s.model, sources: s.manager, text: DRAFT, paragraph: 1, requestId: "r2" });
    assert.equal(s.searches.length, 3);
    assert.equal(result.gist, "g");
    assert.doesNotMatch(lastToolResult, /No more source calls/);
  } finally { await s.close(); }
});

test("a fourth source call is refused", async () => {
  const s = await setup();
  try {
    const call = (q: string) => fauxAssistantMessage([fauxToolCall("mcp__my_library__search_posts", { query: q }, { id: `a${q}` }), fauxToolCall("mcp__my_library__search_posts", { query: q + "2" }, { id: `b${q}` })], { stopReason: "toolUse" });
    let refused = "";
    s.faux.setResponses([call("a"), call("b"),
      (context) => { refused = JSON.stringify(context.messages.slice(-2)); return fauxAssistantMessage(JSON.stringify({ gist: "g", notes: [], items: [] })); },
    ]);
    await runMargin({ models: s.models, model: s.model, sources: s.manager, text: DRAFT, paragraph: 1, requestId: "r3" });
    assert.equal(s.searches.length, 3);
    assert.match(refused, /No more source calls/);
  } finally { await s.close(); }
});

test("Margin works with no sources and can be cancelled", async () => {
  const s = await setup();
  try {
    const none: MarginSources = { readTools: () => [], call: () => { throw new Error("never"); } };
    let offered = -1;
    s.faux.setResponses([(context) => { offered = (JSON.stringify(context.messages).match(/mcp__/g) ?? []).length; return fauxAssistantMessage('```json\n{"gist":"g","notes":[{"paragraph":1,"kind":"question","text":"Why now?"}],"items":[]}\n```'); }]);
    const result = await runMargin({ models: s.models, model: s.model, sources: none, text: DRAFT, paragraph: 1, requestId: "r4" });
    assert.equal(offered, 0);
    assert.equal(result.notes[0]!.text, "Why now?");

    const controller = new AbortController();
    controller.abort();
    await assert.rejects(runMargin({ models: s.models, model: s.model, sources: none, text: DRAFT, paragraph: 1, requestId: "r5", signal: controller.signal }), /cancelled/);
  } finally { await s.close(); }
});

test("answers are checked before they reach the panel", () => {
  assert.throws(() => parseMargin("not json", 2, []), /unreadable/);
  const r = parseMargin(JSON.stringify({ gist: 3, notes: [{ text: "" }, { text: "ok", kind: "odd", paragraph: 1 }], items: [{ title: "Essay", url: "javascript:alert(1)", source: "x" }, { title: "No url essay", source: "x" }, { title: "A long title in plain text", source: "x" }] }), 1,
    [{ source: "lib", text: '{"results":[{"title":"No URL essay"}]}\nA long title in plain text, by someone' }]);
  assert.equal(r.gist, "");
  assert.deepEqual(r.notes, [{ paragraph: 1, kind: "suggestion", text: "ok" }]);
  assert.deepEqual(r.items.map(i => [i.title, i.url, i.source]), [["No url essay", undefined, "lib"], ["A long title in plain text", undefined, "lib"]]);
  assert.deepEqual(numberParagraphs("a\n\n\n b \n\nc"), { count: 3, text: "§1 a\n\n§2 b\n\n§3 c" });
});

test("up to eight items are kept, in the model's order", () => {
  const seen = [{ source: "lib", text: Array.from({ length: 10 }, (_, i) => `https://x.dev/${i}`).join(" ") }];
  const items = Array.from({ length: 10 }, (_, i) => ({ title: `Item ${i}`, url: `https://x.dev/${i}`, source: "lib" }));
  const r = parseMargin(JSON.stringify({ gist: "", notes: [], items }), 1, seen);
  assert.deepEqual(r.items.map(i => i.title), ["Item 0", "Item 1", "Item 2", "Item 3", "Item 4", "Item 5", "Item 6", "Item 7"]);
});
