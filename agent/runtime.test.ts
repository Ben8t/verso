import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { pathToFileURL } from "node:url";
import { createModels } from "@earendil-works/pi-ai";
import { fauxProvider, fauxAssistantMessage } from "@earendil-works/pi-ai/providers/faux";
import { openRuntime, parseAlternatives, parseLabResult, type LabTask } from "./runtime.ts";

test("a completed request survives reopening SQLite without another inference", async () => {
  const dir = await mkdtemp(join(tmpdir(), "verso-agent-"));
  const faux = fauxProvider({ tokensPerSecond: 0 });
  faux.setResponses([fauxAssistantMessage('["A quiet thought.","Room to think.","A little space."]')]);
  const models = createModels(); models.setProvider(faux.provider);
  const model = faux.getModel();
  let runtime = await openRuntime(join(dir, "session.sqlite"), models, { provider: model.provider, modelId: model.id });
  try {
    const first = await runtime.suggest("stable-request", "A thought.", "A thought.", "");
    assert.equal(first.length, 3);
    assert.equal(faux.state.callCount, 1);
    await runtime.close();
    runtime = await openRuntime(join(dir, "session.sqlite"), models, { provider: model.provider, modelId: model.id });
    assert.deepEqual(await runtime.suggest("stable-request", "A thought.", "A thought.", ""), first);
    assert.equal(faux.state.callCount, 1);
  } finally { await runtime.close(); await rm(dir, { recursive: true, force: true }); }
});

test("malformed provider output cannot become document text", () => {
  assert.throws(() => parseAlternatives('{"replacement":"oops"}'));
  assert.throws(() => parseAlternatives('["valid",42]'));
  assert.deepEqual(parseAlternatives('```json\n["one","one","two"]\n```'), ["one","two"]);
});

test("Lab marks match exact Unicode passages and disambiguate repeated text", () => {
  const source = "Café 🪴: kind of clear, kind of vague.";
  const result = parseLabResult(JSON.stringify({ summary: "One hedge.", marks: [
    {quote:"kind of",occurrence:2,reason:"An unnecessary qualification."},
  ] }), source, "filler");
  assert.ok("marks" in result);
  assert.ok(result.marks);
  const mark = result.marks[0]!;
  assert.equal(Buffer.from(source).subarray(mark.range.start, mark.range.end).toString(), "kind of");
  assert.equal(mark.range.start, Buffer.byteLength(source.slice(0, source.lastIndexOf("kind of"))));
  assert.throws(() => parseLabResult('{"summary":"Oops","marks":[{"quote":"invented","reason":"bad"}]}', source, "weak"));
  assert.throws(() => parseLabResult('{"summary":"Oops","marks":[{"quote":"kind of","occurrence":0,"reason":"bad"}]}', source, "tone"));
  assert.throws(() => parseLabResult('{"summary":"Oops","text":""}', source, "fix"));
  assert.throws(() => parseLabResult('["a replacement"]', source, "trim"));
});

test("all six Lab checks and trim run through the durable agent", async () => {
  const dir = await mkdtemp(join(tmpdir(), "verso-lab-"));
  const faux = fauxProvider({tokensPerSecond:0});
  const tasks: LabTask[] = ["fix", "weak", "long", "convoluted", "tone", "filler", "trim"];
  faux.setResponses(tasks.map(task => fauxAssistantMessage(JSON.stringify(
    task === "fix" || task === "trim"
      ? {text: task === "fix" ? "A thought." : "Thought.", summary:"A revision."}
      : {marks:[{quote:"thought",reason:`A ${task} passage.`}],summary:"One mark."}
  ))));
  const models = createModels(); models.setProvider(faux.provider); const model = faux.getModel();
  const file = join(dir, "lab.sqlite");
  let runtime = await openRuntime(file, models, {provider:model.provider,modelId:model.id}, "lab");
  try {
    for (const task of tasks) {
      const result = await runtime.lab(`lab-${task}`, "A thought", task, task === "trim" ? 10 : undefined);
      if (result.marks) assert.equal(result.marks.length, 1);
      else assert.ok(result.text.length);
    }
    assert.equal(faux.state.callCount, 7);
    await runtime.close();
    runtime = await openRuntime(file, models, {provider:model.provider,modelId:model.id}, "lab");
    assert.deepEqual(await runtime.lab("lab-trim", "A thought", "trim", 10), {text:"Thought.",summary:"A revision."});
    assert.equal(faux.state.callCount, 7);
  } finally { await runtime.close(); await rm(dir, {recursive:true,force:true}); }
});

test("an inference interrupted by process death resumes from its saved request", { timeout: 15000 }, async () => {
  const dir = await mkdtemp(join(tmpdir(), "verso-crash-"));
  const file = join(dir, "session.sqlite");
  const source = `
    import {createModels} from '@earendil-works/pi-ai';
    import {fauxProvider} from '@earendil-works/pi-ai/providers/faux';
    import {openRuntime} from ${JSON.stringify(pathToFileURL(join(process.cwd(), "agent/runtime.ts")).href)};
    const faux=fauxProvider();
    faux.setResponses([async()=>{process.stdout.write('inference\\n');await new Promise(()=>{});}]);
    const models=createModels();models.setProvider(faux.provider);const model=faux.getModel();
    const runtime=await openRuntime(${JSON.stringify(file)},models,{provider:model.provider,modelId:model.id});
    await runtime.suggest('crash-request','A thought.','A thought.','');
  `;
  const child = spawn(process.execPath, ["--experimental-strip-types", "--input-type=module", "-e", source], { stdio: ["ignore", "pipe", "pipe"] });
  const exited = once(child, "exit");
  try {
    await new Promise<void>((resolve, reject) => {
      const timeout = setTimeout(() => reject(new Error("Worker did not reach inference")), 5000);
      child.stdout.on("data", data => { if (data.toString().includes("inference")) {clearTimeout(timeout);resolve();} });
      child.on("error", reject);
    });
    child.kill("SIGKILL"); await exited;
    const faux = fauxProvider({tokensPerSecond:0});
    faux.setResponses([fauxAssistantMessage('["One.","Two.","Three."]')]);
    const models = createModels(); models.setProvider(faux.provider); const model=faux.getModel();
    const runtime=await openRuntime(file,models,{provider:model.provider,modelId:model.id});
    try { assert.deepEqual(await runtime.suggest("crash-request","A thought.","A thought.",""),["One.","Two.","Three."]); }
    finally {await runtime.close();}
  } finally { child.kill("SIGKILL");await rm(dir,{recursive:true,force:true}); }
});
