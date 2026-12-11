#!/usr/bin/env node
// Smoke test for `NtcomDesk --automation` on a real machine.
// Usage: node scripts/smoke.mjs <path-to-NtcomDesk.exe> <peer-id-or-ip> [password]
// Saves screenshot.png in the current directory and prints each step.
import { writeFileSync } from "node:fs";
import { AutomationCore } from "../dist/core.js";

const [bin, peer, password = ""] = process.argv.slice(2);
if (!bin || !peer) {
  console.error("usage: node scripts/smoke.mjs <NtcomDesk.exe> <peer> [password]");
  process.exit(2);
}
const core = new AutomationCore(bin, ["--automation"], 45_000);
const step = async (name, cmd, params = {}) => {
  const t = Date.now();
  try {
    const r = await core.call(cmd, params);
    console.log(`OK   ${name} (${Date.now() - t} ms)`);
    return r;
  } catch (e) {
    console.log(`FAIL ${name}: ${e.code ?? ""} ${e.message}`);
    throw e;
  }
};
try {
  console.log(await step("hello", "hello"));
  const c = await step("connect", "connect", { peer, password });
  console.log("displays:", JSON.stringify(c.displays));
  const s = await step("screenshot", "screenshot", { session: c.session });
  writeFileSync("screenshot.png", Buffer.from(s.png_base64, "base64"));
  console.log(`screenshot.png ${s.width}x${s.height} (check the colors are not swapped)`);
  await step("mouse move", "mouse", { session: c.session, action: "move", x: 100, y: 100 });
  await step("disconnect", "disconnect", { session: c.session });
} catch {
  process.exitCode = 1;
} finally {
  core.stop();
}
