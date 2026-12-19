"""Regenerate development retrieval measurements from the repository root."""

import csv
import json
import subprocess
from pathlib import Path

directory = Path("docs/evaluations")
commit = "f811a3df07644cc9a3d4a31f2bb82c80d61dfc6b"
repo = "unset-sh/undercar"
# Keep approved inputs independent of expected answers.
paths = [
    "README.md",
    "docs/local-installation.md",
    "guidance/references/testing.md",
    "guidance/references/integration.md",
]

with (directory / "EVAL-015-questions.csv").open(encoding="utf-8", newline="") as source:
    cases = list(csv.DictReader(source, strict=True))
if not cases or len({c["id"] for c in cases}) != len(cases):
    raise ValueError("Expected a nonempty development batch with unique IDs")

command = ["cargo", "run", "--quiet", "--offline", "--locked", "--",
           "--repo", repo, "--commit", commit]
for path in paths:
    command.extend(["--path", path])
questions = []
for case in cases:
    case["question"] = (case["question"] or "").strip()
    if not case["id"].strip() or not case["question"] or None in case:
        raise ValueError("Expected an ID and a properly quoted question")
    questions.append(case["question"])

output = subprocess.check_output([*command, "--", *questions])
responses = [json.loads(line) for line in output.splitlines()]
if len(responses) != len(cases):
    raise ValueError("Expected one response per development question")

rows = []
for case, result in zip(cases, responses):
    if (result["repository"], result["commit"], result["question"]) != (
        repo, commit, case["question"]
    ):
        raise ValueError(f"Unexpected response for {case['id']}")
    hits = result["hits"]
    ranges = " ".join(f"{h['path']}:{h['start']}-{h['end']}" for h in hits)
    rows.append([case["id"], commit, len(hits), result["source_bytes"], ranges])

with (directory / "EVAL-015-results.csv").open("w", encoding="utf-8", newline="") as out:
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow(["id", "source_commit", "hits", "source_bytes", "returned_ranges"])
    writer.writerows(rows)
