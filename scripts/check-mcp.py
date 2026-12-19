"""Run TEST-003 and TEST-008 against a local MCP-enabled Undercar binary (repository root)."""

import asyncio
import json
from itertools import count
import subprocess
import sys

if not __debug__:
    sys.exit("Run without Python optimization so assertions are enabled")

BINARY = sys.argv[1] if len(sys.argv) > 1 else "target/debug/undercar"
PIN = "1ec0ce4861c6dbd825f2558d4824324f1c5d29be"
NOTE_PIN = "978eaabc54196d975757da15f97b1c5de2a2c0ed"
CODE_PIN = "55c94e27d72300284ac708f77f64c910f7f69903"
BASE = [BINARY, "--repo", "unset-sh/undercar", "--commit"]
REF_CALLS = {"refs_from": {"id": "REF-001"}, "refs_at": {"start": 52, "end": 266}}
NOTES = ["docs/notes/GRAPH-002-code-search.md", "docs/notes/REF-001-code-eligibility.md",
         "docs/notes/REF-002-code-loading.md"]
EXTRA = ["--path", "README.md", "--code", "src/main.rs"]
QUESTION = "Where does read_blob reject a missing path?"


def verify(result, cli, expected, size, incomplete):
    payload = result["structuredContent"]
    assert not result.get("isError")
    assert payload == json.loads(subprocess.check_output(BASE + [PIN] + cli))
    assert payload["repository"] == "unset-sh/undercar" and payload["commit"] == PIN
    assert payload["question"] == cli[-1] and payload["incomplete"] is incomplete
    assert [(h["path"], h["start"], h["end"]) for h in payload["hits"]] == expected
    total = 0
    for path, hit in zip(expected, payload["hits"]):
        name, start, end = path
        blob = subprocess.check_output(["git", "--no-lazy-fetch", "--no-replace-objects",
                                        "show", f"{PIN}:{name}"])
        text = b"".join(blob.splitlines(keepends=True)[start - 1:end])
        assert hit["text"].encode() == text
        total += sum(map(len, text.splitlines()))
    assert payload["source_bytes"] == total == size
    print(cli[-1], len(expected), size, incomplete)


async def check_refs(call, base, code_pin, search_flags):
    search = (await call("search", {"question": QUESTION}))["result"]["structuredContent"]
    assert search == json.loads(subprocess.check_output(base + search_flags + ["--task", QUESTION]))
    if search_flags:
        assert any(h["source_type"] == "code" for h in search["hits"])
        note = (await call("read", {"id": "GRAPH-002"}))["result"]["structuredContent"]
        assert note == json.loads(subprocess.check_output(base + ["--note", "GRAPH-002"]))
        print("Combined approvals: search and read match CLI at", NOTE_PIN[:7])
    else:
        assert search["hits"] and all(h["source_type"] == "note" for h in search["hits"])
    cli = base + ["--code", "src/main.rs", "--code-commit", code_pin]
    for name, args in REF_CALLS.items():
        if code_pin == NOTE_PIN and name == "refs_from":
            continue
        query = ["--refs-from", "REF-001"] if name == "refs_from" else ["--refs-at", "52-266"]
        result = (await call(name, args))["result"]
        payload = result["structuredContent"]
        assert not result.get("isError") and not payload["incomplete"]
        assert payload == json.loads(subprocess.check_output(cli + query))
        assert payload["commit"] == NOTE_PIN and payload["code_commit"] == code_pin
        matches = [(h["id"], h["code_ranges"]) for h in payload["hits"]]
        if code_pin == NOTE_PIN:
            assert matches == [] and payload["source_bytes"] == 0
        elif name == "refs_from":
            assert matches == [("REF-001", [[40, 64]])] and payload["source_bytes"] == 962
        else:
            assert matches == [("REF-001", [[40, 64]]), ("REF-002", [[52, 55], [259, 266]])]
            assert payload["source_bytes"] == 1303
        print(name, code_pin[:7], matches, payload["source_bytes"])


