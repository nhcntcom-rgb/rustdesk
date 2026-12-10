#!/usr/bin/env node
// Entry point: stdio MCP server. NTCOMDESK_BIN points at the NtcomDesk executable.
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { AutomationCore } from "./core.js";
import { createServer } from "./server.js";

const bin = process.env.NTCOMDESK_BIN || "NtcomDesk";
const core = new AutomationCore(bin);
const server = createServer(core, { readOnly: process.env.NTCOMDESK_MCP_READONLY === "1" });
process.on("exit", () => core.stop());
await server.connect(new StdioServerTransport());
