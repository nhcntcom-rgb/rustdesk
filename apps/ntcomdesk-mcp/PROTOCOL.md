# NtcomDesk automation protocol (v1)

`ntcomdesk-mcp` talks to the NtcomDesk core through a child process started as
`NtcomDesk --automation`. Messages are JSON, one object per line, over stdin/stdout.
Logs go to stderr only.

Request: `{"id": 1, "cmd": "<name>", ...params}`
Response: `{"id": 1, "ok": true, "result": {...}}` or `{"id": 1, "ok": false, "error": {"code": "...", "message": "..."}}`
Event (no id): `{"event": "session_closed", "session": "s1", "reason": "..."}`

| cmd | params | result |
|---|---|---|
| `hello` | `{}` | `{"version": "1.4.x", "protocol": 1}` |
| `connect` | `peer` (ID or IP[:port]), `password`?, `view_only`? | `{"session": "s1", "displays": [{"index":0,"width":1920,"height":1080}]}` |
| `disconnect` | `session` | `{}` |
| `list_sessions` | `{}` | `{"sessions": [{"session","peer","view_only","control"}]}` |
| `screenshot` | `session`, `display`?, `max_width`? | `{"png_base64": "...", "width", "height"}` |
| `mouse` | `session`, `action` (move/click/double_click/down/up/scroll), `x`,`y`?, `button`?, `dx`,`dy`? | `{}` |
| `key` | `session`, `keys` (e.g. `["ctrl","c"]`) | `{}` |
| `text` | `session`, `text` | `{}` |
| `clipboard_get` | `session` | `{"text": "..."}` |
| `clipboard_set` | `session`, `text` | `{}` |
| `files_list` | `session`, `path` | `{"entries": [{"name","is_dir","size","modified"}]}` |
| `files_transfer` | `session`, `direction` (upload/download), `local`, `remote` | `{"job": "j1"}` |
| `files_status` | `session`, `job` | `{"state": "running|done|error", "bytes", "total"}` |
| `system_status` | `session` | `{"os", "hostname", "user", "locked"}` |
| `set_control` | `session`, `agent` (true/false) | `{}` |

Coordinates are pixels of the selected display. `set_control agent=false` (human takeover)
makes the core reject `mouse`, `key`, `text`, `clipboard_set` and `files_transfer` with code
`HUMAN_IN_CONTROL` until control is given back.
