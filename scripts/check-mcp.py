"""Run TEST-003 against a local MCP-enabled Undercar binary (repository root)."""

import asyncio
import json
import subprocess
import sys

if not __debug__:
    sys.exit("Run without Python optimization so assertions are enabled")

BINARY = sys.argv[1] if len(sys.argv) > 1 else "target/debug/undercar"
PIN = "1ec0ce4861c6dbd825f2558d4824324f1c5d29be"
BASE = [BINARY, "--repo", "unset-sh/undercar", "--commit", PIN]
NOTES = ["docs/notes/GRAPH-002-code-search.md", "docs/notes/REF-001-code-eligibility.md",
         "docs/notes/REF-002-code-loading.md"]
EXTRA = ["--path", "README.md", "--code", "src/main.rs"]
QUESTION = "Where does read_blob reject a missing path?"


def verify(result, cli, expected, size, incomplete):
    payload = result["structuredContent"]
    assert not result.get("isError")
    assert payload == json.loads(subprocess.check_output(BASE + cli))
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


async def session(restricted):
    paths = [v for p in (NOTES[:-1] if restricted else NOTES) for v in ("--path", p)]
    proc = await asyncio.create_subprocess_exec(
        *BASE, "--mcp", *paths, *EXTRA, stdin=asyncio.subprocess.PIPE,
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

    async def call(name, args, number):
        return await send("tools/call", {"name": name, "arguments": args}, number)

    try:
        info = await send("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                          "clientInfo": {"name": "test-003", "version": "1"}}, 1)
        assert info["result"]["protocolVersion"] == "2025-11-25"
        await send("notifications/initialized", {})
        tools = (await send("tools/list", {}, 2))["result"]["tools"]
        assert sorted(t["name"] for t in tools) == ["read", "search"]
        assert all(t["annotations"]["readOnlyHint"] for t in tools)
        if not restricted:
            reply = await call("search", {"question": QUESTION}, 3)
            verify(reply["result"], paths + EXTRA + ["--task", QUESTION],
                   [("src/main.rs", 40, 66), (NOTES[2], 1, 30), ("README.md", 34, 50)], 3589, True)
        reply = await call("read", {"id": "GRAPH-002"}, 4)
        expected = [(NOTES[0], 1, 18), (NOTES[1], 1, 30), (NOTES[2], 1, 30)]
        verify(reply["result"], paths + ["--note", "GRAPH-002"], [] if restricted else expected,
               0 if restricted else 3021, restricted)
        if restricted:
            assert "REF-002" not in json.dumps(reply)
        n = 4
        for key in ["path", "revision", "status"]:
            for name, args in [("read", {"id": "GRAPH-002"}), ("search", {"question": QUESTION})]:
                n += 1
                reply = await call(name, {**args, key: "override"}, n)
                assert "error" in reply or reply["result"].get("isError")
        proc.stdin.close()
        assert await proc.stdout.read() == b""
        assert await proc.wait() == 0
        assert await proc.stderr.read() == b""
    finally:
        if proc.returncode is None:
            proc.kill()
            await proc.wait()


for flags in (["--include-status", "proposed"], ["--task"], ["--note", "GRAPH-002"], [QUESTION]):
    rejected = subprocess.run(BASE + ["--path", NOTES[0], "--mcp"] + flags,
                              input=b"", capture_output=True, timeout=5)
    assert rejected.returncode == 2 and not rejected.stdout

for restricted in (False, True):
    asyncio.run(asyncio.wait_for(session(restricted), timeout=15))
