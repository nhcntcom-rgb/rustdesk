import { test } from "node:test";
import assert from "node:assert/strict";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { InMemoryTransport } from "@modelcontextprotocol/sdk/inMemory.js";
import { AutomationCore } from "../dist/core.js";
import { createServer } from "../dist/server.js";

const MOCK = new URL("./mock-core.mjs", import.meta.url).pathname;

async function setup(opts = {}, timeoutMs = 5000) {
  const core = new AutomationCore(process.execPath, [MOCK], timeoutMs);
  const server = createServer(core, opts);
  const [a, b] = InMemoryTransport.createLinkedPair();
  const client = new Client({ name: "test", version: "0" });
  await Promise.all([server.connect(a), client.connect(b)]);
  const call = async (name, args = {}) => client.callTool({ name, arguments: args });
  return { core, client, call, close: async () => { await client.close(); core.stop(); } };
}

test("lists the expected tools", async () => {
  const t = await setup();
  const names = (await t.client.listTools()).tools.map((x) => x.name).sort();
  for (const n of ["ntcomdesk_connect", "ntcomdesk_screenshot", "ntcomdesk_mouse", "ntcomdesk_set_control", "ntcomdesk_files_transfer"])
    assert.ok(names.includes(n), n);
  assert.equal(names.length, 14);
  await t.close();
});

test("connect, screenshot, clipboard round trip", async () => {
  const t = await setup();
  const r = await t.call("ntcomdesk_connect", { peer: "123456789", password: "secret" });
  const { session } = JSON.parse(r.content[0].text);
  assert.equal(session, "s1");
  const shot = await t.call("ntcomdesk_screenshot", { session });
  assert.equal(shot.content[0].type, "image");
  assert.equal(shot.content[0].mimeType, "image/png");
  await t.call("ntcomdesk_clipboard_set", { session, text: "xin chao" });
  const c = await t.call("ntcomdesk_clipboard_get", { session });
  assert.equal(JSON.parse(c.content[0].text).text, "xin chao");
  await t.close();
});

test("wrong password is reported as an error", async () => {
  const t = await setup();
  const r = await t.call("ntcomdesk_connect", { peer: "1", password: "bad" });
  assert.equal(r.isError, true);
  assert.match(r.content[0].text, /AUTH_FAILED/);
  await t.close();
});

test("human takeover blocks agent input until control is returned", async () => {
  const t = await setup();
  const { session } = JSON.parse((await t.call("ntcomdesk_connect", { peer: "1", password: "secret" })).content[0].text);
  await t.call("ntcomdesk_set_control", { session, agent: false });
  const blocked = await t.call("ntcomdesk_mouse", { session, action: "click", x: 10, y: 10 });
  assert.equal(blocked.isError, true);
  assert.match(blocked.content[0].text, /HUMAN_IN_CONTROL/);
  const shot = await t.call("ntcomdesk_screenshot", { session });
  assert.equal(shot.isError, undefined);
  await t.call("ntcomdesk_set_control", { session, agent: true });
  const ok = await t.call("ntcomdesk_mouse", { session, action: "click", x: 10, y: 10 });
  assert.equal(ok.isError, undefined);
  await t.close();
});

test("read-only mode refuses input tools", async () => {
  const t = await setup({ readOnly: true });
  const { session } = JSON.parse((await t.call("ntcomdesk_connect", { peer: "1", password: "secret" })).content[0].text);
  const r = await t.call("ntcomdesk_type_text", { session, text: "rm -rf" });
  assert.match(r.content[0].text, /READ_ONLY/);
  await t.close();
});

test("core call times out instead of hanging", async () => {
  const core = new AutomationCore(process.execPath, [MOCK], 300);
  await assert.rejects(core.call("hang"), /timed out/);
  core.stop();
});