async def session(restricted=False, code_pin=None, combined=False):
    paths = [v for p in (NOTES[:-1] if restricted else NOTES) for v in ("--path", p)]
    base = BASE + [NOTE_PIN if code_pin else PIN] + paths
    flags = ["--refs-code", "src/main.rs", "--code-commit", code_pin] if code_pin else EXTRA
    search_flags = ["--code", "src/main.rs"] if combined else []
    proc = await asyncio.create_subprocess_exec(
        *base, "--mcp", *flags, *search_flags, stdin=asyncio.subprocess.PIPE,
        stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE)

    async def send(method, params, request_id=None):
        msg = {"jsonrpc": "2.0", "method": method, "params": params}
        if request_id is not None:
            msg["id"] = request_id
        proc.stdin.write(json.dumps(msg).encode() + b"\n")
        await proc.stdin.drain()
        if request_id is None:
            return
        line = await proc.stdout.readline()
        assert line, f"No response to {method}: {(await proc.stderr.read()).decode()}"
        reply = json.loads(line)
        assert reply["jsonrpc"] == "2.0" and reply["id"] == request_id
        return reply

    ids = count(3)

    async def call(name, args):
        return await send("tools/call", {"name": name, "arguments": args}, next(ids))

    try:
        info = await send("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                          "clientInfo": {"name": "test-003", "version": "1"}}, 1)
        assert info["result"]["protocolVersion"] == "2025-11-25"
        await send("notifications/initialized", {})
        tools = (await send("tools/list", {}, 2))["result"]["tools"]
        calls = {"read": {"id": "GRAPH-002"}, "search": {"question": QUESTION}}
        if code_pin:
            calls.update(REF_CALLS)
        assert sorted(t["name"] for t in tools) == sorted(calls)
        assert all(t["annotations"]["readOnlyHint"] for t in tools)
        if code_pin:
            await check_refs(call, base, code_pin, search_flags)
            for start, end in [(0, 1), (52, 51)]:
                reply = await call("refs_at", {"start": start, "end": end})
                assert reply["error"]["message"] == "Retrieval failed"
        else:
            for name, args in REF_CALLS.items():
                reply = await call(name, args)
                assert "error" in reply
            if not restricted:
                reply = await call("search", {"question": QUESTION})
                verify(reply["result"], paths + EXTRA + ["--task", QUESTION],
                       [("src/main.rs", 40, 66), (NOTES[2], 1, 30), ("README.md", 34, 50)], 3589, True)
            reply = await call("read", {"id": "GRAPH-002"})
            expected = [(NOTES[0], 1, 18), (NOTES[1], 1, 30), (NOTES[2], 1, 30)]
            verify(reply["result"], paths + ["--note", "GRAPH-002"], [] if restricted else expected,
                   0 if restricted else 3021, restricted)
            if restricted:
                assert "REF-002" not in json.dumps(reply)
        for key in ["path", "revision", "status"]:
            for name, args in calls.items():
                reply = await call(name, {**args, key: "override"})
                assert "error" in reply or reply["result"].get("isError")
        proc.stdin.close()
        assert await proc.stdout.read() == b""
        assert await proc.wait() == 0
        assert await proc.stderr.read() == b""
    finally:
        if proc.returncode is None:
            proc.kill()
            await proc.wait()


for flags in (["--include-status", "proposed"], ["--task"], ["--note", "GRAPH-002"], [QUESTION],
              ["--refs-code", "src/main.rs"], ["--code-commit", CODE_PIN]):
    rejected = subprocess.run(BASE + [PIN, "--path", NOTES[0], "--mcp"] + flags,
                              input=b"", capture_output=True, timeout=5)
    assert rejected.returncode == 2 and not rejected.stdout

for restricted in (False, True):
    asyncio.run(asyncio.wait_for(session(restricted), timeout=15))
for pin in (CODE_PIN, NOTE_PIN):
    asyncio.run(asyncio.wait_for(session(code_pin=pin), timeout=15))
asyncio.run(asyncio.wait_for(session(code_pin=CODE_PIN, combined=True), timeout=15))
