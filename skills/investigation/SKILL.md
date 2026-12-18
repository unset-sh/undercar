---
name: investigation
description: Resolve uncertain approaches or failures through code inspection, targeted research and bounded experiments before substantial planning or fixes.
---

# Investigation

Carry forward settled decisions and choose the consequential uncertainty. Read the relevant code, manifests and local guidance; inspect existing helpers and installed capabilities before proposing new ones. Use available Serena/native search for current code and approved external research when local evidence cannot answer the question.

For substantial design, compare reuse, integration, contribution and custom implementation. Check version-specific official docs and promising projects beyond their READMEs. Follow conventions at each framework boundary. Record a concise recommendation with sources, trade-offs and unresolved questions in the existing change artifact, not a report for every search.

For a failure, reproduce the symptom, check recent changes and isolate the failing boundary. Test a hypothesis instead of making speculative edits; distinguish mitigation from confirmed correction.

When inspection is insufficient, use the smallest authorized isolated experiment:

**Question → existing evidence → experiment → observation → decision or gap → next action.**

State expected behavior and a useful control. Exercise real interactions where they matter. Challenge the harness and assertions as well as the code; a permitted SDK retry is not necessarily a duplicate logical operation. Test pinned project versions by default; evaluate newer releases separately when relevant. Clean up only resources owned by the experiment.

Keep a compact record only when useful: question, tested versions/sources, setup/control, observations, conclusion/limits and next action. Link existing findings rather than duplicate decisions. Lab evidence is not an implemented fix.

Move to [planning](../../guidance/references/planning.md) when the outcome and supported approach are clear and material uncertainties are identified. Block only dependent decisions. Return here when new evidence invalidates an assumption. Stop when the decision is supported; routine tasks with established answers skip extended research. Judge useful decisions and avoided rework, not searches or experiments counted.
