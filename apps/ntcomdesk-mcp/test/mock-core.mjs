// Fake `NtcomDesk --automation` used by tests: answers the v1 protocol from memory.
import { createInterface } from "node:readline";

const PNG_1x1 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
const sessions = new Map();
let clipboard = "";
let n = 0;
const out = (o) => process.stdout.write(JSON.stringify(o) + "\n");

createInterface({ input: process.stdin }).on("line", (line) => {
  const { id, cmd, ...p } = JSON.parse(line);
  const reply = (result) => out({ id, ok: true, result });
  const error = (code, message) => out({ id, ok: false, error: { code, message } });
  const s = p.session && sessions.get(p.session);
  if (p.session && !s) return error("NO_SESSION", `unknown session ${p.session}`);
  switch (cmd) {
    case "connect":
      if (p.password !== "secret") return error("AUTH_FAILED", "wrong password");
      sessions.set(`s${++n}`, { peer: p.peer, control: true });
      return reply({ session: `s${n}`, displays: [{ index: 0, width: 1920, height: 1080 }] });
    case "disconnect": sessions.delete(p.session); return reply({});
    case "list_sessions": return reply({ sessions: [...sessions].map(([k, v]) => ({ session: k, ...v })) });
    case "screenshot": return reply({ png_base64: PNG_1x1, width: 1, height: 1 });
    case "set_control": s.control = p.agent; return reply({});
    case "clipboard_set":
      if (!s.control) return error("HUMAN_IN_CONTROL", "core refused");
      clipboard = p.text; return reply({});
    case "clipboard_get": return reply({ text: clipboard });
    case "mouse": case "key": case "text": return reply({});
    case "hang": return; // never answers, for timeout test
    default: return error("UNKNOWN_CMD", cmd);
  }
});
