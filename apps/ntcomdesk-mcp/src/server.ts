// MCP tools exposed to the AI agent. Input is refused while a human holds control.
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { AutomationCore, CoreError } from "./core.js";

export const VERSION = "0.1.0";
const INPUT_CMDS = new Set(["mouse", "key", "text", "clipboard_set", "files_transfer"]);

export interface Options {
  readOnly?: boolean; // NTCOMDESK_MCP_READONLY=1: agent can only look, never act
}

export function createServer(core: AutomationCore, opts: Options = {}): McpServer {
  const server = new McpServer({ name: "ntcomdesk", version: VERSION });
  const humanControl = new Set<string>();

  const run = async (cmd: string, params: Record<string, unknown>) => {
    const session = params.session as string | undefined;
    if (INPUT_CMDS.has(cmd)) {
      if (opts.readOnly) throw new CoreError("READ_ONLY", "This MCP server runs in read-only mode");
      if (session && humanControl.has(session))
        throw new CoreError("HUMAN_IN_CONTROL", "A human has taken over this session; call ntcomdesk_set_control to resume");
    }
    return core.call(cmd, params);
  };
  const ok = (result: unknown) => ({ content: [{ type: "text" as const, text: JSON.stringify(result) }] });
  const fail = (e: unknown) => {
    const err = e instanceof CoreError ? e : new CoreError("ERROR", e instanceof Error ? e.message : String(e));
    return { isError: true, content: [{ type: "text" as const, text: `${err.code}: ${err.message}` }] };
  };
  const tool = (name: string, description: string, shape: z.ZodRawShape, cmd: string, readOnly = false) =>
    server.registerTool(
      name,
      { description, inputSchema: shape, annotations: { readOnlyHint: readOnly } },
      async (args: Record<string, unknown>) => {
        try {
          return ok(await run(cmd, args));
        } catch (e) {
          return fail(e);
        }
      },
    );

  const session = z.string().describe("Session id returned by ntcomdesk_connect");
  tool("ntcomdesk_connect", "Connect to a remote computer by NtcomDesk ID or IP[:port].",
    { peer: z.string(), password: z.string().optional(), view_only: z.boolean().optional() }, "connect");
  tool("ntcomdesk_disconnect", "Close a remote session.", { session }, "disconnect");
  tool("ntcomdesk_list_sessions", "List open sessions.", {}, "list_sessions", true);
  tool("ntcomdesk_mouse", "Move, click, drag or scroll on the remote display (pixel coordinates).", {
    session,
    action: z.enum(["move", "click", "double_click", "down", "up", "scroll"]),
    x: z.number().int().optional(), y: z.number().int().optional(),
    button: z.enum(["left", "right", "middle"]).optional(),
    dx: z.number().int().optional(), dy: z.number().int().optional(),
  }, "mouse");
  tool("ntcomdesk_key", "Press a key combination, e.g. [\"ctrl\",\"c\"].", { session, keys: z.array(z.string()).min(1) }, "key");
  tool("ntcomdesk_type_text", "Type text on the remote computer.", { session, text: z.string() }, "text");
  tool("ntcomdesk_clipboard_get", "Read the remote clipboard text.", { session }, "clipboard_get", true);
  tool("ntcomdesk_clipboard_set", "Set the remote clipboard text.", { session, text: z.string() }, "clipboard_set");
  tool("ntcomdesk_files_list", "List a remote directory.", { session, path: z.string() }, "files_list", true);
  tool("ntcomdesk_files_transfer", "Upload or download a file or folder.", {
    session, direction: z.enum(["upload", "download"]), local: z.string(), remote: z.string(),
  }, "files_transfer");
  tool("ntcomdesk_files_status", "Progress of a file transfer job.", { session, job: z.string() }, "files_status", true);
  tool("ntcomdesk_system_status", "OS, hostname, user and lock state of the remote computer.", { session }, "system_status", true);

  server.registerTool(
    "ntcomdesk_screenshot",
    {
      description: "Capture the remote screen as an image.",
      inputSchema: { session, display: z.number().int().optional(), max_width: z.number().int().optional() },
      annotations: { readOnlyHint: true },
    },
    async (args: Record<string, unknown>) => {
      try {
        const r = await run("screenshot", args);
        return {
          content: [
            { type: "image" as const, data: r.png_base64, mimeType: "image/png" },
            { type: "text" as const, text: JSON.stringify({ width: r.width, height: r.height }) },
          ],
        };
      } catch (e) {
        return fail(e);
      }
    },
  );

  server.registerTool(
    "ntcomdesk_set_control",
    {
      description: "agent=false: a human takes over and all agent input is refused. agent=true: give control back to the agent.",
      inputSchema: { session, agent: z.boolean() },
    },
    async ({ session: s, agent }: { session: string; agent: boolean }) => {
      try {
        await core.call("set_control", { session: s, agent });
        if (agent) humanControl.delete(s);
        else humanControl.add(s);
        return ok({ session: s, control: agent ? "agent" : "human" });
      } catch (e) {
        return fail(e);
      }
    },
  );

  return server;
}
