---
name: echo-ask
description: Ask the human a question through Echo's floating panel (Windows). Use when a task needs user input, confirmation, or a periodic check-in, and you are running on the user's machine alongside Echo.
---

# Echo Ask

melori exposes a localhost Agent Bridge. Verify the running app and its configured `agent_bridge_port` before sending a request. The default port alone cannot identify the app.

1. Read the token from the running app's data directory inside the requesting process (default Windows path: `%APPDATA%\lab.melori.app\agent_bridge_token`). Keep it out of arguments, URLs and output.
2. POST to `/v1/ask` on `http://127.0.0.1:<verified port>` using `Authorization: Bearer <token>` and a transport deadline slightly longer than `timeout_s`. The call BLOCKS until the human answers, dismisses, or it times out.

Request body:

```json
{
  "question": "...",
  "kind": "text",
  "options": [],
  "timeout_s": 300,
  "speak": false,
  "source": "<your-name>"
}
```

`kind` is `text`, `choice`, or `confirm`. Response:

```json
{ "status": "answered", "answer": "..." }
```

`answered` contains the human's answer. For confirmation require an explicit affirmative answer. `dismissed`, `timeout`, and transport failure grant no confirmation. If app identity or bridge status cannot be verified, report the blocker without sending.

3. Fire-and-forget messages: POST `/v1/notify` with `{ "message": "...", "speak": true }`.
4. Journal: GET `/v1/answers?since=<unix_ms>`.

Etiquette: one question at a time (the server enforces it); keep questions short;
set `speak: true` only for time-sensitive asks; always set `source`.

CLI alternative for cron loops. The program is called `echo`, like the shell command, so give
its full path:

```bash
"/path/to/melori/echo.exe" --ask "..." --ask-options "a,b" --ask-timeout 60
```
