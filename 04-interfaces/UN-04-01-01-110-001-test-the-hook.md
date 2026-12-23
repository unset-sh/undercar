---
id: 01a2a43b-11c2-75fa-8e05-1184383e5543
code: UN-04-01-01-110-001
title: "How do I test the hook in Claude Code without a model?"
status: current
by: "agent"
files: ["src/hook.rs",".claude/settings.json"]
verified: 2026-12-23 at 012b4a7
---

# How do I test the hook in Claude Code without a model?

Let a small local server answer in place of the model. Claude Code then runs the hook as in real use, and the server writes down what an agent would have seen. This costs nothing and gives the same answer each time.

**Needs:** Claude Code, Python 3, and `undercar` on the `PATH`, built from the code that you want to test.

1. Make a fresh clone outside the folders in which an agent session keeps its temporary files. Claude Code sent no instruction files for a clone in there. Give the clone the `origin` address of the real repository.
2. Save this as `stand-in.py` beside the clone. It asks Claude Code to read one file and then ends.

```python
import http.server, json, sys

FILE = sys.argv[1]
USE = {"input_tokens": 1, "output_tokens": 1}

class Model(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args): pass
    def do_POST(self):
        ask = json.loads(self.rfile.read(int(self.headers.get("content-length", 0))) or "{}")
        if "messages" not in ask or "count_tokens" in self.path:
            self.send_response(200); self.end_headers()
            return self.wfile.write(b'{"input_tokens": 1}')
        open("sent.jsonl", "a").write(json.dumps(ask) + "\n")
        first = ask.get("tools") and "tool_result" not in json.dumps(ask["messages"])
        if first:
            block = {"type": "tool_use", "id": "t1", "name": "Read", "input": {}}
            delta = {"type": "input_json_delta", "partial_json": json.dumps({"file_path": FILE})}
        else:
            block, delta = {"type": "text", "text": ""}, {"type": "text_delta", "text": "ok"}
        message = {"id": "m", "type": "message", "role": "assistant", "model": ask["model"], "content": [], "stop_reason": None, "usage": USE}
        events = [
            ("message_start", {"message": message}),
            ("content_block_start", {"index": 0, "content_block": block}),
            ("content_block_delta", {"index": 0, "delta": delta}),
            ("content_block_stop", {"index": 0}),
            ("message_delta", {"delta": {"stop_reason": "tool_use" if first else "end_turn"}, "usage": USE}),
            ("message_stop", {}),
        ]
        self.send_response(200); self.send_header("content-type", "text/event-stream"); self.end_headers()
        for name, data in events:
            self.wfile.write(f"event: {name}\ndata: {json.dumps({'type': name, **data})}\n\n".encode())

http.server.ThreadingHTTPServer(("127.0.0.1", 8399), Model).serve_forever()
```

3. Start it with the full path of a file that has notes, then start Claude Code in the clone. `UNDERCAR_HOME` keeps the trial out of the real log.

```sh
python3 stand-in.py "$PWD/clone/src/hook.rs" &
cd clone
UNDERCAR_HOME="$(mktemp -d)" ANTHROPIC_BASE_URL=http://127.0.0.1:8399 ANTHROPIC_API_KEY=none \
  claude -p "Look at src/hook.rs" --settings .claude/settings.json < /dev/null
```

4. Look for the title of a note in `sent.jsonl`, in the folder where the server runs. The second request holds what the hook said about the file. The first one holds what it said about the task.

**If it fails:**

- **No note in `sent.jsonl`:** Claude Code 2.1.357 ignores the hooks of a folder that nobody trusted. `--settings` passes them anyway.
- **A second tool call never runs:** give every answer a message id of its own, such as `m1` and `m2`. Claude Code joins answers with the same id into one. The script above asks for one call only, so `m` is enough there. Check that a scripted command really ran before you trust the result.
- **To test a shortened history,** the server has to answer `/compact` with a `<summary>` block.

This shows what the client passes on. It does not show what a model does with it.
