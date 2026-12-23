---
id: 01a28d6c-3280-75d0-8458-bc32ccb6c320
code: UN-02-00-00-040-002
title: "What can a traversal return to the caller?"
status: archived
archived: {from: proposed, reason: "It belongs to the first search, which `undercar search` replaced"}
by: agent
tags: [security]
---

# What can a traversal return to the caller?

Check repository scope, revision, access, status and disclosure rules before ranking or crossing each target. Withhold any note whose transitive visibility cannot be established, including maps whose headers reveal hidden targets. Never truncate visibility checks at a search limit or give hints about denied records.

Return evidence that adds a relevant fact or qualification. Stop when the task is supported, the eligible evidence runs out or the byte budget prevents further useful additions. [UN-02-04-01-310-003](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-04-01-310-003-linked-evidence.md) evaluates this without a fixed hit count. The hit caps below are controls for the [traversal comparison](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-04-01-310-002-extended-mode.md) only.

| Task search | Automatic hops | Requested hops | Notes explored | Trial hit cap | Source bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Standard | 2 | 3 | 20 | 3 | 8,192 |
| Extended trial | 3 | 5 | 50 | 8 | 32,768 |

Count the root at depth zero. Both start at one hop. Reject requests above the selected maximum. The caller must opt into the extended trial for one complex task. Hops four and five require an explicit depth request. Never switch modes on overflow. Keep the same selector and permissions.

Share one budget across documents, code and notes. Count UTF-8 bytes including YAML, excluding line endings and JSON overhead. Preserve Git ranges and qualifications. Flag omissions when exploration or output limits cut off eligible evidence. Identify unsupported facts without another lookup. Verify citations manually against Git.
