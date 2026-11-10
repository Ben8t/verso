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
import { openRuntime, parseAlternatives } from "./runtime.ts";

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
