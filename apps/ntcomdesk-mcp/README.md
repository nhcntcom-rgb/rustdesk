# ntcomdesk-mcp

MCP server cho phép AI agent (Claude, WikiAI, Codex...) xem và thao tác máy tính từ xa qua NtcomDesk, có người giám sát.

- 14 tool: connect, disconnect, list_sessions, screenshot, mouse, key, type_text, clipboard get/set, files list/transfer/status, system_status, set_control.
- Người giành quyền: `ntcomdesk_set_control agent=false` chặn mọi thao tác nhập của agent cho tới khi trả quyền.
- Chế độ chỉ xem: đặt `NTCOMDESK_MCP_READONLY=1`.
- Lõi: `NtcomDesk --automation` theo giao thức ở `PROTOCOL.md` (phía Rust đang làm, chưa có trong bản build).

```bash
npm install && npm test            # build + 6 test với lõi giả lập
NTCOMDESK_BIN=/path/to/NtcomDesk node dist/main.js
```

Cấu hình Claude Code: `claude mcp add ntcomdesk -e NTCOMDESK_BIN=/path/to/NtcomDesk -- node /path/to/dist/main.js`
