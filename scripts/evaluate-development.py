"""Regenerate development retrieval measurements from the repository root.

Run it at commit 4dba147eedc59431905e892733faa046d8339215 or earlier. Later versions cannot read
the note headers in the commits it measures.
"""

import argparse
import csv
import json
import subprocess
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("batch", nargs="?", default="EVAL-015", choices=["EVAL-015", "EVAL-016", "EVAL-017"])
batch = parser.parse_args().batch
compare = batch == "EVAL-017"
unified = batch != "EVAL-015"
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

if unified:
    commit = "2637712f3f14702cee3eef8cb8a09c552bec8bb8"
    paths.extend(["guidance/references/documentation.md",
                  "docs/evaluations/EVAL-015-development-retrieval.md"])

# Read both frozen inputs from the merge that recorded EVAL-016.
def frozen(name):
    revision = "f3af1ec8d2880cb086f29b5191c5a33f43fa971b"
    blob = f"{revision}:{directory}/EVAL-016-{name}.csv"
    return subprocess.check_output(
        ["git", "--no-lazy-fetch", "--no-replace-objects", "show", blob]
    ).decode().splitlines(keepends=True)


if compare:
    cases = list(csv.DictReader(frozen("questions"), strict=True))
else:
    with (directory / f"{batch}-questions.csv").open(encoding="utf-8", newline="") as source:
        cases = list(csv.DictReader(source, strict=True))
if not cases or len({c["id"] for c in cases}) != len(cases):
    raise ValueError("Expected a nonempty development batch with unique IDs")

command = ["cargo", "run", "--quiet", "--offline", "--locked", "--",
           "--repo", repo, "--commit", commit]
if unified:
    command.append("--task" if compare else "--unified")
for path in paths:
    command.extend(["--path", path])
questions = []
for case in cases:
    case["question"] = (case["question"] or "").strip()
    if not case["id"].strip() or not case["question"] or None in case:
        raise ValueError("Expected an ID and a properly quoted question")
    questions.append(case["question"])

columns = ["id", "source_commit", "hits", "source_bytes", "returned_ranges"]
if unified:
    columns.extend(["source_types", "incomplete"])


def measure(extra):
    output = subprocess.check_output([*command, *extra, "--", *questions])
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
        row = [case["id"], commit, len(hits), result["source_bytes"], ranges]
        if unified:
            row.extend([" ".join(h["source_type"] for h in hits), result["incomplete"]])
        rows.append(row)
    return rows


rows = measure([])
if compare:
    code_paths = [
        "scripts/evaluate-development.py", "scripts/install-bundle.test.ts",
        "scripts/install-bundle.ts", "src/main.rs", "src/notes.rs", "src/passages.rs",
        "tests/retrieval.rs",
    ]
    mixed = measure([arg for path in code_paths for arg in ("--code", path)])
    baseline = list(csv.reader(frozen("results"), strict=True))
    if baseline.pop(0) != columns or [(r[0], r[1]) for r in baseline] != [
        (c["id"], commit) for c in cases
    ]:
        raise ValueError("Frozen results do not match the development batch")
    columns = ["condition", *columns]
    rows = [[name, *row] for name, group in (
        ("baseline", baseline), ("documents", rows), ("code", mixed)
    ) for row in group]

with (directory / f"{batch}-results.csv").open("w", encoding="utf-8", newline="") as out:
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow(columns)
    writer.writerows(rows)
