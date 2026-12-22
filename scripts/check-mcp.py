"""Check a local MCP-enabled Undercar binary against its CLI and Git (repository root).

Covers UN-04-01-01-310-001 and UN-01-03-01-310-002 on the notes committed at HEAD.
"""

import asyncio
import json
import re
from itertools import count
import subprocess
import sys

if not __debug__:
    sys.exit("Run without Python optimization so assertions are enabled")

BINARY = sys.argv[1] if len(sys.argv) > 1 else "target/debug/undercar"
PIN = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
BASE = [BINARY, "--repo", "unset-sh/undercar", "--commit"]
NOTES = ["undercar/02-retrieval/UN-02-03-01-020-001-code-search.md", "undercar/02-retrieval/UN-02-03-01-030-001-code-eligibility.md",
         "undercar/02-retrieval/UN-02-03-01-030-002-code-loading.md"]


def cited(path):
    """The code citations in a note's header, as (commit, file, start, end)."""
    header = open(path).read().split("---\n")[1]
    found = re.findall(r'revision: "(\w+)"\n +path: (\S+)\n +lines: \[(\d+), (\d+)\]', header)
    return [(commit, file, int(start), int(end)) for commit, file, start, end in found]


# The expected ranges come from the notes, so an updated citation needs no change here.
CODE_PIN, CODE_FILE, START, END = cited(NOTES[1])[0]
RANGES = {n.split("/")[-1][:19]: r for n in NOTES
          if (r := [[a, b] for commit, file, a, b in cited(n) if (commit, file) == (CODE_PIN, CODE_FILE)])}
SPAN = subprocess.check_output(["git", "show", f"{CODE_PIN}:{CODE_FILE}"], text=True).split("\n")[START - 1:END]
REF_CALLS = {"refs_from": {"id": "UN-02-03-01-030-001"}, "refs_at": {"start": START, "end": END}}
EXTRA = ["--path", "README.md", "--code", "src/main.rs"]
QUESTION = "Where does read_blob reject a missing path?"


def verify(result, cli, expected, incomplete):
    payload = result["structuredContent"]
    assert not result.get("isError")
    assert payload == json.loads(subprocess.check_output(BASE + [PIN] + cli))
    assert payload["repository"] == "unset-sh/undercar" and payload["commit"] == PIN
    assert payload["question"] == cli[-1] and payload["incomplete"] is incomplete
    assert [h["path"] for h in payload["hits"]] == expected
    total = 0
    for hit in payload["hits"]:
        name, start, end = hit["path"], hit["start"], hit["end"]
        blob = subprocess.check_output(["git", "--no-lazy-fetch", "--no-replace-objects",
                                        "show", f"{PIN}:{name}"])
        text = b"".join(blob.splitlines(keepends=True)[start - 1:end])
        assert hit["text"].encode() == text
        total += sum(map(len, text.splitlines()))
    assert payload["source_bytes"] == total <= 8192
    print(cli[-1], len(expected), total, incomplete)


async def check_refs(call, base, code_pin, search_flags):
    search = (await call("search", {"question": QUESTION}))["result"]["structuredContent"]
    assert search == json.loads(subprocess.check_output(base + search_flags + ["--task", QUESTION]))
    if search_flags:
        assert any(h["source_type"] == "code" for h in search["hits"])
        note = (await call("read", {"id": "UN-02-03-01-020-001"}))["result"]["structuredContent"]
        assert note == json.loads(subprocess.check_output(base + ["--note", "UN-02-03-01-020-001"]))
        print("Combined approvals: search and read match CLI at", PIN[:7])
    else:
        assert search["hits"] and all(h["source_type"] == "note" for h in search["hits"])
    cli = base + ["--code", CODE_FILE, "--code-commit", code_pin]
    for name, args in REF_CALLS.items():
        if code_pin == PIN and name == "refs_from":
            continue
        query = ["--refs-from", "UN-02-03-01-030-001"] if name == "refs_from" else ["--refs-at", f"{START}-{END}"]
        result = (await call(name, args))["result"]
        payload = result["structuredContent"]
        assert not result.get("isError") and not payload["incomplete"]
        assert payload == json.loads(subprocess.check_output(cli + query))
        assert payload["commit"] == PIN and payload["code_commit"] == code_pin
        matches = [(h["id"], h["code_ranges"]) for h in payload["hits"]]
        if code_pin == PIN:
            assert matches == [] and payload["source_bytes"] == 0
        elif name == "refs_from":
            assert matches == [("UN-02-03-01-030-001", [[START, END]])]
            assert payload["source_bytes"] == sum(len(line.encode()) for line in SPAN)
        else:
            assert matches == sorted(RANGES.items())
        print(name, code_pin[:7], matches, payload["source_bytes"])


async def session(restricted=False, code_pin=None, combined=False):
    paths = [v for p in (NOTES[:-1] if restricted else NOTES) for v in ("--path", p)]
    base = BASE + [PIN] + paths
    flags = ["--refs-code", CODE_FILE, "--code-commit", code_pin] if code_pin else EXTRA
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
        calls = {"read": {"id": "UN-02-03-01-020-001"}, "search": {"question": QUESTION}}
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
                       ["src/main.rs", NOTES[2], "README.md"], True)
            reply = await call("read", {"id": "UN-02-03-01-020-001"})
            expected = NOTES
            verify(reply["result"], paths + ["--note", "UN-02-03-01-020-001"], [] if restricted else expected,
                   restricted)
            if restricted:
                assert "UN-02-03-01-030-002" not in json.dumps(reply)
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


for flags in (["--include-status", "proposed"], ["--task"], ["--note", "UN-02-03-01-020-001"], [QUESTION],
              ["--refs-code", CODE_FILE], ["--code-commit", CODE_PIN]):
    rejected = subprocess.run(BASE + [PIN, "--path", NOTES[0], "--mcp"] + flags,
                              input=b"", capture_output=True, timeout=5)
    assert rejected.returncode == 2 and not rejected.stdout

for restricted in (False, True):
    asyncio.run(asyncio.wait_for(session(restricted), timeout=15))
for pin in (CODE_PIN, PIN):
    asyncio.run(asyncio.wait_for(session(code_pin=pin), timeout=15))
asyncio.run(asyncio.wait_for(session(code_pin=CODE_PIN, combined=True), timeout=15))
