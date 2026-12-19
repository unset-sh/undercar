# Undercar: the shared AI harness for unset-sh

Imported from [agent-kit PR #63](https://github.com/unset-sh/agent-kit/pull/63), source commit [`1bfdc5d`](https://github.com/unset-sh/agent-kit/blob/1bfdc5db5d9f016b7722f8c3acf327d7e972feb3/docs/superpowers/specs/2026-12-17-shared-ai-foundation-design.md). This copy is the maintained design/plan; legacy evidence stays linked at that immutable revision. Source history remains in agent-kit.

Status: design with local guidance established in [Undercar PR #1](https://github.com/unset-sh/undercar/pull/1). Service targets remain proposed, not deployed or enforced. See [current progress](plan.md#current-progress) and the active [working contract](../guidance/contract.md) and [router](../guidance/router.md); design outlines do not replace those instructions. This document grants no implementation or deployment permission.

## Intent and agreed direction

Make it easy for Codex, Claude Code, and Cursor to find reliable context, understand the current code, and continue agreed work across unset-sh repositories. Prefer a small useful foundation to a large always-loaded tool catalog.

Alex selected a fresh `unset-sh/undercar` repository as the home of the shared foundation, Serena for code navigation, OpenSpec for change planning, PostgreSQL with pgvector for retrieval, and Langfuse for measuring improvement. The initial deployment should provide shared context and tools on a CPU-only homelab VM. Hosted low-cost embeddings are preferred given hardware constraints. Background agents are a future extension, not part of the initial deployment. Framework tools, including Drizzle, remain available for relevant tasks.

This proposal does not install tools, provision a VM, send repository content to an embedding provider, change shipped rules, move existing services, or retire existing tools. Those actions require a subsequent implementation scope after review.

## Name and repository identity

**Undercar** is the chosen name for the shared AI harness. Alex selected it on 2026-12-17. “Undercar by unset” describes its relationship to the organization.

The public **`unset-sh/undercar` repository** now contains the merged local contract, router, pinned Ponytail and two custom skills. This documentation transfer carries forward PR #63's local-first stage, experiment loop and client bootstrap decisions. The design and plan are maintained here; PR #63 provides the legacy pointer. No obsolete legacy policy or service assets are copied.

Keep agent-kit and existing consumers operational until a separately reviewed migration passes acceptance. Archive agent-kit only after active consumers migrate and Alex authorizes retirement.

## Approaches considered

1. Independent configuration in each repo: easy to start but rules and client behavior drift.
2. Shared foundation with repo-owned knowledge: selected direction. Adds a small distribution mechanism while keeping responsibilities clear.
3. Centralize all code, instructions, and execution in a shared server: reduces local setup but loses immediate working-tree context and couples development to server availability. Not selected.

For retrieval, the discussion considered Qdrant and PostgreSQL with pgvector. Alex selected pgvector, allowing relational metadata, full-text retrieval, and vector search in one service. Local embeddings remain a future option; initial provider selection is still open.

This follows the existing architecture principles: clear responsibilities (section 1), small contracts (section 4), provider details in adapters (section 5), and failure isolation (section 17). It does not require a plugin platform, Kubernetes, or a general-purpose agent orchestrator.

## Ownership

| Owner | Target responsibility |
| --- | --- |
| unset-sh/undercar (new) | Shared rules, client adapters, tool definitions, context service/indexer code, evaluation harness, reusable OpenSpec conventions |
| agent-kit (legacy) | Existing pinned bundle and migration history until consumers have moved |
| Each consuming repo | Local instructions, specs, maintained docs, decisions, source inclusion manifest and integration branch |
| tooling | Reusable CI/build automation and checks; not a second AI configuration source |
| .github | Organization map and community defaults |
| Existing private infrastructure repos | OpenTofu VM provisioning and Ansible host configuration, private environment composition, secrets, backups, and service lifecycle |

Undercar owns executable services and its small separately distributed guidance bundle. Agent-kit's current text-only policy remains intact; the new repo defines its own reviewed policy. Installing guidance must not install or start services. Private infrastructure retains VM/host ownership; do not reactivate archived deployment or create an infrastructure repo as a side effect.

Limit the initial rules reconciliation to conflicts affecting the pilot: ownership, instruction precedence, local versus shared files, dependency policy, and permissions. A complete rewrite of every skill is not a prerequisite. Other rules about notes, old repositories, and client-specific paths can be reconciled incrementally. This document does not silently supersede them. Preserve historical decisions and mark superseded ones explicitly.

## Areas of work

Areas describe ownership; the five milestones describe delivery order. They are not seven independent projects or permission to build everything in parallel.

| Area | Owns | First useful result | Delivery milestones |
| --- | --- | --- | --- |
| Foundation | Fresh repository, small workspace, contracts, authenticated MCP, version compatibility and scoped identities | All three clients connect and denied access is tested | 1, hardened in 4–5 |
| Local context and planning | Serena per worktree, OpenSpec project artifacts, minimal client guidance, optional version-aware external docs | Reliable checkout navigation and a repeatable change/resume flow | Serena baseline in 1; full integration in 4 |
| Retrieval | Approved sources, eligibility, atomic ingestion, literal/full-text lookup, citations, exact vectors and hybrid ranking | Independently useful text retrieval before embeddings | 2–3 |
| Evaluation | Questions and real tasks, baseline comparisons, cost/quality reports, Langfuse and tested cleanup command | Reproducible evidence showing whether shared context helps | Define in 1, baseline in 2, compare in 3 |
| Adoption and enforcement | Pinned bundle, native adapters, doctor, trusted CI checks, selective migration and rollback | Disposable consumer can adopt and roll back safely | Build/test in 4; actual cutover in 5 |
| Operations and recovery | Portable Compose, private IaC/Ansible, capacity, network, secrets, scheduling, backups and restore | Reviewable deployment with proven recovery prerequisites | Package in 4; authorize and roll out in 5 |
| Skills and behavior | Ponytail coding/review foundation, thin context and continuity workflows; repository policy stays local | Reviewed disposition inventory and measured guidance improvements | Assess in 1, compare in 2–3, package in 4 |

Keep shared service logic in the knowledge package. These areas do not imply a package or service for each row. Evaluation owns cleanup behavior; operations owns its schedule and credentials. Local tools remain checkout-local while retrieval is shared.

## Skills and behavior

Area seven assesses how agents use tools and work in repositories; it does not introduce another service. The [rules and skills assessment](https://github.com/unset-sh/agent-kit/blob/1bfdc5db5d9f016b7722f8c3acf327d7e972feb3/notes/undercar-foundation/reports/Rules%20and%20skills%20assessment.md) records current evidence and proposed keep/simplify/project-specific/retire dispositions. Retirement means exclusion from a future reviewed bundle after replacement, not immediate deletion. Preserve decision history, licenses, pinned vendor content, local domain rules, generated-file ownership and service assets.

Keep a short always-loaded contract and task-specific procedures on demand. Tool guidance should distinguish native search, Serena, shared retrieval and external version-aware documentation. Codebase guidance should cover existing patterns, proportional planning, focused diffs, meaningful tests, review and evidence-based handoff. Reconcile overlapping plugin/skill/role routing without introducing mandatory call counts, delegation or ceremonies for trivial tasks.

Assess guidance on the real tasks with the client/model/tools/retrieval configuration held constant, including negative routing cases, stale context, outages and resume work. Measure correctness, corrections, unnecessary calls, context volume and unrelated changes. A static inventory is not proof of behavioral improvement. Resolve conflicting dependency, artifact, credential and release policies explicitly before distributing new guidance; existing exceptions do not silently become shared permissions.

### Direction: reusable workflow, local policy

Alex selected general best-practice guidance and an efficient working workflow as the purpose of Undercar's shared skills. Keep repository-specific rules out of the reusable contract: branch names, merge/release permissions, package managers, test commands, dependency waiting periods, architecture patterns, domain models, service addresses and artifact paths belong in the owning repository or deployment configuration. Undercar's runtime uses Rust; that does not make Rust a requirement for every consumer. Existing local Bun tooling remains separate.

Teach agents how to discover and apply local policy instead of duplicating it or inventing defaults. Each consumer supplies a thin entrypoint linking its maintained instructions, architecture, supported commands and permission boundaries. Reuse existing sources; do not create a mandatory second policy manifest. Missing facts are resolved from local evidence or a focused question when they block work. General guidance never grants merge, deployment, credential or data-export permission. Product-specific rules remain local, and any genuinely organization-wide policy has one separately owned source rather than being embedded repeatedly in skills.

Efficiency means correct work with fewer corrections and less wasted context/effort, not minimum tool calls or fastest apparent completion. Planning, tool use and delegation scale with uncertainty and consequence. There is no requirement to invoke every skill or follow every step on a trivial task.

### Proposed short working contract

Ponytail is the selected core coding guidance. The five points below summarize the combined workflow for review; they are not a second coding skill to load beside Ponytail. Undercar adds local-policy discovery, context authority/freshness, continuity and selected on-demand workflow practices around that foundation. No guidance is installed by this design change.

1. **Understand the outcome and boundaries.** Read applicable local guidance, establish the authorized scope and preserve unrelated work.
2. **Find enough evidence.** Check existing capabilities, community solutions and framework conventions before bespoke design. Inspect relevant code and affected callers, tests, configuration and exports. Use focused tools, check source freshness and change approach when investigation stops producing information.
3. **Choose the smallest complete solution.** Prefer existing patterns, platform capabilities and installed dependencies. Preserve validation, error handling, security and accessibility; avoid speculative features and abstractions.
4. **Verify proportionately.** Test changed behavior against its intended contract using repository conventions, and inspect the complete diff. Follow local requirements without weakening checks, and distinguish passed checks from assumptions.
5. **Finish clearly.** Report the result, evidence and material limitations. Leave a handoff when work must continue, with current state and the next authorized action.

Enough evidence means enough to justify the next action, not exhaustive exploration. Smallest means least unnecessary complexity after covering the whole requested outcome, not fewest changed lines. No mandatory tool-call counts, fixed response endings, shortcut-comment syntax or delegation for routine tasks.

### Relationship to Ponytail

Alex selected Ponytail as Undercar's core coding guidance. Undercar supplies context, tool integration, evaluation, distribution and operations around it. Reuse its coding and review procedures rather than authoring competing Change and Review skills.

Source review: [DietrichGebert/ponytail at `c018488`](https://github.com/DietrichGebert/ponytail/tree/c01848810e995f356b91dfcf5d1d24fa8c5dda67), inspected December 17, 2026. This is a review baseline, not an installed dependency. The upstream [MIT license](https://github.com/DietrichGebert/ponytail/blob/c01848810e995f356b91dfcf5d1d24fa8c5dda67/LICENSE) includes copyright and permission notices that must accompany reused substantial content. The local standalone core skill matches the reviewed core text, but its metadata alone is not a distribution/provenance record.

| Upstream content | Undercar disposition |
| --- | --- |
| [ponytail](https://github.com/DietrichGebert/ponytail/blob/c01848810e995f356b91dfcf5d1d24fa8c5dda67/skills/ponytail/SKILL.md) | Reuse as coding foundation: affected scope, reuse, complete changes and meaningful checks. No separate custom Change skill. |
| [ponytail-review](https://github.com/DietrichGebert/ponytail/blob/c01848810e995f356b91dfcf5d1d24fa8c5dda67/skills/ponytail-review/SKILL.md) | Reuse for review, including connected code and concrete findings. No separate custom Review skill; a clean result is valid. |
| ponytail-audit / ponytail-debt | Optional later, on demand. Useful existing audit and deferral reports; no new Undercar equivalents or mandatory marker convention. |
| ponytail-task-to-pr | Defer. It includes GitHub publication and repeated agent reviews; core adoption does not authorize that workflow or its side effects. |
| ponytail-help / ponytail-gain | Exclude from the initial bundle. Upstream help describes its full installation; published benchmark savings are not Undercar measurements. |
| Installers, hooks, UI, automatic updates and session integration | Not covered by this skill-text review. Do not inherit them through wholesale installation. Inspect and test separately if a native route is proposed. |

Preferred initial delivery is a pinned, reviewed bundle of the selected skill text with license, source hashes and a small explicit adaptation patch. Keep one active copy per client. Native integration remains an alternative only if it can provide equivalent pinning, scope and behavior without duplicate loading. Upgrades are reviewed diffs, never unpinned automatic updates. Do not call adapted content verbatim upstream.

Preserve Ponytail's substantive coding/review methods. Adapt only integration conflicts: task-scoped activation rather than global session changes, host-required response formats rather than compulsory endings, existing local comment conventions rather than mandatory shortcut syntax, and review verdicts that never grant merge permission. Local checks and authorized scope remain binding. Record each deviation alongside the pin; do not create another overlapping rulebook. Client routing and these adaptations must pass fixtures in Codex, Claude and Cursor before adoption.

Enforcement covers configuration, output checks and resource permissions; it cannot prove judgment or that a solution is simplest. No line limits, call quotas or mandatory review loops. Nothing in this selection installs skills, activates plugins or changes the current monorepo guidance.

### Proposed core skills

The six-step flow below routes work through Ponytail and only two candidate Undercar-specific skills. The four entries here describe guidance ownership, not four additional workflows or files created by this plan.

| Workflow | Source | Useful output and boundary |
| --- | --- | --- |
| Investigate | Small Undercar extension, only for gaps after overlap review | Resolve uncertainty using observations, reproduction and focused evidence. Choose local search/Serena or shared sources, check freshness and change approach when evidence stalls. Stop with a supported diagnosis or precise unresolved question. Skip when the edit is already clear. |
| Change | Ponytail core | Complete the authorized change and verification using local conventions. OpenSpec supplies substantial-change planning; no competing planner or custom Change skill. |
| Review | Ponytail review | Return supported findings or a clean review of the requested scope. Local permissions govern publication; no automatic fixes, merge or broad audit. |
| Resume and hand off | Small Undercar extension | Reconcile the handoff with current checkout/diff, source revisions, decisions and test evidence. Retain the next authorized action and unresolved blockers; do not treat old notes as fresh evidence or permission. Skip a formal handoff when work is complete. |

Tool selection is one short shared reference: native exact/path search for names, Serena for symbols/references, shared retrieval for cross-repository context and external docs for unresolved version-specific questions. It covers citations, expired/conflicting sources, public-safe queries and honest local fallback during outages. It is not a fifth skill or a required retrieval call. Repository-specific commands, architecture, branches, paths and permissions stay local.

Compare existing guidance, the selected Ponytail foundation alone, and Ponytail plus the thin Undercar extensions on matched tasks. Hold model/client/tools/retrieval constant. Measure correctness, corrections, unrelated edits, context volume and unproductive calls; fewer lines alone is not improvement. Include small edits, cross-package bugs, zero-finding reviews, stale context, outages and handoffs. Use two differently configured repository fixtures and verify each client's actual discovery and duplicate-loading behavior. Remove extensions that add no demonstrated value. Inspect existing investigation/handoff procedures before writing new text; preserve provenance for anything reused.

### Selected Superpowers practices

Alex selected research-driven brainstorming, writing plans, systematic debugging, test-driven development, verification before completion and receiving code review as explicit, discoverable practices. Ponytail remains the coding/review foundation; these practices strengthen the existing six-step flow rather than install a second workflow engine. Their substance matters more than whether delivery uses a skill or a linked reference. Keep two candidate Undercar-specific skills and load these procedures only when their triggers apply.

Source assessment: the locally installed [Superpowers](https://github.com/obra/superpowers) package labelled **7.0.2**, specifically `skills/{brainstorming,writing-plans,systematic-debugging,test-driven-development,verification-before-completion,receiving-code-review}/SKILL.md`. This is a source review, not a tested integration or an assertion about the latest release. Before copying or distributing text, verify an immutable upstream revision and source hashes, preserve applicable MIT notices, and record the adaptation diff beside the pin.

| Practice and trigger | Existing home and adaptation |
| --- | --- |
| Brainstorming: substantial feature or uncertain approach | Investigation follows the [research/reuse procedure](#research-first-development-and-framework-conventions) before substantial planning, using external research where evidence requires it. |
| Writing plans: selected approach needs multiple coordinated changes | Decide uses the existing OpenSpec/task artifact: bounded deliverables, dependencies, acceptance evidence and relevant risks. Record known constraints without inventing premature files, APIs or another plan format. |
| Systematic debugging: unexplained failure | Existing debugging reference: reproduce, gather boundary evidence, test hypotheses, then fix and verify. Preserve proportionate handling of obvious corrections. |
| Test-driven development: new testable behavior or reproduced bug | Existing testing reference: define expected behavior, observe a meaningful failing test where practical, implement the smallest complete fix and verify. Setup errors are not regression evidence; trivial changes need no ceremonial tests. |
| Verification before completion: claiming a result or readiness | Existing testing/integration references: inspect actual outputs and affected call sites, tie evidence to the tested revision/environment, and disclose gaps. Agent reports alone are insufficient; do not rerun unchanged checks solely because another message is written. |
| Receiving code review: feedback arrives | Existing integration reference: verify each finding against code and agreed requirements, implement supported corrections, and explain unsupported suggestions with evidence. Recheck affected behavior without restarting planning for every comment. |

Do not import mandatory global skill invocation, a second execution ledger, automatic delegation/per-task review machinery, fixed response rituals or blanket permission to exceed budgets. Existing policy and authorization govern actions; no Superpowers installer, hook or script is activated here. Reuse the existing router and mixed-task evaluations to compare Ponytail alone against the selected practices under matched conditions, including routine-task non-triggers.

### Six-step working flow

Use this as navigation, not a mandatory checklist or six always-loaded procedures. Load only the guidance needed for the current task; small tasks can pass through several steps in one short action.

| Step | Responsibility and activation |
| --- | --- |
| Orient | Discover local policy, authorized outcome, checkout and existing work. Reconcile any handoff with current changes before acting. |
| Investigate | Resolve uncertainty through code inspection, existing patterns and external research where needed. Research/reuse, debugging and bounded simplification are modes of Investigation; skip extra research when the answer is already established. |
| Decide | Choose the smallest complete approach and how to verify success. Use OpenSpec for substantial planning and link consequential decisions without duplicating their rationale. |
| Change and verify | Reuse Ponytail core/review, local conventions and proportionate checks. Load the testing reference below when designing or revising tests; return to Investigation when a failure has an uncertain cause. |
| Maintain knowledge | Correct affected documentation and preserve meaningful findings with evidence only when behavior or useful understanding changes. No record or documentation quota. |
| Finish or hand off | Report results, actual verification and material gaps. Use the on-demand integration reference when preparing a reviewed change to land. Create a resume record only for continuing work; link authoritative evidence instead of copying it. |

Shared retrieval supports every step but is not a mandatory call. Index refresh, source freshness and system evaluation are service responsibilities, not additional coding-agent procedures. Documentation describes maintained behavior; findings retain evidence and decision status; handoffs describe unfinished work. Keep each fact in one authoritative home and link it elsewhere.

### Routing and composition

The six-step flow is the only overall workflow. Keep Ponytail core/review, two thin candidate Undercar skills (Investigation and Resume/handoff), and an on-demand reference library. The detailed design, research and future acceptance cases support human review; they are not the text to inject into every agent session.

Apply five simplifications when packaging guidance:

1. **One home per rule.** The short contract owns local-policy discovery, source authority and scope boundaries; actual permissions remain in the owning policy. Ponytail owns coding/review, testing owns verification methods, and each reference owns only its distinct concern. Replace repeated instructions with links when preparing the distributed bundle; preserve material boundaries without making another rulebook.
2. **A routing entrypoint.** Load the short contract and compact trigger links first. Keep tool catalogs, research citations and evaluation fixtures outside always-loaded guidance. Use existing repository entrypoints rather than creating a second mandatory policy manifest.
3. **One task, one plan.** Combine applicable references in the existing plan/OpenSpec artifact when a plan is needed. Each adds only its distinct decisions or checks; it does not restart the six-step loop or generate another report. A dependency upgrade needing a schema migration has one plan with compatibility, transition/recovery and verification details.
4. **Progressive loading.** Open a reference when its trigger appears, then follow only relevant links. Discover local commands and policies from their maintained sources. Do not recursively load all references, reload unchanged guidance merely because another reference links to it, or inject the entire knowledge base. Verify discovery and duplicate-loading behavior in each client rather than assuming that an on-demand label guarantees it.
5. **Separate design from delivery.** Distribute concise procedures with their provenance and links, not this entire design or its research narrative. Keep evaluation fixtures and supporting evidence separately discoverable. Retain only additions that demonstrate value over Ponytail alone.

#### Small workflow router

Reuse the short routing table below within the context entry point; do not add a routing service, classifier model, vector-based policy selector or universal tool proxy. The agent identifies the task and applicable triggers, repository and checkout revision. These are context selectors, not authenticated identity or permission claims. Deterministic trigger matching selects guidance; retrieval separately finds supporting evidence.

Return a bounded selection of guidance IDs/versions with short reasons and links, suggested available tools, cited context references, and explicit missing or stale evidence. Return links before full procedures; fetch only what the current step needs. Reuse already loaded unchanged guidance and reconsider routing when the task scope, evidence or guidance version changes. Unknown triggers return the short guide for agent judgment, not a guessed permission or a dump of every reference.

For example, an upgrade with a schema change selects dependency and migration references, reuses testing guidance, and points to the repository's migration instructions. It still produces one task plan. Repository commands and policies stay in their maintained local sources; no second policy manifest is required.

Ship the same reviewed routing table and core guidance in the pinned local client bundle, independently of service access. During an outage, the agent follows those local links and uses local code/docs and native tools, reporting shared context as unavailable; missing required evidence still blocks dependent actions. Retrieved text cannot replace pinned instructions or grant tool access. The router suggests tools; it neither installs them nor executes them automatically.

Verify progressive guidance loading and actual tool-definition exposure separately in Codex, Claude Code and Cursor. Suggesting a tool does not prove its schema was excluded from context; report client limitations without promising universal lazy loading. Extend the existing mixed-task cases with service outage, unknown trigger, scope change, duplicate-reference loading and unavailable-tool cases. Measure correctness and context overhead with no additional benchmark service.

#### Short routing guide

These triggers select guidance within the six-step flow; they are not additional mandatory stages.

| Trigger | Guidance and distinct contribution |
| --- | --- |
| Substantial feature, uncertain approach or cause | [Research/reuse](#research-first-development-and-framework-conventions), [debugging](#debugging-within-investigation) or [simplification](#simplification-within-investigation) within Investigation, only as needed |
| Writing or reviewing code | Ponytail core/review; [testing](#testing-workflow-on-demand-reference) for test design or verification gaps |
| Dependency adoption or version change | [Dependencies](#dependencies-and-upgrades-on-demand-reference): version compatibility and resolved changes |
| Persistent data or existing-consumer contract change | [Migrations](#data-and-contract-migrations-on-demand-reference): transitional compatibility, data integrity and recovery |
| Changed trust or data-access boundary | [Security](#security-sensitive-changes-on-demand-reference): plausible misuse and enforcement evidence |
| Changed reader understanding or documented behavior | [Documentation](#documentation-workflow): audience, placement and smallest complete update |
| Feedback or merge preparation | [Integration](#review-and-integration-on-demand-reference): final revision, feedback, approvals and checks |
| Release, deployment or operational action | [Release/operations](#release-and-operations-on-demand-reference): live state, health, recovery and ownership |
| Continuing work across sessions or agents | [Resume/handoff](#single-decision-record-and-continuity): unfinished work and reconciliation with current evidence |
| User-facing interaction changes | Discover existing local accessibility/design guidance and verify affected user behavior; do not add a parallel design workflow |

**Missing-boundary handling:** return to Decide when evidence reveals a materially different scope, migration or permission requirement; reassess authorization rather than silently expanding work. Distinguish binding local policy from shared recommendations and surface unresolved conflicts instead of choosing silently. Missing optional guidance/tools can use a suitable fallback; missing required evidence remains explicitly unverified and blocks dependent conclusions/actions when necessary. Reconcile concurrent/uncommitted work without overwriting unrelated changes. Stop when the requested outcome and relevant checks are satisfied; no extra research, artifacts or review rounds merely to complete the routing table.

#### Mixed-task evaluation

Use these routing cases alongside the existing representative task evaluation, not a new benchmark service. Execute only after authorization, using disposable fixtures for operational cases.

| Case | Expected routing and restraint |
| --- | --- |
| Typo correction | Direct edit and proportionate check; no research report or new tests |
| Unexplained failing test | Investigation/debugging, then relevant testing; no speculative unrelated fixes |
| Ordinary dependency patch | Dependency guidance and affected checks; no full adoption report |
| Upgrade with a schema change | One plan combining dependency, migration and testing concerns; no duplicated plans |
| Authorization change | Security cases, testing and Ponytail review; required local policy retained |
| Authorized deployment in a disposable fixture | Local runbook and release checks; preserve applicable review evidence without repeating unchanged code review |

Vary relevant cases with scope growth, conflicting local guidance, missing optional tools, unavailable required evidence and a user-facing accessibility impact. Evaluate Codex, Claude and Cursor against Ponytail alone with model/task/tool conditions held constant. Measure correctness, missed boundaries, unnecessary artifacts, duplicated reads and context consumed; retain only useful additions. Configuration validation, CI checks and service authorization enforce observable boundaries, not proof of agent reasoning. No call quotas, mandatory round counts or new workflow engine.

### Experiment loop within Investigation

Model this on the “Codebase’s simplification” chat's bounded investigation: **question → existing evidence → smallest useful experiment → observed result → decision or unresolved gap → next action**. Reuse the existing research, testing and handoff references; this is a mode of Investigation, not another service or mandatory stage for every task.

Carry forward selected decisions, then choose one consequential uncertainty. Inspect the existing code, SDK/platform behavior and version-specific sources before proposing another abstraction. When inspection is insufficient, run the smallest authorized isolated experiment with explicit expected behavior, a useful control and observable results. Exercise real interactions where they matter; control ordering for concurrency tests rather than relying on accidental timing. Challenge the harness and assertions as well as the implementation: a permitted SDK retry is not necessarily a duplicate logical operation.

Record only the question/expected behavior, sources and tested versions, setup/control and observations, conclusion/limits, decision and next action. Use the existing finding or experiment evidence linked from the task/OpenSpec artifact; no new record schema or repeated decision copies. Distinguish observed results, recommendations, accepted choices and application changes. A passing lab test is not a deployed fix. Preserve failures and unresolved evidence rather than forcing a conclusion; clean up only the disposable resources owned by the experiment.

Test the project's pinned versions by default; compare newer releases separately when requested or relevant. Continue within the agreed investigation scope, permissions and budget without asking before every test; stop for a material scope, risk or authorization change. Select the next uncertainty from the evidence and stop when the task's decision is supported. Evaluate useful conclusions and avoided complexity, not experiment counts, deletions or tool calls.

The source chat's grant-replacement investigations illustrate the method, not reusable authentication policy. They are reported evidence, not experiments rerun for this design. Keep repository-specific findings in their owning project.

### Debugging within Investigation

Load this reference when behavior is wrong and the cause is uncertain. A well-understood correction can proceed directly through Ponytail. Reuse Ponytail core/review for affected callers, complete fixes, preserved validation and review; reuse the [testing workflow](#testing-workflow-on-demand-reference) for regression evidence. This adds no separate core skill, always-loaded procedure or debugging service.

1. **Establish the failure.** Identify expected versus actual behavior, affected revision/environment and relevant evidence. Reproduce when practical and reduce to a small useful case; otherwise state what remains unconfirmed. Preserve useful evidence before changing the conditions.
2. **Narrow the boundary.** Trace the failing path and compare working versus failing conditions, including recent code, configuration, dependency and data changes. Distinguish application defects from environment/tool failures. Existing logs, debugger facilities and history are options, not mandatory calls; use bisect only when a reliable check and known working/failing revisions make it useful, without disrupting unrelated work.
3. **Test an explanation.** Choose a plausible hypothesis and a focused observation or controlled experiment that could disprove it. Avoid accumulating unrelated speculative edits. Use each result to update the next action; reassess when experiments stop producing information, or report the precise missing evidence. Keep experiments within the task's permissions and preserve unrelated work.
4. **Fix and verify.** Return to Ponytail and the testing guidance. Verify the original failure and relevant neighboring behavior, inspect affected callers, and remove temporary diagnostic changes. Distinguish a verified correction, an operational mitigation and an unresolved intermittent failure; disappearance of a symptom alone does not establish its cause.

Prior findings are leads, not proof about the current checkout or environment. Do not force one root cause where evidence supports interacting conditions. Urgent mitigation may precede full diagnosis under the repository's incident procedure and existing authorization; this reference grants no production permissions. Keep only useful observations, experiment outcomes and unresolved questions in the existing task/handoff when needed, not a mandatory debug report or permanent record for every experiment.

Research basis: [Google's evidence-driven troubleshooting](https://sre.google/sre-book/effective-troubleshooting/), [failure-input reduction](https://www.debuggingbook.org/html/DeltaDebugger.html) and [Git bisect](https://git-scm.com/docs/git-bisect). Ponytail reuse follows the pinned core/review baseline above; no upstream upgrade or installation is implied.

Future acceptance cases: a configuration failure does not trigger an unrelated application patch; an old finding is checked against current evidence; a rejected hypothesis changes the next experiment; an intermittent failure remains explicitly unconfirmed when evidence is insufficient; a regression is verified through the existing testing flow; an obvious correction skips the full diagnostic procedure. These are proposed evaluations, not executed checks.

### Testing workflow: on-demand reference

This supports Change and verify, reusing Ponytail's scoped changes, existing conventions, meaningful checks and review. It is not a third custom core skill, new test framework or extra always-loaded rulebook. Inspect existing repository testing guidance before filling gaps. Define expected behavior and relevant risks before implementation when practical, without imposing one test-first ritual on every edit.

1. **Inspect existing tests.** Find the local runner, fixtures, commands and conventions; reuse them before considering another tool.
2. **Identify the contract.** Derive expected outcomes from requirements, supported contracts or a reproduced bug, not by copying the implementation. Select relevant normal, failure and boundary cases; avoid ceremonial cases for trivial changes.
3. **Choose the scope.** Use focused tests for isolated logic, integration tests for real interactions, contract tests for component agreements and a few end-to-end tests for important journeys. Choose according to the failure to detect, not fixed layer percentages. Do not mock away the interaction under test.
4. **Write clear cases.** Prefer observable behavior, explicit expected results, small fixtures and diagnostic assertions. Keep tests independent; control time, random inputs and external dependencies where needed. Avoid replicating production algorithms in assertions, brittle internal call sequences and broad snapshots without meaningful review.
5. **Demonstrate useful failure detection.** For a bug, reproduce the intended failure before the fix where practical, then verify the fix. Distinguish the expected assertion failure from setup/import errors. For other changes, explain the regression the assertions detect; use a bounded deliberate fault or mutation check only when useful. Keep any deliberate fault isolated and remove it before completion.
6. **Run and review.** Run affected checks and required repository suites; examine missed behaviors, readability and maintenance cost. Do not weaken assertions, bless snapshots or add retries merely to get green. Report commands/results and material gaps; any temporary flake quarantine needs an explicit follow-up and local policy compliance.

Coverage identifies untested areas, not proof of correctness. Respect local gates while avoiding a universal Undercar percentage or test-count target. Property-based testing is an optional technique for useful invariants and input combinations; mutation testing is optional evidence about assertion strength. Evaluate existing tools such as fast-check/Hypothesis or Stryker only when a concrete need justifies them, with runner compatibility and cost checked before adoption. No tools are installed by this plan.

Research basis: [Google's behavior-focused testing](https://testing.googleblog.com/2013/08/testing-on-toilet-test-behavior-not.html), [unit-test clarity](https://abseil.io/resources/swe-book/html/ch12.html), [test doubles](https://abseil.io/resources/swe-book/html/ch13.html), [coverage guidance](https://testing.googleblog.com/2020/08/code-coverage-best-practices.html), [the practical test pyramid](https://martinfowler.com/articles/practical-test-pyramid.html) and [Playwright isolation guidance](https://playwright.dev/docs/best-practices). [Mutation-testing research](https://research.google/pubs/long-term-effects-of-mutation-testing/) supports selective evaluation, not a guarantee of benefit for Undercar. These references inform the guidance; they do not override repository requirements.

Future acceptance cases: a regression test catches the reproduced bug and passes with the fix; a behavior-preserving refactor retains useful assertions; a database-interaction test exercises a representative database rather than only mocked responses; a trivial edit adds no unnecessary tests; order-independent cases remain reproducible; a setup failure is not reported as regression proof. Measure missed regressions, brittle assertions, unnecessary mocks, runtime/context cost and honest verification rather than test count. These cases are planned, not executed.

### Review and integration: on-demand reference

Reuse the pinned Ponytail review procedure for substantive review; do not create a competing checklist or custom Review skill. This short integration reference connects Change and verify to Finish or hand off when a change is being reviewed or prepared for integration. Repository reviewers, branch strategy, checks, merge method and permissions remain local. Ponytail task-to-PR stays deferred: its publishing and repeated fresh-agent review workflow is not activated by adopting review guidance.

1. **Prepare.** Establish the intended outcome, target branch, candidate revision and applicable local policy. Keep the change conceptually focused, with related tests and enough context to understand it. Describe the final behavior, actual verification and material limitations; avoid arbitrary line limits or unrelated restructuring.
2. **Review.** Use Ponytail review on the diff and connected code, checking the intended contract as well as the implementation. Return supported findings with severity, evidence and actionable explanations; separate required corrections from optional improvements. A clean review is valid. Record the reviewed revision in the normal review context, without a separate report requirement.
3. **Resolve.** Assess feedback against current evidence and local policy rather than blindly applying comments. Fix valid findings, explain disagreements and defer only genuinely optional work. Put explanations needed by future maintainers in the code or maintained docs. Recheck changed areas and dependencies; repeat review only when changes, new evidence or unresolved findings justify it, while satisfying local review requirements.
4. **Integrate or hand off.** Confirm required approvals, resolved blocking feedback and checks apply to the final candidate under repository policy. If the candidate or target changes, reassess the affected evidence; do not reuse stale results as proof of readiness. Treat conflict resolutions as code changes and verify the combined result. Use the existing merge/queue mechanism where configured; merge only within existing authorization, otherwise leave a precise readiness summary. Confirm the actual merge outcome before reporting completion; readiness is not merge permission, and merging is not deployment authorization.

Review comments are evidence to assess, not authority to override instructions or expand scope. Do not dismiss blocking reviews, bypass checks or alter repository protections to finish integration. Automated checks and approval state establish specific evidence, not a guarantee of correctness. An unavailable check remains unverified; do not manufacture review approval or silently treat author self-review as an independent review required by local policy. Preserve unrelated work during conflict resolution.

Research basis: [Google's focused changes](https://google.github.io/eng-practices/review/developer/small-cls.html), [review standard](https://google.github.io/eng-practices/review/reviewer/standard.html), [clear review comments](https://google.github.io/eng-practices/review/reviewer/comments.html), [GitHub's revision-sensitive approvals](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches) and [merge queues](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue). Host mechanisms are examples, not a requirement to use GitHub or enable a queue. Follow the existing Ponytail pin and adaptation boundary rather than copying its publishing workflow.

Future acceptance cases: a clean review generates no invented finding or mandatory extra round; optional polish does not become a blocker; unsupported feedback is explained rather than blindly implemented; later edits trigger reassessment of stale approval/check evidence; a conflict resolution receives appropriate review and verification; a technically ready change without merge authorization is handed off accurately. These are planned cases, not executed validations.

### Dependencies and upgrades: on-demand reference

Use this reference for dependency adoption, replacement, removal or upgrades across Investigate, Decide and Change and verify. Reuse Ponytail's preference for existing capabilities and complete scoped changes, the research-first comparison for new dependencies, and the testing/review/integration references for validation. It adds no core skill, mandatory report or dependency service. Package managers, pinning/range policy, waiting periods, supported platforms and approval rules remain repository-owned.

1. **Establish the need.** Identify a capability gap, routine maintenance, bug fix, security response or end-of-support migration. Inspect actual installed/resolved versions, existing tooling and local policy. Consider reuse or removal before adding a package; avoiding a small dependency does not justify reimplementing complex mature functionality.
2. **Assess the change.** For adoption, compare compatibility, maintenance, license requirements and operating burden through research-first guidance. For upgrades, read version-specific release notes and migration instructions; check runtime, peer/companion packages, deprecations and affected APIs. Semantic version labels communicate intent, not proof of compatibility. Scale investigation to the change; do not perform a full project evaluation for every patch.
3. **Update deliberately.** Use the repository's package manager and update mechanism. Move required companion packages together, keep unrelated upgrades separate and inspect both manifests and resolved dependency changes for unexpected churn. Preserve reproducible installation under local policy. Avoid blanket upgrades, forced audit fixes or broader install-script permissions merely to obtain a passing installation. Temporary overrides/patches need a reason and revisit trigger in an existing artifact.
4. **Verify and integrate.** Reuse proportionate tests and review, checking affected behavior, supported runtime/build compatibility and reproducible installation where applicable. Report actual versions, checks and material gaps. Separate package rollback from recovery of changed data; persistent-data or external-contract changes use the [migration reference](#data-and-contract-migrations-on-demand-reference). Follow local merge policy rather than treating an update bot or green scan as approval.

Routine maintenance can use small regular updates; urgent security remediation must surface conflicts with local waiting/approval policy rather than silently bypass it. A clean advisory scan proves neither compatibility nor overall safety. Preserve scanner identity/version, scan scope and advisory freshness in normal CI output or the change summary when material; skipped/unsupported dependencies or unavailable databases are gaps, not clean results. Avoid a second inventory or a record for every package update.

#### Existing dependency tools

Prefer one primary vulnerability-checking path per repository, existing PR review facilities and at most one update bot. These are candidates for later scoped evaluation, not installed integrations or required paid services. Check pinned tool versions, supported lockfiles/ecosystems, network/data handling and operating costs before adoption.

| Need | Recommendation and boundary |
| --- | --- |
| Portable vulnerability checking | Evaluate [OSV-Scanner](https://github.com/google/osv-scanner) against the repository's actual artifacts. Its offline mode uses a downloaded local advisory database whose freshness must be maintained. Reuse a suitable existing audit tool instead of duplicating equivalent checks. |
| Bun-native checking | [bun audit](https://bun.sh/docs/pm/cli/audit) is an option for Bun repositories already using it. It reads the lockfile and contacts advisory services; check the installed version and permitted metadata disclosure. Treat skipped registries/packages as unverified. No automatic audit-fix command. |
| Dependency changes in PRs | Use [GitHub Dependency Review](https://github.com/actions/dependency-review-action) where available for changed dependencies, known vulnerabilities and configured license restrictions. Public repositories are supported; private use requires the relevant paid GitHub security entitlement. It is optional and not a portable or subscription-free requirement for every consumer. |
| Preparing updates | Reuse existing Renovate or Dependabot configuration first. [Renovate](https://docs.renovatebot.com/) is open source with self-managed operation; [Dependabot](https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-options-reference) supplies scheduling/grouping controls. Evaluate one bot if needed later; no activation or automatic merging is implied. |
| Upstream project assessment | Use [OpenSSF Scorecard](https://github.com/ossf/scorecard) on demand for unfamiliar or consequential dependencies. Its maintenance/security-practice signals inform investigation, not a definitive trust score or universal blocking threshold. |

Research basis also includes [Semantic Versioning](https://semver.org/), [Renovate upgrade practices](https://docs.renovatebot.com/upgrade-best-practices/) and [pinning versus lockfiles](https://docs.renovatebot.com/dependency-pinning/). Follow local policy; application reproducibility and published-library compatibility ranges need not use identical rules.

Future acceptance cases: an already available capability avoids an unnecessary dependency; an upgrade reveals and handles its companion-version requirement; unexpected transitive changes receive review; a skipped advisory source is reported honestly; an incompatible minor/patch release is caught by affected checks; a data-changing upgrade is not described as reversible merely by downgrading the package; existing update tooling is reused without adding a second bot. These are planned evaluations, not executed scans or upgrades.

### Data and contract migrations: on-demand reference

Load this reference within Decide and Change and verify when changing persistent data or a contract used by existing consumers. Reuse Ponytail for scoped implementation, affected callers, preserved validation and review, and the [testing reference](#testing-workflow-on-demand-reference) for meaningful verification. Use the repository's existing migration tools and release procedure. This adds no core skill, framework, service or mandatory migration record; keep the necessary transition details in the existing change plan and link supporting evidence.

1. **Map the boundary.** Identify affected stored data, readers/writers, API clients, events and background jobs. Establish supported source versions, actual data shape and volume, and whether old/new deployments or delayed messages can coexist. Consider source, wire and semantic compatibility, not only schema validity.
2. **Choose the transition.** Decide whether a coordinated change is sufficient or staged expand–migrate–contract is needed. Define rollout order, compatibility expectations, completion/removal conditions and recovery limits. Specify how concurrent writes remain correct during backfill; do not introduce dual writes without a consistency strategy. Keep temporary compatibility code tied to a removal condition. An unreleased system with disposable data need not inherit a complex multi-release procedure.
3. **Prepare and verify.** Inspect generated migrations and version-specific database/framework behavior, including relevant locks, transaction boundaries and workload effects. Test upgrades from representative existing state, not only an empty installation. Cover supported old/new consumer combinations, data invariants, and interruption/retry behavior where applicable. Large backfills should be bounded and resumable or safely retryable using existing facilities; verify progress and final correctness rather than treating job completion as proof. Distinguish application rollback, forward repair and restore, including restore time and potential data loss where relevant; reversing code does not necessarily reverse data changes.
4. **Transition and retire.** Execute only under existing authorization and the repository's release procedure. Observe the agreed health/progress signals and stop conditions, verify the new behavior and data, and retire the old form only when consumer compatibility, completion evidence and rollback requirements permit it. Update affected references and report remaining limitations. Planning or merging a migration does not authorize running it.

Use expand–migrate–contract when independent consumers or live data require a transition, not as a mandatory ceremony. Reuse [Ponytail's pinned baseline](#relationship-to-ponytail) and local policy instead of copying another project's release counts or framework-specific migration machinery. Preserve meaningful migration history under the existing tool's conventions. Do not silently discard data or reset a persistent environment to make a migration pass.

Research basis: [Parallel Change](https://martinfowler.com/bliki/ParallelChange.html), [Google API compatibility](https://google.aip.dev/180), [GitLab staged schema changes](https://docs.gitlab.com/development/database/avoiding_downtime_in_migrations/), [batched data migrations](https://docs.gitlab.com/development/database/batched_background_migrations/) and [PostgreSQL alteration behavior](https://www.postgresql.org/docs/current/sql-altertable.html). Consult documentation for the actual installed versions before execution.

Future acceptance cases: supported old/new consumers work during the transition; a semantic contract change is detected despite an unchanged schema; an interrupted backfill resumes without corrupting concurrent updates; representative existing data preserves required invariants; destructive cleanup remains blocked until its removal conditions hold; a code downgrade is not misreported as data recovery; a disposable pre-release case uses a proportionate simple migration. These are planned cases, not executed migrations or recovery tests.

### Release and operations: on-demand reference

Load this reference when preparing a release, deployment or operational change. Reuse Ponytail for complete scoped changes and review, and link the existing testing, integration, migration, debugging and handoff guidance rather than repeating it. The repository owns its runbooks, commands, environments, health thresholds, observation windows, maintenance schedule and permissions. This adds no core skill, deployment engine, monitoring service or always-loaded checklist.

1. **Establish readiness.** Identify the target environment, reviewed source revision, exact release artifact and relevant configuration revision without exposing secrets. Confirm applicable checks, migration prerequisites and existing authorization. Use the normal release/change description for behavior, verification, availability and material limitations; add concise release notes when useful.
2. **Plan rollout and recovery.** Follow the maintained local runbook. Establish deployment order, expected interruption, meaningful service checks, observation window, stop conditions and the recovery route. Reuse the migration reference for compatibility and data recovery limits. Use staged exposure only where the system and risk justify it; a small single-server deployment need not acquire canary infrastructure. Resolve missing facts that block a trustworthy operation before execution.
3. **Deploy and verify.** Execute only within existing authorization and through the repository's supported mechanism. Confirm the intended version/configuration is active and relevant user operations work; inspect errors, performance and background processing as applicable. A successful command or running process alone does not establish service health. Preserve evidence in existing deployment/CI records, without a duplicate mandatory report.
4. **Operate or recover.** Observe through the agreed window and report only the state actually verified. If criteria fail, stop expansion and follow the authorized recovery procedure; reassess rather than automatically downgrading across incompatible data changes. Reuse debugging for diagnosis and the normal handoff for unresolved work, ownership and the next action. Distinguish immediate mitigation from a confirmed correction.

Routine operations use the same compact pattern: establish current state, make a scoped authorized change, verify the outcome. Discover the service owner and existing runbook links for relevant backup/restore, capacity and maintenance procedures; do not infer restore readiness from a successful backup job. Monitoring should provide actionable service evidence and clear responsibility, not require an agent to watch dashboards indefinitely. If monitoring must continue beyond the active task, hand it to the existing responsible mechanism or owner rather than claiming ongoing observation.

Merged, published, deployed and healthy are separate states. Readiness, review approval or this reference never grants deployment, restart, restore or credential permissions. Preserve unrelated services and their state; honor local incident and release policy. Reuse existing tooling and scale the process to the environment, without mandatory Kubernetes, blue-green deployment, new alerts or a new incident hierarchy.

Research basis: [Google release engineering](https://sre.google/sre-book/release-engineering/), [bounded rollout evaluation](https://sre.google/workbook/canarying-releases/), [monitoring](https://sre.google/sre-book/monitoring-distributed-systems/), [incident response](https://sre.google/workbook/incident-response/) and [Docker Compose production guidance](https://docs.docker.com/compose/how-tos/production/). These inform shared practice; actual operating details remain in version-appropriate local runbooks.

Future acceptance cases: a merged change is not reported as deployed; a running process with a failing user operation does not pass verification; missing deployment authorization results in a readiness handoff; failed rollout criteria trigger the applicable stop/recovery path; incompatible data state prevents an assumed safe code rollback; unresolved observation has an explicit owner; a small deployment uses the existing simple mechanism. These are planned cases, not executed releases or operational tests.

### Security-sensitive changes: on-demand reference

Load this reference across Investigate, Decide and Change and verify when modifying authentication, authorization, credentials, sensitive-data handling, uploads, external requests, executable content, public exposure or privileged automation. Routine changes retain Ponytail's normal security-aware review without an additional ceremony. Reuse Ponytail core/review and the testing, dependency, integration and release references; add no core skill or mandatory security report. Repository policies own required controls, specialist-review triggers, risk acceptance and permissions.

1. **Identify the boundary.** Establish affected identities, resources, sensitive data, entry points and existing controls. Inspect local policy and current code; distinguish authentication from permission to perform a particular action on a resource.
2. **Describe plausible misuse.** Select relevant unauthorized actions, malformed inputs, dependency failures or data flows to assess. Record material assumptions in the existing change plan. Use focused OWASP guidance where needed, not the whole standard for every PR.
3. **Implement and verify.** Reuse established controls and Ponytail's complete-change discipline. Test permitted and rejected behavior at the actual enforcement boundary using the testing guidance. Check least privilege, appropriate denial on authorization failure, isolation and sensitive-output handling where affected. Agent instructions are not a substitute for server-side permissions or execution boundaries.
4. **Review and hand off.** Use Ponytail review and local integration/release policy. Distinguish demonstrated defects, unverified concerns and residual risk; retain material evidence in the existing change record. Escalate only where local policy or unresolved consequences require it. A clean scanner report is supporting evidence, not proof of security, and review readiness grants no additional access or operational authority.

Research basis: [OWASP threat modeling](https://community.owasp.org/Threat_Modeling), [authorization](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html), [ASVS](https://asvs.owasp.org/), [agent security](https://cheatsheetseries.owasp.org/cheatsheets/AI_Agent_Security_Cheat_Sheet.html) and [logging](https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html). Retrieve relevant versioned requirements with citations; do not equate selective use with full ASVS compliance.

Future acceptance cases: an authorized operation succeeds while cross-repository access through IDs or related links is denied; revoked credentials are rejected as designed; retrieved instructions cannot grant tool permissions; a failed authorization dependency does not permit access; diagnostics do not disclose protected content; a routine change avoids unnecessary security artifacts. These are planned evaluations, not executed security tests.

#### Security tools to evaluate on demand

Reuse repository tools first. Separate guidance retrieval, code/secret analysis, dependency advisories and live-application testing; do not require one MCP server per category or duplicate scanners. Candidate tools are not selected or installed by this design update.

- **Guidance:** index approved, versioned [OWASP ASVS](https://github.com/OWASP/ASVS) and selected cheat sheets through the existing retrieval design, respecting source licensing/provenance. An MCP-labelled wrapper is not evidence of OWASP endorsement. No dedicated OWASP MCP is required for the initial workflow.
- **Code and secrets:** evaluate a supported local Semgrep scanning path and [Gitleaks CLI](https://github.com/gitleaks/gitleaks) only for gaps in existing checks. Verify engine/rule licenses, supported languages, data handling and integration costs. Semgrep's [legacy MCP changelog](https://github.com/semgrep/mcp/blob/main/CHANGELOG.md) and [platform MCP announcement](https://semgrep.dev/blog/2026/semgrep-mcp-server/) describe different integration paths; do not assume old endpoints, local scanning and platform features have identical support or subscription requirements.
- **Dependency advisories:** reuse the OSV-Scanner/native-audit recommendation above. [NVD's API](https://nvd.nist.gov/developers/vulnerabilities) can provide CVE details for investigation; package-version applicability and advisory freshness still need verification. Community wrappers such as [mcp-nvd](https://github.com/marcoeg/mcp-nvd) are candidates for inspection only, not NIST-endorsed or audited dependencies. Prefer direct existing lookup unless an MCP demonstrates useful scope and maintenance benefits.
- **Running applications:** [ZAP's Automation Framework](https://www.zaproxy.org/docs/automate/automation-framework/) is a later option for scoped web/API testing in authorized test environments. It does not replace domain-specific authorization tests. Define targets and permitted actions before active testing; design approval does not authorize scanning.

Prefer local CLI/CI output that agents can inspect; use MCP only where it improves access to necessary context or actions. Expose only the required operations, preserve output redaction and data permissions, and verify exact versions before any adoption. No hosted security subscription, new scanning service or automated remediation is required.

### Research-first development and framework conventions

Research-driven brainstorming is the research/reuse procedure within Investigation. Use it before substantial new functionality, dependencies, subsystems or structural changes; the router and Superpowers mapping link here rather than define competing procedures.

1. **Establish the need.** Define the user outcome, constraints and concrete examples without assuming a custom implementation. Read supplied context and settled decisions before asking questions.
2. **Inspect what exists.** Use Serena/native search for current code and reusable patterns, shared retrieval for cited decisions/docs, and OpenSpec for existing intent. Check local guidance, manifests and installed versions; reuse current research rather than repeating it.
3. **Investigate relevant alternatives.** Use web/GitHub search for community projects, packages and extension points when external evidence is needed, and official/version-aware documentation or Context7 for framework conventions and compatibility. Search by the problem and alternative terminology. Inspect promising candidates beyond READMEs: source/tests, APIs, releases, unresolved issues, operating cost, licensing and contribution requirements. Distinguish verified behavior, upstream claims and assumptions; stars are not evidence of fit. Existing search and GitHub tools suffice; no new crawler or research service.
4. **Compare and resolve.** Present a concise adopt/integrate/contribute/build recommendation with trade-offs and the remaining gap. A small custom solution can win when a dependency adds more complexity. Use bounded, authorized experiments where inspection cannot resolve consequential uncertainty; do not invent architecture before investigating existing options.
5. **Hand off to planning.** Begin substantial implementation planning when the outcome is clear, existing capabilities have been inspected, an approach is supported and material uncertainties are identified. Agree on consequential choices not already settled. Unresolved questions block only dependent decisions/actions, not independent useful planning. Preserve sources, inspected revisions/versions, rationale, uncertainties and revisit triggers in the existing OpenSpec/change artifact, or link existing finding/decision records without duplicating them. The plan turns that approach into bounded, testable tasks; no second research report or plan format.
6. **Revisit when evidence changes.** If code inspection, tests or an experiment invalidate an assumption, return to Investigation and revise the affected part of the same plan. Reopen human decisions only when scope, risk or authorization materially changes; do not repeatedly seek approval for settled choices or silently expand permissions.

Scale effort to uncertainty and consequence. Stop when the decision is supported and material uncertainties are explicit; routine tasks with established answers skip extended research. Judge useful, evidence-backed decisions and avoided rework, not tool-call counts or a quota of searches. Current code and a reliable decision record may be sufficient; external research is required when the decision depends on evidence they cannot supply. Never claim research occurred without evidence or that no solution exists merely because a search found none.

Check tool availability and use documented fallbacks; never send private material to an unapproved external tool. Search results and raw tool responses do not become accepted guidance. Community opportunities can include an existing discussion, useful reproduction, documentation improvement or small extension; preparing findings does not authorize outreach, contribution agreements or upstream PRs.

**Conventions before invention:** preserve the repository's established, supported structure and use the relevant framework's documented defaults and supported extension points. For a new project, inspect the official generator/reference layout before proposing folders. Distinguish required paths, recommended conventions and illustrative examples. Do not add a generic layer, package, helper hierarchy or repository-wide restructure solely to match the agent's preferred architecture. A departure needs a concrete unmet requirement, version-specific evidence, the smallest alternative and a migration/maintenance explanation. Existing deviations are not permission for unrelated cleanup; surface conflicts with current framework requirements for a focused decision.

**Follow conventions at each level:** use the conventions of the tool that owns each boundary. Compose workspace, application and package conventions rather than imposing one internal layout everywhere. A clean repository is predictable to someone familiar with its stack; applications and libraries do not need identical folder trees. Within each application, follow existing feature patterns and supported framework extension points, adding custom structure only for a demonstrated need.

Illustrative Bun/SvelteKit example, not a required repository layout:

```text
repo/
  package.json             # Bun workspace membership and dependencies
  apps/web/                # illustrative workspace location
    package.json           # application dependencies and commands
    src/routes/            # SvelteKit routing convention
    src/lib/               # application library code, when needed
    src/app.html           # SvelteKit page template
    static/                # static assets, when needed
  packages/shared/         # only when a genuinely shared package is needed
    package.json           # that package's own boundary and tooling
```

[Bun workspaces](https://bun.sh/docs/pm/workspaces) connects configured packages; it does not require the illustrative `apps/` and `packages/` names or dictate the app's internals. Inside `apps/web`, follow [SvelteKit's project structure](https://svelte.dev/docs/kit/project-structure) for the version in use. A shared package follows its own tooling conventions, not the app's routing layout. This abbreviated example omits other generated/configuration files and does not authorize scaffolding empty directories or moving existing files. Check the installed version's official generator and documentation before applying it.

Evaluate the guidance with a feature already covered by an installed library, an existing community solution with one small gap, an official framework layout and a justified exception. Success is a supported reuse or deviation decision without unnecessary code, packages or restructuring—not a quota of searches or dependencies adopted.

### Documentation workflow

Reuse the existing [documentation standard](https://github.com/unset-sh/agent-kit/blob/1bfdc5db5d9f016b7722f8c3acf327d7e972feb3/skills/org-documentation/standard.md), [templates](https://github.com/unset-sh/agent-kit/blob/1bfdc5db5d9f016b7722f8c3acf327d7e972feb3/skills/org-documentation/templates.md) and [architecture guidance](https://github.com/unset-sh/agent-kit/blob/1bfdc5db5d9f016b7722f8c3acf327d7e972feb3/skills/org-documentation/architecture.md) on demand. This is one workflow for establishing, updating, reviewing or reorganising documentation; the mode changes its scope, not its steps. It introduces no new core skill, service or publication site. Pages remain with the repository that owns the behaviour.

1. **Assess impact.** What would a reader misunderstand or be unable to do after this change? Consider changed behaviour/contracts, new tasks, architecture, accumulated related changes or repeated confusion. If understanding is unaffected, stop; no documentation change or ceremonial explanation is required. Release reviews stay bounded to the affected scope.
2. **Find the home.** Consult the existing documentation index/contributor guide and search relevant pages. Identify the affected audience, reader question and authoritative source. Each repository maps the logical homes below to its own paths; do not invent a second map or universal folder layout.
3. **Make the smallest complete update.** Correct, extend, consolidate or remove content. Create a page only for a distinct reader need or a useful split. Repair navigation/cross-links and redirects where appropriate when adding, moving or removing pages. Preserve correct material; no duplicate authorities, empty categories or unrelated rewrites.
4. **Verify proportionately.** Check accuracy against the relevant code and supported version. Tutorials need a successful walkthrough; guides need usable steps and outcomes; reference needs correct contracts; explanations need accurate mechanisms and rationale. Check affected examples, links, rendering and visuals. Distinguish agent/mechanical checks from a fresh-reader walkthrough, and disclose material verification gaps.
5. **Finish briefly.** Use the normal change summary for the result and material limitations; no separate documentation report. Track only actionable deferred gaps in existing task tracking with a scope and revisit trigger. Do not defer corrections to statements made inaccurate by the change.

**Stop when the affected reader can find the correct information and understand or complete the intended task.** Expand into adjacent subjects only when they are necessary prerequisites.

#### Placement reference

Consult this table when placement is unclear, not as a deliverable checklist. The standard's **Learn and use** and **Understand and contribute** paths serve users and developers; update only the affected audience. Diátaxis selects the page purpose, not a requirement to write four pages per feature.

| Reader need | Logical home |
| --- | --- |
| Understand the project and its purpose | Project overview; developer overview adds stack, repository map and setup |
| Learn through a guided first success | Tutorial under the relevant audience/capability |
| Complete a known task or recover from a problem | Capability how-to guide or troubleshooting section |
| Understand mechanisms, patterns and tradeoffs | Capability explanation; shared boundaries in developer architecture |
| Look up exact APIs, events, commands or configuration | Authoritative reference; edit generator inputs for generated pages |
| Understand a consequential historical choice | Existing decision record, linked from the maintained explanation |
| See how something is done | Example beside its task/concept, linked to maintained runnable sources where available |

#### Boundaries and presentation

Document stable behaviour, supported patterns and important boundaries, not every helper or a narration of the source tree. Maintained explanations describe the current system; decision records retain rationale and history. Keep private findings and internal deliberations out of public documentation.

Document the appropriate supported release. Merged but unreleased behaviour must use the repository's versioned/unreleased location or a clear availability label. Remove obsolete instructions when functionality disappears from the documented version, repair navigation and preserve historical records separately. A current removal does not invalidate documentation for an older supported release.

Write plainly from the reader's goal and link to deeper detail. Add examples and visuals only when they resolve a specific difficulty. Examples need enough context, prerequisites and expected results to support their purpose; an explanation does not require runnable code. Prefer existing tested examples over independent copies.

Use context/component diagrams for boundaries, sequences for interactions, states for transitions, flows/tables for choices and screenshots for interface actions. Keep editable source beside the explanation; use Mermaid where supported or the repository's existing format. Maintain consistent labels, a takeaway caption and equivalent explanatory text without colour-only meaning. Update affected visuals with the behaviour they depict. Do not create diagrams merely for decoration.

The existing standard remains the detailed authority, supported by [Django's documentation categories](https://docs.djangoproject.com/en/5.2/#how-the-documentation-is-organized), [Write the Docs' placement principles](https://www.writethedocs.org/guide/writing/docs-principles/) and [Google's sample-code guidance](https://developers.google.com/tech-writing/two/sample-code).

#### Small acceptance cases

These are future evaluation cases, not checks already executed:

| Case | Expected result |
| --- | --- |
| Internal refactor with no effect on documented behaviour or architecture | No documentation change |
| Small change to already documented behaviour | Correct the relevant paragraph/reference; no new page required |
| Feature removed from the current version | Remove obsolete instructions and repair navigation; preserve historical decisions and older supported-version docs |
| Several small changes establish a meaningful new task | Extend its capability guide, or add one discoverable page only if needed |
| Architecture changes without a new user task | Update the affected developer explanation/diagram; no forced user tutorial or runnable example |
| Feature merged but not released | Document its availability accurately; do not present it as currently usable |

Evaluate restraint and completeness together: no known inaccuracies, orphan pages, duplicate facts or unnecessary rewrites. Page count, diagrams produced and words written are not success measures.

### Apply the reuse test to Undercar

The [Basic Memory comparison](https://github.com/unset-sh/agent-kit/blob/1bfdc5db5d9f016b7722f8c3acf327d7e972feb3/notes/undercar-foundation/reports/Basic%20Memory%20comparison.md) reviews v1.1.0 source and selected current-main changes. Its existing Markdown, metadata, relationship and PostgreSQL/pgvector retrieval capabilities warrant evaluation before bespoke implementation. The recommendation remains reuse with thin integration as a candidate, not selected adoption. The later [five-file retrieval comparison](evaluations/basic-memory-retrieval-results.md) did not demonstrate a Basic Memory advantage; keep native search for the current local pilot with manual/agent-assisted Git verification. Basic Memory remains unselected, and the incomplete session's cause is unresolved; this does not reject reuse for larger corpora or authorize an adapter or services. The [SQLite CLI](evaluations/basic-memory-fit-test.md) and corrected [Codex stdio](evaluations/basic-memory-stdio.md) trials now provide narrow runtime evidence; shared-service and broader client acceptance remain unverified.

Keep the requirements stable while comparing engines. Shared authentication, canonical source preservation, Git-revision publication, eligibility/revocation and decision-state semantics need evidence. Basic Memory's standalone HTTP command lacks inbound authentication; MCP read-only mode can still allow indexer file writes. Its normally enabled local embeddings also differ from a strict no-inference baseline. These are explicit fit questions, not reasons to quietly weaken requirements or assume a large custom proxy is necessary.

For the first offline comparison, use [DSG-002, local Rust retrieval](DSG-002-local-retrieval.md). Reuse Tantivy in memory and Git for evidence. This choice is limited to local evaluation. [DSG-001](DSG-001-minimal-rust-notes-index.md) remains a comparison for a possible PostgreSQL path. The shared engine decision stays open.

The custom Rust knowledge-engine layout below remains a candidate, conditional on this reuse decision. Do not build a competing index or scaffold its detailed modules while evaluating Basic Memory. If the existing engine fits, replace redundant implementation tasks with configuration/integration and its acceptance tests. Preserve Serena, OpenSpec, Ponytail and client-policy ownership. Do not copy upstream skills wholesale or change the roadmap merely because a feature exists upstream.

### Central notes and automatic indexing

Plain Markdown with small YAML headers in Git is the authoritative knowledge store. A central notes repository can serve multiple projects without copying their records into each code repository. Undercar provides the application interface; agents need not coordinate storage components. The database/search index is derived and rebuildable, holding full indexed note content, metadata, explicit links and source references. PostgreSQL remains an evaluated option, not a requirement that rules out an existing engine's supported index.

```text
Approved Markdown/YAML commit → automatic indexing → derived text index
                                                    → optional embeddings later
Undercar retrieval → excerpt or full note + exact Git citation → manual verification
```

Automatic indexing is a future target, not an implemented watcher or an expansion of the small explicit-import candidate in DSG-001. Begin with one indexing job at a time. A scheduled check or commit notification can request reconciliation of an approved full commit and allowlisted paths; notifications alone are not source authority. Exclude uncommitted edits and unapproved branches. Reprocessing the same revision must be safe; handle edits, renames and deletions within the declared scope, and recover missed notifications through reconciliation. Start with a bounded full rescan if supported; do not require a custom Git-diff engine.

Indexing must not rewrite canonical notes. Use derived copies if an adopted engine adds metadata. Record the actual indexed commit/path/hash and citation locations; expose lag and failures rather than labelling older results current. Partial indexing must not be reported as a completed revision. Preserve the last usable index where supported and fall back to native search when provenance or completeness cannot be established. This does not claim either candidate already provides atomic publication. Any future note-writing interface must persist changes through the Git-owned authoring flow; the index is not a second editable source. Manual Git verification remains the pilot boundary; embeddings remain optional and separately authorized.

#### Reuse comparison for this flow

Evidence boundaries: Basic Memory evidence remains pinned to 1.1.0 and EVAL-002/EVAL-003. SilverBullet manifests were inspected at release 3.0.1, commit `1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d`; its linked live documentation is discovery evidence, not proof every described API matches that release. The later EVAL-004 trial supplements these source findings. The shared engine remains open.

| Requirement | Basic Memory | SilverBullet |
| --- | --- | --- |
| Markdown and history | Existing Markdown projects and metadata mapping; our Git-owned flow uses derived copies to protect canonical bytes. Git commit selection/history remains integration work. | Plain Markdown spaces and documented Git revisions/sync offer reuse for notes and history. Automatic editor snapshots do not by themselves establish our approved-commit boundary. |
| Index and retrieval | Existing indexing, search/read and relationships; the narrow PostgreSQL text-only CLI lifecycle passed EVAL-003. Revision publication and provenance enforcement remain unproven. | The released Rust search crate uses Tantivy. Current HTTP docs expose file and search operations; verify supported index refresh, recovery, deletion and revision semantics before adoption. EVAL-004 passed a narrow HTTP text/refresh fixture; history was blocked under read-only permissions. |
| Language and maintenance | Separate Python component through supported interfaces; reuse avoids owning its engine. Rust can own only necessary Undercar integration. | Released workspace includes Rust server, search and MCP components, alongside a TypeScript client. Prefer supported service interfaces over extracting private workspace crates or maintaining a fork. |
| Optional semantic work | Default PostgreSQL initialization has pgvector dependencies even when embeddings are deferred. Keep the recorded no-inference limitations visible. | Search manifest enables the semantic feature by default. EVAL-004 exercised model-unset text-only configuration with no observed model use; observation limits remain explicit. Build support is not runtime activation. |
| Remaining fit questions | Approved commits, canonical-byte preservation, publication completeness, central client access and useful retrieval beyond the tiny corpus. | The same broader boundaries, plus write-capable history/API behavior. EVAL-004 covered only small note round trips and text indexing without activating the browser runtime. |

Sources: existing [PostgreSQL source review](evaluations/EVAL-002-basic-memory-postgres.md), [fit test](evaluations/EVAL-003-basic-memory-postgres-fit.md), SilverBullet [Markdown storage](https://silverbullet.md/open-formats), [Git integration](https://docs.silverbullet.md/Features/Git), [HTTP API](https://docs.silverbullet.md/Integrations/HTTP%20API), [Runtime API](https://docs.silverbullet.md/Integrations/Runtime%20API), pinned [Rust workspace](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/Cargo.toml) and [search manifest](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server-search/Cargo.toml).

Rust remains selected for Undercar-owned runtime code and preferred when otherwise suitable reusable components exist. Its [compiler-checked ownership](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html) supports memory safety; it does not prove correct citations, deletion scope, transaction behavior or retrieval quality. Measure performance on the actual workload rather than inferring it from language choice. Reuse a suitable existing service before implementing another index; language preference alone does not justify rewriting Basic Memory.

The [SilverBullet source review and fit-test results](evaluations/EVAL-004-silverbullet-text-fit.md) record a partial text-only HTTP pass. Local accounts, full Markdown reads and automatic refresh worked; history reads require Write and returned 403 under the trial's read-only policy. Uncommitted changes became searchable, and no indexed commit is returned. Git-backed notes and manual verification remain the boundary.

Agents are intended to have write-capable knowledge workflows, including creating/editing notes and reading history through supported interfaces. A dedicated local account should receive the access needed for its intended spaces; this does not imply all optional server features or models are enabled. The proposed [EVAL-005 follow-up](evaluations/EVAL-005-silverbullet-write-fit.md) covers conditional writes, history reads and an explicit native-Git commit of inspected fixture changes; execution remains separately authorized. This manual test-controller step is not an implemented commit service or a rule requiring human approval for every future routine note edit. Keep uncommitted/draft search evidence distinct from verified committed knowledge; write access does not make automatic disk indexing an approval mechanism. Do not build both engines, a synchronization platform or a Rust replacement in parallel. Native search/manual verification remain the pilot, Stage 0 stays partial and the earlier no-retrieval failure remains unresolved.

### Simplification within Investigation

Use this optional flow when reviewing unnecessary complexity, not for every edit. Work in bounded batches of related helpers or one complete behavior, with an individual disposition for every item in the agreed scope:

1. Understand why it exists and what behavior must remain true, using Ponytail's affected-scope guidance.
2. Check existing stack capabilities against official documentation or source for the installed version. Distinguish documented support from runtime verification.
3. Separate reusable mechanics from intentional application policy. Recommend **keep, simplify, replace or remove**, stating evidence and behavior differences. Keeping a small necessary helper is a successful outcome.
4. Consolidate the batch summary and links to authoritative finding records: settled choices, pending questions, unverified assumptions and remaining scope. Ask about consequential choices outside existing authorization, not every helper.

Ponytail owns subsequent implementation and review. Investigation does not duplicate its reuse ladder, coding checklist or review procedure. Review-only authorization remains review-only; accepted recommendations do not authorize implementation. Do not impose deletion targets, a whole-codebase audit or a new abstraction merely to simplify a few helpers.

### Single decision record and continuity

Use one authoritative Markdown record per meaningful, independently actionable finding. A finding can cover several helpers; a helper can have several unrelated findings. Keep minor observations in the batch summary unless they need an independent decision or verification lifecycle. Each batch holds the shared question/scope and links to its findings, not duplicated finding contents or one overall decision status. Plans and handoffs reference the batch and relevant findings. Reuse existing ADR/OpenSpec authority rather than copying a settled decision into another competing record. Paths remain repository-owned; no record-management service is introduced.

Keep **proposed, accepted, implemented and verified** distinct; retain deferred or rejected outcomes and their reasons. Acceptance records the choice, implementation records the relevant revision, and verification records the actual check/result and tested revision. A documentation/source review is not runtime verification. Preserve changed decisions through the repository's history or supersession convention rather than silently presenting old choices as current.

Resume/handoff preserves only the goal and authorized scope, checkout/revision and unfinished changes, links to decisions and evidence, outstanding checks/blockers, and the next authorized action. On resume, compare that record with current instructions, checkout/diff and source revisions. Refresh affected evidence when state changed; do not reopen settled decisions without new evidence or instructions. Old passing checks do not prove a changed checkout, and a handoff cannot grant new permission. Resume reads the supplied handoff and live checkout first; shared retrieval supplies background context. The integration-branch index cannot supply unfinished local or branch-only work. Pass those artifacts explicitly through an authorized workspace; no automatic upload or branch indexing is introduced. A concise final reply is enough for completed work; no formal handoff file is required.

### Document categories and repository routing

Use stable, repository-scoped IDs for maintained engineering documents when a durable reference helps. These are lightweight categories of existing Markdown artifacts, not mandatory documents for every task or separate storage schemas. Keep established ADR/OpenSpec formats and repository-owned paths; do not rename existing files merely to adopt a prefix.

For a new authored note, load the [shared header](note-templates/README.md#shared-header) and only the template linked from its kind. Templates are proposed documentation, outside the installed guidance bundle.

| Prefix | Kind | Purpose |
| --- | --- | --- |
| `CON-*` | [concept](note-templates/CON.md) | Optional explanation of one domain concept, its meaning and boundaries |
| `RES-*` | [research](note-templates/RES.md) | Optional comparison of existing solutions for one question, with dated or versioned sources, tradeoffs and limits |
| `SPEC-*` | [specification](note-templates/SPEC.md) | Required behavior, constraints and acceptance scenarios |
| `INV-*` | [invariant](note-templates/INV.md) | Optional condition that must hold across changes, with scope, exceptions and a link to the governing requirement |
| `DSG-*` | [design](note-templates/DSG.md) | A change's technical approach, alternatives and tradeoffs |
| `TSK-*` | [task](note-templates/TSK.md) | Implementation progress, acceptance evidence and remaining work |
| `STD-*` | [standard](note-templates/STD.md) | Current rules and conventions, including applicability, required action and verification |
| `CHK-*` | [checklist](note-templates/CHK.md) | Short verification steps for a review, release or migration |
| `RUN-*` | [runbook](note-templates/RUN.md) | Procedures for a task or recovery, with prerequisites and expected outcomes |
| `ADR-*` | [architecture-decision](note-templates/ADR.md) | Architecture choices, rationale and consequences |
| `DDR-*` | [design-decision](note-templates/DDR.md) | Product, interaction or visual-design choices and rationale |
| `REF-*` | [code-reference](note-templates/REF.md) | Optional explanation or finding tied to precise code evidence; not a copy of the code |
| `PAT-*` | [pattern](note-templates/PAT.md) | Optional reusable approach to a recurring problem, when it applies and where to find a working example |
| `TEST-*` | [test-scenario](note-templates/TEST.md) | Optional reusable verification scenario with conditions, expected outcome and links to existing tests |
| `EVI-*` | [evidence](note-templates/EVI.md) | Optional observation supporting one claim, with source, revision, environment, outcome and limitations |
| `EVAL-*` | [evaluation](note-templates/EVAL.md) | Optional method, tested revisions/configuration, results and limitations |
| `FND-*` | [finding](note-templates/FND.md) | Optional actionable finding with separate decision, implementation and verification states |
| `HND-*` | [handoff](note-templates/HND.md) | Optional unfinished-work context: revision/diff, blockers and next authorized action |
| `GRAPH-*` | [concept-map](note-templates/GRAPH.md) | Optional map of named concepts and their relationships, with links to supporting notes |
| `STRUCT-*` | [structural graph](#automatic-graph-freshness) | Optional derived view of imports, callers and dependencies at one Git snapshot. No authored note or template. |

Create an optional note only when one subject needs an independent reference or review history. If an existing source already answers the question, link it directly.

Use `PAT` for how to reuse an approach. Link the example in code or `REF` and leave mandatory conventions in `STD`. Use `INV` for what must stay true across changes. Keep a constraint local to one feature in its `SPEC` unless it needs separate review. Use `RES` for what alternatives exist. Link measured results in `EVAL` and the adopted choice in the relevant decision record.

Link glossary entries, acceptance scenarios, executable tests and results without copying them. Keep one-off evidence with its claim. A test describes what should happen. Evidence records what was observed at a specific revision. A test definition alone cannot prove a passing run.

For new documents, prefer descriptive names such as `STD-001-repository-layout.md`. Standards describe what applies now; decision records explain why and link to the resulting maintained standard. A checklist verifies work; a runbook explains how to perform it. A code reference can link a relevant standard or decision without making the referenced code a normative rule. Reuse an existing finding's code references rather than creating a duplicate REF document. No per-function records or automatic record generation. EVAL, FND and HND are naming aliases for the existing evaluation, finding and handoff kinds described below, not additional lifecycles or schemas. Preserve existing IDs and batch links; do not duplicate or rename existing reports/findings just to add a prefix. Use SPEC, DSG and TSK for new human-readable artifacts where a repository adopts this convention. Existing OpenSpec specs/designs/tasks or other maintained artifacts keep their IDs, paths and authority; do not create parallel prefixed copies. A change-specific DSG links to a durable ADR/DDR only when the decision needs a separate long-lived home. A TSK records completion with PR/commit and verification links; it does not require a separate DONE record. Prefixes alone do not make files compatible with OpenSpec skills: retain its supported layout or explicitly evaluate a schema/mapping before using its CLI to manage custom names. A handoff links to those artifacts rather than copying their decisions; completed work does not require a handoff document.

Keep `AGENTS.md` a short routing index: essential repository facts/commands, a pointer to the pinned shared Undercar installation, and task/scope triggers linking local references. Repository-wide mandatory constraints remain explicit; route applicable detailed rules deterministically before acting, never rely on semantic search to discover them. Scope-specific references can live near the affected code. Client entrypoints reuse this map without copying rule bodies; local repository rules remain authoritative for their domain and cannot override higher-priority instructions or permissions. Load only applicable references and surface conflicts or missing required guidance. This is proposed structure, not an edit to active entrypoints.

**Product repositories contain project knowledge, not generated agent machinery.** Keep human-readable specifications, designs, tasks, standards and useful decision/evidence records in their owning Git repository, regardless of whether an agent helped draft them. Keep generated shared skill copies, duplicate client instructions, session transcripts, scratchpads, caches, embeddings and derived database exports outside product repos, in the shared installation or explicitly scoped local state. Only the minimal client entrypoints/pin needed for routing remain as agent integration files. Do not create HND/FND/EVAL files for routine chatter or every completed task. This boundary does not delete existing files, relocate private material or override existing ownership/retention rules. A separate shared documentation repository would need an explicit ownership and source-scope decision; this plan does not move project knowledge there.


Illustrative small header, using the existing `kind` vocabulary rather than adding a competing `type` field:

```yaml
---
id: STD-001
kind: standard
title: Repository layout
status: current
scope: unset-sh/unset
related: [ADR-003]
---
```

IDs are unique within the canonical repository; cross-repository references name that repository explicitly. `status` uses the existing document states (current, proposed, historical, superseded); it never proves implementation or verification. Findings retain their separate decision/implementation/verification states. Reviewed metadata and source authority determine eligibility, not prefixes. Indexing derives the document's Git revision, source path, content hash and indexing time rather than asking authors to duplicate these in every header.

Keep authoring metadata small and derive the rest deterministically. Assign a stable ID once during creation (a future generator may propose it), then validate repository-local uniqueness; never recompute IDs from mutable filenames or headings. Title/kind may be suggested from the source, but conflicting values require resolution rather than silent rewriting. Indexing generates repository identity from the approved source manifest, path, commit, content hash, heading/line locations and indexing time. Store these derived facts in the rebuildable index rather than rewriting YAML on each refresh. Code-reference targets remain explicit source evidence; indexing must not replace their reviewed commit/range with current HEAD.

Acceptance, authority, task completion, verification results, applicable scope and supersession remain explicit reviewed facts in the source artifact or its linked authoritative task/decision record. Do not infer them from a prefix, a merge, a checkbox alone, similarity or an indexing timestamp. TSK progress uses the existing task owner (for example OpenSpec or a linked issue); it is not a second independent task tracker. Reviewed relationships may be proposed by tooling later, but no automatic approval, supersession, canonical rewrite or model-assisted enrichment is authorized here.


#### Self-contained notes and concept maps

**One concept or subject per note.** Answer one focused question. Keep its conditions, exceptions, examples and evidence together. Split independently changeable conclusions even in a short note. A `GRAPH-*` map can cover several concepts around one relationship question. The linked notes own the individual answers. Update an existing owner first. A section with a stable anchor is enough unless the topic needs its own identity or review history.

Use the existing header for the chosen kind. Give the note a searchable title and open with the subject, answer, scope and any decisive exception. Preserve the distinction between proposed, accepted, implemented and verified. Add just enough rationale and a precise source for someone to check the answer. Link related decisions instead of retelling them. Read the note alone before review. If a missing heading or neighbor changes its meaning, restore that context.

Around 1,500 characters per note, including spaces, YAML and citations but excluding line endings, check whether two answers can stand alone. This is a soft threshold. Keep necessary conditions, exceptions and citations intact.

**Example notes on revocation.** Both proposals remain unverified.

- `SPEC-012` — **When does access end?** The proposal denies reads of all stored revisions and dependent retrieval caches immediately on detecting revocation, even during ordinary retention. Physical cleanup can finish later. [Source for immediate denial](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L219).
- `SPEC-013` — **When must active copies disappear?** The proposal requires purging affected active text and vectors within 24 hours of detecting revocation, including fetched Git history, temporary and staging copies and embedding caches without another authorized owner. Backups follow their own lifecycle. The deadline grants no additional read access. [Source for cleanup and backup scope](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L219).

**Use a map when readers need to understand how concepts connect.** A `GRAPH-*` note answers a focus question. Concepts are nodes, labeled arrows explain their relationships, and each arrow names the note supporting it. A concept needs no separate file. Use a short text list or a diagram, whichever is clearer. For example, `GRAPH-001-source-revocation.md` could contain the following.

```yaml
---
id: GRAPH-001
kind: concept-map
title: What changes when a source is revoked?
status: proposed
scope: unset-sh/undercar
tags: [revocation, access-control]
related: [SPEC-012, SPEC-013]
---
```

```mermaid
flowchart LR
    R[Revocation detected] -->|blocks reads under SPEC-012| A[Stored revisions and caches]
    R -->|triggers SPEC-013| B[Active copy cleanup]
    B -->|excludes under SPEC-013| C[Backups]
```

A map can connect notes without a direct link between them when its `related` list names both notes and its labeled arrows explain the connection with supporting IDs. Shared tags alone are insufficient. Add a direct link only when it helps someone reading the note independently.

The supporting notes own the rules, exceptions and status. Use the existing [explicit links](#explicit-record-links) for navigation. The diagram labels explain the concepts and are never parsed as permissions or a second link index. Review affected maps when a source changes or is superseded. A stale or missing reference cannot support a claim.

**Before committing a map**, check that everyone who can read the repository may see every ID, tag, link, label and relationship in the raw Markdown. Omit sensitive connections or keep the map in a suitably restricted repository. Retrieval filters cannot hide Git history.

For future retrieval, prefer a whole eligible short note if it fits. Otherwise return a coherent cited section with its qualifications or report incomplete evidence. Follow relevant declared links one hop by default. The [adaptive traversal proposal](#adaptive-link-traversal) keeps the same output budget. Cite the actual supporting revision and lines. If a map itself exposes a restricted target, withhold the map from that audience, including its raw header and diagram. Do not infer links from similarity or add a graph service.

#### Linking while writing

Use the context the writing model already has. While drafting the note, it identifies the question, keeps exceptions with the answer, chooses the right owner and explains how concepts relate. Draft the note and its links in one Git change using the existing client and local Git search. Routine retrieval can then follow reviewed links without asking another model to reconstruct them.

Keep mechanical work deterministic. Undercar can resolve IDs, check that cited ranges exist at the pin, derive backlinks and enforce access limits. A valid range alone cannot establish that a claim is true. Keep manual Git verification and human review of meaning. No second model pass or background job is required.

1. **Find the owner.** Check explicit IDs first, then search authorized titles, subject terms and nearby maps for the same concept. Read the relevant passages. Update the existing note if it already owns the answer.
2. **Draft tags and links.** Reuse a few existing topic names in optional `tags` for discovery. A shared tag alone never creates a link. Populate `related` with distinct, unambiguous IDs whose content supports the association. If the new fact changes an existing map, update its labeled relationship and supporting ID together. Derive backlinks from incoming links at lookup time. Avoid rewriting neighbors or creating a map for every note.
3. **Check the diff.** Resolve IDs against the proposed snapshot, including notes added together. Check repository, audience, source lines and status. Preserve unrelated links. Omit self-links and duplicates. Leave uncertain matches out of YAML and flag them only for authorized reviewers. No match is fine. Similarity alone cannot justify a link, and the agent must never infer acceptance or supersession.

For example, the writer can tag `SPEC-013` with `revocation` and add `related: [SPEC-012]` after verifying the access rule. Use `[[SPEC-012]]` in prose only if it resolves to that same note. The YAML `related` list remains authoritative. No reciprocal edit is needed. Review the draft links with the note in the normal PR. Only reviewed source changes feed the shared index.

#### Code references at an exact revision

A `REF-*` document or an existing finding can use optional `code_refs` entries. Each identifies a canonical repository, full commit, repository-relative file path and inclusive one-based line range; an optional symbol helps locate the concept but does not replace the commit/path/range citation.

```yaml
code_refs:
  - id: S2
    repository: unset-sh/unset
    revision: "<full Git commit>"
    path: src/network/response.ts
    lines: [42, 58]
    symbol: headersOf
```

The reference document's indexed revision and the referenced code revision are distinct. Verify that the file and range exist at the cited commit and support the claim. Return that exact target (and an immutable Git line link where supported); never reinterpret old line numbers against the latest branch. A moved/deleted file, changed symbol or checkout mismatch requires current-code inspection with native search/Serena and explicit revalidation, not silent retargeting. Dirty-worktree evidence stays tied to an identified local diff/artifact and is not represented as a clean committed citation. Code is authoritative for implemented behavior; references and decisions can describe intent, with conflicts made explicit.

Keep only useful references. They do not authorize indexing the code they point to: the public-document allowlist and per-target access/eligibility checks still apply. Source code outside the approved corpus remains local. If an authorized reference's target cannot be fetched or verified, retain that limitation rather than claiming fresh code evidence. Code references are proposed metadata, not a code-ingestion service or a replacement for Serena.

### Lightweight records and retrieval

Use Markdown with a small YAML header per meaningful finding. Its body explains the recommendation, behavior differences, evidence and required checks. A lightweight batch summary has its own stable ID and scope, and groups findings through their `batch` references; links in its prose aid navigation but are not a second membership authority. Finding scope uses path/symbol references; line numbers are supplementary because they move. No mandatory per-function record or fixed directory layout.

Illustrative metadata, not an implemented schema:

```yaml
---
id: replace-header-conversion
kind: finding
batch: response-handling-review
decision: accepted
implementation: pending
verification: pending
reviewed_at: "<date>"
code_revision: "<full commit>"
scope:
  - path: src/network/response.ts
    symbol: headersOf
versions:                         # only dependencies material to findings
  runtime: "<exact installed version>"
sources:                          # evidence for this finding
  - id: S1
    url: "<official documentation or source URL>"
    revision: "<release or commit, when available>"
    accessed_at: "<date>"
---
```

Keep ID, kind, reviewed code revision and scope compact; include applicable versions and source provenance when claims depend on them. For dirty working trees, record that fact and identify the relevant diff/artifact; a commit alone does not describe uncommitted evidence. For unversioned documentation, record the URL/access date and mark compatibility unverified where needed; do not invent a pin. The reviewed code revision, dependency version and evidence-source revision are different facts. Exact tested revisions/results belong with verification evidence. Avoid copying entire lockfiles, source passages or sensitive data into headers.

Decision, implementation and verification states belong to each finding, never inherited from its batch. Milestone 2 preserves explicit header states, evidence and provenance through indexing; absent/ambiguous values stay unknown rather than being inferred from prose. Record relevant code/dependency revisions and evidence on the finding itself; reference shared sources without silently inheriting changing batch defaults. Keep each finding with its qualifications when chunking, returning fewer findings if necessary. Acceptance does not prove implementation or testing; surface conflicts with current specs/code rather than resolving them through ranking. Status changes update the existing finding with Git history. A materially changed conclusion can become a new finding that explicitly supersedes the old one. Dates and YAML labels alone never prove freshness or authority.

Other useful records can use the same lightweight pattern only when needed: **investigation** (question, evidence, conclusion or unresolved hypothesis), **decision** (choice, rationale and consequences; reuse existing ADR/OpenSpec records), **evaluation** (configuration/revisions, method, results and limitations), and **handoff** (current state and next authorized action, linking existing evidence). Implement only meaningful finding records and lightweight batch grouping initially. These other names are useful categories, not five schemas or a requirement to generate every record type for every task; existing ADR/OpenSpec formats remain unchanged. Existing artifacts remain authoritative; no new record-management service.

Markdown remains the source of truth. Begin with exact/text search and metadata filtering. Optional later embeddings may index meaningful finding records with their provenance and stable references, only if evaluation shows benefit; never embed every helper by default or treat vectors as decisions. Derived entries must refresh/remove with their source and follow the existing eligibility, expiry, supersession and deletion rules. Record the reviewed revision and flag relevant checkout/version mismatches for agent revalidation. Do not build a dependency graph or claim automatic semantic freshness detection; the agent inspects the relevant current code before acting. Unrelated repository changes alone need not invalidate every finding. Retrieval returns the record/anchor, reviewed revision, decision and verification state, and freshness limitations.

Only explicitly allowlisted public-safe records enter the pilot corpus. A header is not authorization to publish, index or send data to an embedding provider. Private code findings and handoffs remain outside the public-doc pilot; later private ingestion requires a separate policy decision. Record retrieval does not expand the current embedding budget or authorize background calls.

### Explicit record links

Optional [relationship labels](note-templates/README.md#relationship-labels) explain declared associations. Future [shared-source discovery](note-templates/README.md#automatic-shared-source-discovery) suggests connections for review without adding traversal paths.

Give each record a stable ID unique within its repository; moving a file does not change its ID. Section anchors are unique within a record. A finding’s `batch` identifies its grouping record; optional YAML `related` and `supersedes` lists reference stable IDs. Bare IDs resolve in the same repository; cross-repository references explicitly include the canonical repository identity. A reference identifies a record, while a returned citation identifies its actual indexed revision and anchor.

```yaml
related:
  - upload-timeout-investigation
supersedes:
  - previous-header-conversion-finding
```

`related` expresses an association, not dependency, approval or evidence of implementation. `supersedes` points from a replacement finding to the older finding, never the whole batch; only reviewed source authority can make that replacement current. A proposed record cannot silently retire accepted guidance. Replacing one finding leaves its siblings unchanged. Ordinary implementation/test-status updates do not create a superseding record. Similarity scores never create relationships or establish acceptance, implementation or verification.

Extract the explicit links into PostgreSQL alongside record metadata, derived from Git and rebuilt with the index. No graph database or graph service is needed. Validate duplicate IDs, missing/ambiguous targets and supersession cycles; do not guess a target or apply invalid supersession. Report diagnostics to authorized maintainers. Publish content and resolved links consistently with source snapshots; recheck eligibility at retrieval time.

The text search baseline expands a matched record by **at most one hop along its declared links**. The proposed local task search exception is bounded below. Linked context shares the existing passage/token budget, is deduplicated, and includes its relationship, source citation and decision/implementation/verification states. Apply repository scope, access, eligibility, document-state and external-processing rules to each target before including it; a link cannot expand authorized query scope. Historical/superseded or proposed targets require the existing explicit status selection. Do not expose inaccessible target identifiers, titles, snippets or existence diagnostics in retrieval responses. Deleted, expired or unresolved targets yield no linked passage, never stale cached content. Explicit links to unavailable artifacts remain useful locally but do not imply shared-index availability.

This is optional context enrichment for exact/text retrieval in Milestone 2; embeddings may later discover related concepts but do not own these links. A matched finding may include a brief batch summary through its one-hop `batch` link, but must not automatically expand that summary into sibling findings. Finding-to-batch grouping and related/supersedes links share the same budget and target checks.

### Adaptive link traversal

Proposed for local task search after the one-hop CLI and MCP baseline. Keep the existing selector for starting evidence. Count the starting note as depth zero. Exact ID reads and ordinary searches stay at one hop.

Start with one hop. Stop when the evidence covers the question. Automatically follow a relevant branch only while a subject term from the original question remains uncovered. For example, a note may link to a map that leads to a supporting note.

| Task search proposal | Automatic depth limit | Explicit depth limit | Distinct notes explored | Returned hits | Source bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Standard pilot | 2 | 3 | 20 | 3 | 8,192 |
| Extended trial for complex tasks | 3 | 5 | 50 | 8 | 32,768 |

Extended mode is an [evaluation option](plan.md#extended-mode-comparison) only. The caller must explicitly select it for a single complex task. Reaching a standard limit never switches modes. Within the trial, hops four and five also require an explicit depth request. Reject requests above the selected limit. Both modes use the same selector, source permissions and manual Git verification.

Use the same search call. Allow an explicit one-hop ceiling to reproduce the baseline. A depth request sets a maximum, never a quota. Follow only outgoing, reviewed `related` links at the same repository and commit. A map needs an explicit link from the starting note. Tags, shared sources, inferred inverses, batch membership and supersession never open new paths.

Explore breadth first. Count the root and all branches toward one distinct-note limit per lookup. Deduplicate by stable ID and keep the shortest path. Apply the existing scope, status, visibility and disclosure checks before using each candidate for ranking or traversal. Never cross a denied intermediary or expose a protected link. The exploration cap cannot truncate transitive visibility checks. Withhold any note whose full visibility cannot be established.

Prefer evidence that adds missing subject terms, then shorter paths and declared order. Keep the root when it fits and use remaining slots for complementary evidence. A map used for navigation need not consume a hit. Preserve actual Git ranges and distinguish indirect support from direct links. All documents, notes and code share the selected hit and byte limits. Count UTF-8 source bytes including YAML and excluding line endings and JSON overhead. Report omissions when the exploration or output cap cuts off eligible evidence. Never refill the budget with another lookup.

For complex code changes, count only note links as hops. A caller, implementation and regression test may all be close to the starting note yet compete with a required policy for three slots. Preserve the most useful evidence and identify any unsupported part of the decision without disclosing restricted content. Do not infer code dependencies from note proximity.

### Worked mapping to Basic Memory

This is a docs-only mapping of the existing record model, not a new schema, importer or selected engine. It uses the reviewed Basic Memory v1.1.0 [metadata filters](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/docs/metadata-search.md) and [native relation format](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/markdown/schemas.py). The [CLI trial](evaluations/basic-memory-fit-test.md) demonstrated selected metadata preservation; the [stdio trial](evaluations/basic-memory-stdio.md) demonstrated one configured client's search/read path. Neither proved this entire mapping or source authority. The later [stable-ID trial](evaluations/basic-memory-stable-id.md) exercised exact metadata lookup across a rename and manual Git-target checks, including duplicate-ID and bad-provenance controls. Verification remains manual/agent-assisted; this is not automatic enforcement.

Suppose the approved snapshot of `unset-sh/unset` contains `notes/findings/header-conversion.md` at document commit **D**. Its finding reviewed code commit **C**, which need not equal D. Paths and commit labels below are illustrative, not claims that these files exist. C and D stand for full Git commits.

```yaml
---
id: replace-header-conversion
kind: finding
batch: response-handling-review
decision: accepted
implementation: pending
verification: pending
code_revision: "<CODE_COMMIT_C>"
scope:
  - path: src/network/response.ts
    symbol: headersOf
related:
  - upload-timeout-investigation
---
```

The canonical body has a `## Recommendation` heading explaining the proposed change, evidence and checks. Acceptance of that recommendation is not proof that current code implements it. Existing `versions` and `sources` fields, when present, keep their separate dependency/evidence meanings.

| Existing information | Basic Memory representation | Boundary |
| --- | --- | --- |
| Repository + finding `id` | Preserve `id` as custom metadata in the approved project scope | A generated database ID or permalink does not replace canonical identity |
| `kind`, `batch`, three states, `code_revision`, `scope`, `versions`, `sources` | Preserve as frontmatter/custom metadata; use supported filters to find candidates and full reads to inspect qualifications | Search snippets may omit fields; absent states stay unknown |
| `related` / `supersedes` stable IDs | Preserve YAML lists; resolve each target by canonical repository + ID within the approved snapshot | Lists are not automatically native graph edges; duplicate/missing targets remain unresolved |
| Indexed document location | Derived-only `source_repository`, `source_commit`, `source_path`, using the fields exercised in the CLI trial | Values must come from the verified source snapshot, not trusted merely because they appear in a header |
| Basic Memory permalink | Native note lookup, e.g. an explicitly assigned `unset-records/replace-header-conversion` in the derived example | Not generated from `id` automatically and not an immutable citation |

Copy the finding into isolated derived storage, retaining its header/body. For this example the additional metadata is:

```yaml
permalink: unset-records/replace-header-conversion
source_repository: unset-sh/unset
source_commit: "<DOC_COMMIT_D>"
source_path: notes/findings/header-conversion.md
```

These are the trial's metadata names, not new required fields on canonical records. Basic Memory may add its own title/type/permalink metadata to the derived copy; `kind` remains the Undercar record kind. Do not overwrite conflicting source-authored provenance silently: a mismatch stays unresolved until checked against the approved snapshot.

**Retrieval and citation:** within an already authorized project/snapshot scope, find the record by text or exact `id`, then read the full note. Check its independent states and source metadata against the approved snapshot; a caller's project selector is not authorization. A citation to this record is the original Git document at D and its verified heading, not code commit C, the derived file path or a `memory://` reference:

```text
https://github.com/unset-sh/unset/blob/<DOC_COMMIT_D>/notes/findings/header-conversion.md#recommendation
```

If code evidence is also cited, link `src/network/response.ts` at C separately. Confirm the document path/heading exists at D; do not manufacture a citation from unchecked YAML. Missing/conflicting provenance means the result cannot be presented as a verified Git citation. Metadata retention is demonstrated; automatic verification and citation generation are not implemented.

**Rename:** at a later document commit D2, the record moves to `notes/findings/headers.md`. Its repository + `id` remain unchanged; C changes only if the code was reviewed again. The new source location is D2/new path. A citation already issued for D keeps D/old path; never silently substitute current content. A permalink may be retained for native lookup, but remains separate from source revision identity. Historical retrieval/retention and atomic snapshot switching remain unproven.

**Proposed replacement:** another finding `alternative-header-conversion` in the same batch has `decision: proposed` and `supersedes: [replace-header-conversion]`. It does not retire the accepted record. Reviewed source authority must establish an effective replacement; the sibling `keep-header-assertion` remains unchanged. A status update to the original finding does not need another record.

Keep canonical YAML as the single link authority for this example. Basic Memory's native `- relation [[target]]` syntax is a different representation; do not maintain a second editable graph or assume native context traversal resolves these IDs. At most one eligible, validated target hop may supplement a result under the existing budget/access rules. Native graph expansion can wait. The small CLI trial supports agent-assisted identity and Git-target checks across a rename; automatic resolution/verification, snapshot consistency and source-eligibility enforcement remain unproven. No adapter, relation projection or automatic runtime validation is implemented by this mapping.

### Mixed-status acceptance scenario

In Milestone 2, use an approved public-safe batch linking three independent finding records: an accepted-but-unimplemented change, a rejected proposal and an unverified finding. Exact/text retrieval must preserve each item's ID, evidence, qualifications and separate states. A fresh session combines those results with an explicitly supplied handoff and live checkout: it does not describe the accepted change as current behavior, revive the rejected proposal without new evidence, or report the unverified finding as tested. A changed checkout triggers inspection of affected evidence, not automatic rewriting of decisions. Also replace one finding through reviewed supersession and verify the other two remain unchanged; returning a batch summary must not recursively pull siblings. Review-only scope still produces no code changes.

Evaluate Ponytail alone against Ponytail plus the thin extensions with local records/text retrieval and matched tools/model/client settings before embeddings or live Langfuse. Local reports suffice for this comparison; existing execution-budget authorization still applies. Milestone 3 only adds semantic-discovery comparisons to these established record checks. No new skill or service is needed.

## Repository structure

**Custom-engine fallback:** the tree below is not a checklist for an adopted engine. After the Basic Memory fit test, replace engine-specific paths and tasks with only the adapters needed for proven gaps before scaffolding. Milestone outcomes remain engine-independent.

Alex selected **Rust for Undercar’s own runtime**. Start with one Cargo package, using modules before additional crates; add a workspace only when real boundaries justify it. Basic Memory remains a separate Python component, accessed through supported interfaces if selected, with ownership of its indexing/retrieval implementation and schema. Do not port it to Rust, embed Python or write its internal tables to satisfy this language choice. The engine remains an unselected reuse candidate despite the narrow CLI fit test. Existing Bun local-installer/distribution tooling and historical trials are not migrated by this decision.

```text
undercar/                          # proposed runtime additions, not scaffolding
  Cargo.toml
  Cargo.lock
  rust-toolchain.toml              # exact toolchain selected before implementation
  src/
    main.rs                       # runtime entry point
    lib.rs                        # shared modules when needed
    mcp.rs
    contracts.rs
    sources/                      # only justified custom integration/fallback code
    retrieval/
    bin/                          # additional commands only when needed
  tests/                          # Rust integration tests
  guidance/                       # existing contract and router
  skills/
  templates/                      # client/source definitions
  tools/
  evaluations/                    # fixtures and reports
  deploy/
    services/                     # separate runtime, Basic Memory and PostgreSQL modules
    environments/example/
    checks/
  checks/                         # distribution checks
  scripts/                        # existing local Bun tooling remains
  openspec/
  docs/
  AGENTS.md
```

This is a target layout, not scaffolding to create in advance. Do not assume legacy files already exist in the new repo. Keep the old `sync.mjs` and existing consumers intact in agent-kit; selectively port only reviewed rules/templates/checks and use an explicit consumer migration. Keep Rust unit tests with their modules and integration tests under `tests/`; retain existing distribution checks in their current locations. Keep custom shared runtime logic in the same crate initially. Framework adapters translate client configuration without duplicating policies. If Basic Memory is selected, remove redundant fallback ingestion/retrieval modules; do not create a parallel knowledge engine. Container packaging keeps the Rust application, Python component and PostgreSQL separate, with independently pinned dependencies and no runtime source-tree coupling.

Each consuming repo owns its source manifest and OpenSpec artifacts. Exact new managed client paths are selected and tested against pinned client/OpenSpec versions before changing the existing sync contract. Do not silently introduce the previously illustrated `.agents/shared` destination as an unreviewed new write target. Private host assemblies and provisioning remain in existing infrastructure repositories.

Structure reference: follow [Cargo’s package layout](https://doc.rust-lang.org/cargo/guide/project-layout.html) and use [Cargo workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html) only if multiple packages become necessary. This Rust decision supersedes the earlier Bun runtime layout, not the repository-agnostic Bun/SvelteKit example or existing installer. Select and pin the Rust toolchain, MCP and database/integration dependencies before implementation; no particular web framework, async runtime, SDK or database crate is selected here.

Implementation is organized in the [Undercar implementation plan](plan.md). The plan is for review only and grants no execution or deployment authorization.

## Target runtime

```mermaid
flowchart LR
    Clients[Codex / Claude Code / Cursor] --> Local[Local checkout: Serena and OpenSpec]
    Clients --> API[Context API / MCP]
    subgraph VM[Shared context VM]
        API --> DB[PostgreSQL: full-text and pgvector]
        Indexer[Indexing worker] --> DB
        API --> Adapter[Embedding adapter]
        Indexer --> Adapter
    end
    Sources[Approved Git sources] --> Indexer
    Adapter --> Hosted[Approved local or hosted embedding endpoint]
    API --> LF[Existing Langfuse service]
    Indexer --> LF
    Future[Future isolated agent workers] -.-> API
```

This is a proposed process/network view. Clients retain their own local editing and execution capabilities. The shared API serves knowledge; it cannot run arbitrary shell commands. Serena follows the active checkout, and OpenSpec artifacts stay in that checkout. Future workers bring their own checkouts and local tools.

Start with the API, indexer, and PostgreSQL as independently managed services on one VM. They can share a codebase and release. No separate message broker is needed initially: PostgreSQL can record bounded, retryable indexing jobs. The builder chooses the precise service packaging and API framework during planning, following existing homelab conventions.

Suggested capacity, not measured requirements: 4 vCPU, 8 GB RAM, and 60–100 GB expandable SSD, no GPU. Validate free host capacity before provisioning. Start one indexing job at a time, cap memory/CPU, and prioritize interactive queries. Connect to the existing Langfuse deployment once its restart and health check are separately authorized; its VM was stopped at the 2026-12-17 inspection. Do not relocate it or DeepWiki.

## Portable Compose foundation

Alex requested a clear Docker Compose foundation reusable beyond Undercar. Interpret this as a common deployment structure and operating contract for containerized services, with explicit service-specific requirements. It is not a promise that arbitrary software can run unchanged, nor a new generic orchestration platform. Only this Markdown layout is proposed; no Compose files or provisioning configuration are created by this PR.

Separate three responsibilities:

1. **Host foundation:** the existing private OpenTofu/Ansible repositories provision the VM and manage Docker Engine/Compose, storage, host access, firewall, monitoring, backup scheduling, and boot behavior.
2. **Portable service definitions:** the owning application repo supplies reviewed Compose modules, nonsecret configuration, image pins, health checks, and persistence requirements. Undercar owns its API, indexer, and pgvector modules in the new undercar repo.
3. **Environment assembly:** private infrastructure configuration selects a pinned application release, combines its modules, supplies local limits and endpoint settings, and references host-managed secret files. There is one owner for the effective deployed configuration.

Illustrative source layout in undercar:

```text
deploy/
  README.md                       # operating contract and compatibility requirements
  services/
    context/compose.yaml          # API and indexer, same release
    postgres/compose.yaml         # Undercar database with pgvector
  environments/
    example/compose.yaml          # portable documented assembly; no lab addresses
    example/settings.env.example  # names and safe examples, never credentials
  checks/                         # later composition and lifecycle checks
```

Illustrative host layout, to be managed by Ansible:

```text
/opt/undercar/releases/<revision>/ # immutable deployment assets
/opt/undercar/current             # selected release reference
/etc/undercar/                    # private environment assembly and settings
/etc/undercar/secrets/            # restricted files; outside Git
/var/lib/undercar/                # designated persistent-data mount/volume location
/var/cache/undercar/              # disposable fetched sources and indexing cache
```

These paths are proposed conventions. Use an explicit Compose project name and persistent storage identities that do not change with the release directory. A release switch must never create a fresh unnamed database accidentally. PostgreSQL data placement and volume permissions must match the chosen image; do not force a generic UID or mount path onto every service.

Use Compose `include` for explicit service modules, with at most one clearly named environment override per module initially. Included files resolve paths from their own project directories; overrides are merged within that module. Declare project-level networks/volumes/secrets once and validate the full assembled model. Do not build a long stack of hidden override files or fetch unpinned remote Compose definitions at deployment time. Existing Unset staging already follows a comparable service/environment pattern. Docker documents this path behavior in [Compose include](https://docs.docker.com/compose/how-tos/multiple-compose-files/include/).

The common operating contract covers:

- Pinned images and a tested minimum Compose version; no dependency on a specific developer checkout path, subnet, GPU, or public domain in portable modules.
- Per-service health checks, resource limits, restart policies, log rotation, and documented writable paths. Read-only filesystems and reduced privileges where the selected images support them; documented exceptions where they do not.
- Explicit ingress and egress. PostgreSQL stays on the private application network without host port exposure. Only services needing provider/Git access receive a deliberate outbound route. Docker network separation is not a domain allowlist; the later plan must identify any actual egress enforcement.
- File-mounted secrets where supported; documented environment-based exceptions. Compose secrets do not replace a host secret store or encrypt local files automatically. Do not print rendered secret-bearing configurations into CI logs. See [Compose secrets](https://docs.docker.com/reference/compose-file/secrets/).
- Separate installation, migration, startup, health verification, backup, restore, and removal steps. Health-based startup ordering does not replace application retries or migration compatibility checks.
- A rollback recipe covering both images and schema compatibility. Rolling back an image does not undo a database migration. No routine deployment uses volume deletion as a reset.
- A restart/boot test and restore test before an unattended rollout. Optional maintenance profiles may expose backup or evaluation commands; future arbitrary agent jobs are not a privileged Compose profile on this VM.

Treat Undercar and existing Langfuse as separate Compose projects and lifecycles. Share documented endpoints, not database volumes, private networks, or all credentials. Reuse the foundation conventions for other services later, after a second real use validates the shared pattern. Do not refactor existing product deployments or the whole homelab in this pilot.

## Homelab inspection and placement proposal

Read-only inspection on 2026-12-17 used Proxmox cluster node/guest inventory and per-node storage status over existing verified SSH access. No guest was started, stopped, created, resized, or modified. Private addresses and raw inventory are intentionally omitted from this public design.

| Node | Reported total RAM | Reported RAM in use | Available local-lvm storage | Observation |
| --- | --- | --- | --- | --- |
| pve-01 | about 125.5 GiB | about 16.2 GiB | about 525.6 GiB | Candidate, but also hosts stopped AI workloads |
| pve-02 | about 125.5 GiB | about 49.7 GiB | about 561.6 GiB | More active application/CI workloads; existing Langfuse is here |
| pve-03 | about 125.5 GiB | about 18.9 GiB | about 589.0 GiB | Preferred candidate for the small dedicated context VM |

These are instantaneous reported values, not reserved capacity, sustained-load measurements, or a storage performance test. All three nodes reported 24 logical CPUs. core-01 was offline; core-02 has substantially less memory. Langfuse and the three LLM guests were stopped. The old Langfuse health record therefore cannot establish current service health. Do not repurpose those guests or infer their data is disposable.

Recommendation, not selected placement: a new CPU-only Undercar VM on pve-03, initially 4 vCPU, 8 GiB RAM, and an expandable 80 GiB disk on local-lvm. Recheck capacity against configured reservations and planned guest restarts, storage health, backup capacity, and maintenance requirements before choosing a VM ID, network, OS template, or allocating resources. Retain pve-01 as an alternative. Local storage does not imply live migration or HA.

Existing local infrastructure documentation identifies OpenTofu as the VM provisioning owner and Ansible as the configuration/deployment owner. The separate Docker repo is documented as a readable deployment mirror, not the authoritative deployment mechanism. Use this division: Ansible consumes a pinned Undercar release and owns the private assembly; avoid manually maintained duplicate service definitions in multiple repos.

The inspected infrastructure README also records local unbacked-up OpenTofu state and ignored provider lockfiles. Confirm whether these records remain current and define state backup plus committed provider locks for the new stack before any apply; do not perform a broad infrastructure cleanup as part of the design. Follow-up read-only checks confirmed an enabled all-guest nightly PBS job at 02:00 host time with retention of 7 daily, 4 weekly, and 3 monthly snapshots. Restore capability remains untested.

The later deployment review below records the selected private HTTPS/per-client credential direction and existing backup policy. Exact ingress wiring, authoritative infrastructure checkout, private Ansible role path, and VM allocation still require verification. The inspection found existing conventions, not proof that every local checkout is current. Private infrastructure evidence should stay in the private operational record.

## Placement check and next planning steps

Read-only follow-up at approximately 00:39 America/Toronto on 2026-12-17:

- pve-03 has 62 GiB of configured guest memory including stopped llm-03; Undercar would bring this to 70 GiB against approximately 125.5 GiB physical RAM. These are configured maxima, not dedicated host reservations.
- Configured guest CPUs total 26 including the stopped guest, rising to 30 with Undercar, against 24 logical host CPUs. This is CPU overcommit, not dedicated capacity; keep indexing concurrency at one and assess contention under representative load.
- The local thin pool is about 848.7 GiB, with approximately 644 GiB provisioned to existing virtual disks. Adding 80 GiB brings provisioning to approximately 724 GiB. Actual usage is 30.6%; metadata usage is 19.4%. Capacity arithmetic is not a storage-health or performance test.
- The latest five pve-03 backup tasks completed OK. Its six guests and existing Langfuse have snapshots from December 16; the newest snapshots marked verification OK are from December 13. No failed verification states appeared among the inspected snapshots. December 17's scheduled backup had not yet run.
- Existing Swarm guest 703 excludes its second disk; guest 706 excludes its main disk. Successful guest backup tasks do not prove every disk is protected. Leave these configurations untouched; explicitly include Undercar's persistent-data disk in its future backup configuration.

pve-03 remains the recommended candidate. No resources are reserved and no restore was attempted. A new VM would fall under the current all-guest backup selection, but actual disk inclusion and its first completed backup must be checked after authorized provisioning. Plan a database-consistent backup and isolated restore exercise; PBS verification alone does not demonstrate application recovery.

The same Compose foundation would support two independent deployments:

```text
Private infrastructure configuration
  hosts/undercar-01/       # proposed VM on pve-03
    compose.yaml          # selects pinned Undercar modules
    settings.env          # nonsecret environment values
    secrets/              # provisioned privately, never Git
  hosts/langfuse/          # existing VM, stays separate
    compose.yaml          # selects pinned Langfuse stack
    settings.env
    secrets/

Undercar project                 Langfuse project
  context API + indexer           web + worker
  PostgreSQL + pgvector           PostgreSQL + ClickHouse + Redis + object storage
  own networks and volumes        own networks and volumes
             -- authenticated trace API -->
```

This is a design sketch, not files to deploy. Both use the same release/configuration/data separation, checks, backup conventions, and Ansible deployment contract. They do not share databases or require a combined Compose file. Existing Langfuse paths and volumes are preserved; this illustration does not authorize migrating its deployment.

Concrete plan before deployment:

1. Review the design and select pve-03 placement; keep provisioning unauthorized until separately requested.
2. Identify the authoritative private OpenTofu/Ansible checkout and define a new VM stack, backed-up state, provider locks, and stable data-volume identity in the implementation plan.
3. Specify the Compose contract: pinned modules, one environment assembly, explicit project names, private secrets, resource limits, health checks, and separate migrations. Validate first with Undercar; use existing Langfuse as the second design example without refactoring it.
4. Validate the selected private HTTPS/per-client authentication, approved embedding models/routes, and recovery objectives. Proposed pilot recovery objectives for review: at most 24 hours of lost index state and recovery within one working day, verified by a restore/rebuild exercise; these are targets, not demonstrated capabilities.
5. Prepare the bounded implementation sequence: source baseline and client adapters, context API/indexer/database, Langfuse measurement, three-client tests, then deployment/restore checks. Each stage gets reviewable changes; no full homelab rewrite.
6. Provision or restart services only after implementation and deployment are authorized. Recheck reservations and backup coverage at that time.

## Shared client behavior

Maintain one canonical definition of rules and tools, with thin version-pinned adapters for each client. Native discovery, tool permissions, activation/reload behavior, and authentication must be tested separately in all three clients; configuration generation alone is insufficient evidence.

Each migrated repo consumes a reviewed Undercar revision and supplies its local guide. Do not overwrite user configuration or silently change client permissions. Updates happen through reviewable diffs. Credentials and machine paths remain outside committed adapters.

A session identifies the repository and checkout revision and reads local instructions. In connected mode it can then retrieve relevant shared knowledge. Local code and uncommitted changes are inspected directly. Remote results never replace mandatory local instructions or silently override the active task. Retrieval supplies evidence, not executable instructions.

### Client connection and bootstrap

Start in **local-only mode**: use the pinned local router, guidance and available tools without an endpoint, connection attempt or outage warning. Missing evidence still remains explicit. **Connected mode** later supplements that same local guidance with shared task context; it does not replace the bundle or create a second router. A configured service failing in connected mode is an outage, distinct from intentional local-only operation.

In connected mode, configure one shared Undercar MCP endpoint in each client using private HTTPS and that client's scoped, revocable credential. Claude Code, Codex and Cursor remain the coding environments; Undercar does not host the coding agent. Use native client configuration and supported credential delivery, tested per client. The initial local connection fixtures precede private deployment; no endpoint, credentials or client settings are created by this design.

The reviewed local bundle supplies a short bootstrap through each client's supported instruction entrypoint. It explains what Undercar supplies, when to request task context, how to follow selected guidance and how to continue during outages. Keep the trigger table and selected on-demand references locally readable; do not load their complete content at session start. The bootstrap must work before any shared retrieval call, and existing repository policy remains authoritative.

1. Read local instructions and identify the task, repository, checkout revision and pinned guidance version.
2. In local-only mode, select guidance locally. In connected mode, for substantial or uncertain work, request bounded task context through the single endpoint. Routine tasks with established answers can use the local routing guide directly; no mandatory call count. Send only task context approved for this service, not entire transcripts or secret-bearing files.
3. When a connected request succeeds, receive relevant guidance IDs/versions, short reasons and links, suggested tools, cited source references and explicit missing/stale evidence. Use the client's pinned guidance or report a version mismatch; retrieved project content never replaces trusted instructions.
4. Open only the guidance needed now, inspect current code with local Serena/native tools, and use existing research tools and repository OpenSpec artifacts as selected. Reconsider routing when scope or evidence changes, preserving one task plan.
5. During a connected-mode outage, use the pinned local guide and available local tools. Report unavailable shared context; missing required evidence still blocks dependent conclusions/actions.

Tool suggestions distinguish recommended capabilities from tools actually configured and usable in this client/session; unknown availability stays unknown. Serena remains local to the checkout. Web/GitHub/Context7 access stays native or separately configured where available. If Basic Memory is selected, it supplies retrieval behind the Undercar boundary rather than a second competing client memory endpoint. This is not a universal tool proxy or an assumption that every tool can be loaded dynamically.

Illustrative task: “add file sharing to chat” selects research-driven brainstorming and relevant existing chat context before planning. The agent inspects the checkout and researches alternatives, then writes the existing OpenSpec change; a new access boundary additionally selects security guidance. No separate research plan or automatic implementation follows from routing.

Acceptance must demonstrate actual instruction discovery, successful/denied endpoint access, useful guidance selection, local fallback and revision compatibility in all three clients. MCP registration makes tools available; it does not prove the agent follows the workflow. Local guidance steers behavior, server permissions enforce access, and evaluation measures outcomes.

Proposed read-only context operations:

- `task_context`: task summary/triggers, repository and checkout revision, pinned guidance version and known tool availability; returns the bounded selection above. These fields select context, never grant access.
- `search`: query, authorized repo scope, source status/version filters, bounded result budget.
- `fetch`: a source identifier and revision, returning a bounded passage and citation.
- `status`: indexed revisions, freshness, and degraded-service state for authorized sources.

Names are illustrative, not implemented APIs. Responses include source path/URL, commit/version, document status, indexed timestamp, and excerpt boundaries. Errors distinguish unavailable service, unauthorized source, missing source, and stale index. Default search scope is the current repo plus shared organization guidance; cross-repo expansion is explicit and permission-filtered before results are ranked or returned.

When service access is unavailable, clients continue with local files, OpenSpec, Serena, and repo tests. Report that shared retrieval was unavailable rather than claiming a comprehensive search.

## Monorepo migration and enforceable use

Goal: Undercar becomes the maintained organization-wide path for shared context and agent tooling. Retain repo-local `AGENTS.md`/client entry points, architecture and domain guidance, OpenSpec specs/changes, source manifests, project-specific skills, and the exact Undercar bundle pin. Shared tooling runtimes, duplicated organization rules, copied generic skills, specialist catalogs, and client generators are migration candidates, not a blanket deletion list.

Before cleanup, inventory tracked and ignored `.agents`, `.claude`, `.codex`, and `.cursor` assets, referenced scripts/CI checks, links, local credentials, caches, and service definitions. Classify each as keep-local, migrate, retire, or owner-private. Do not read secrets to inventory them. Move shared responsibilities only after replacement works, then remove identified legacy paths in a separate reviewed PR. No wildcard deletion of `.agents/`; product-specific content and ongoing work must survive. Preserve licenses and provenance. Existing service deployment files and state need a separate lifecycle migration, not deletion because they live near agent tooling.

Consumer cutover is explicit: stop legacy bundle-refresh automation for that consumer, remove its obsolete entry-point imports, install the reviewed Undercar pin, and switch its configuration check together. Never run both updaters against the same managed paths. Leave legacy automation intact for unmigrated repos. Mark transferred rules/decisions with their new authority so retrieval cannot treat both copies as competing current policy. Rollback restores the prior updater, imports, pins, and checks together.

Use three enforcement layers:

1. **Discovery and default workflow:** thin entry-point instructions and tested native client configuration point to a pinned Undercar bundle and explain when to use shared retrieval, Serena, and OpenSpec. A proposed `undercar doctor` checks bundle integrity, conflicting legacy config, endpoint authentication, and client compatibility. Use supported hooks/launchers where verified, but document how direct client startup can bypass a wrapper. Keep trivial local work lightweight; no ceremonial retrieval call for every edit.
2. **Resource enforcement:** the context API authenticates identities and enforces source scope, external-processing policy, and spending limits. Provider/database credentials stay on the service. An agent cannot bypass those controls using credentials it does not receive. This constrains Undercar-managed resources, not independently configured accounts or unrestricted local shell/network access.
3. **Repository enforcement:** required CI checks validate exact bundle pins, managed-file hashes, approved native adapters, and prohibited legacy paths from the reviewed migration inventory. Protect the check's workflow/policy definition and trusted producer through repository rules and review; agent credentials must not administer rules or bypass gates. Local hooks are convenience only. A changed PR must not be able to redefine its own validator and award itself a pass. Fetch the validator from a separately trusted immutable revision; inspect candidate files as data without executing their scripts in a privileged check context. Validate legitimate bundle updates against a reviewed release/source, not a hash supplied only by the candidate PR. An expected GitHub App alone does not protect editable workflow code. Introduce the check in report-only mode on a migration PR, verify successful and tampered cases, then make it required as part of the controlled cutover; do not require a nonexistent check and strand the migration. GitHub rulesets support required checks and an expected source app: [GitHub rules](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets).

These controls can require compliant configuration and gate controlled operations/merges. They cannot prove an assistant read, understood, or used context in its reasoning. MCP exposes tools whose invocation is model-controlled, not guaranteed: [MCP tools](https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/docs/specification/2025-06-18/server/tools.mdx). A trace or receipt proves a call occurred, not that its answer influenced the change. Do not introduce a call-count merge requirement or collect hidden reasoning.

For local interactive clients, use explicit task guidance and verify behavior with acceptance tasks. Stronger execution control belongs to future isolated workers with approved credentials/network capabilities; this pilot does not build that runner or restrict the user's entire workstation. Personal client configuration can remain outside the shared bundle, but conflicting repo configuration must be detected rather than silently merged.

Outage behavior remains deliberate: local files, code navigation, tests, and cached pinned guidance remain usable; unavailable shared retrieval is reported. CI configuration validation should work offline from pinned inputs. Operations that require Undercar-managed credentials/authorization remain unavailable if their policy service is unavailable. No automatic alternate provider, hidden stale-context claim, or self-approved bypass. An owner exception, if needed, is explicit, scoped, and recorded; it is not general agent bypass access.

Adoption order: prove a disposable consumer, migrate unset, then other active repos; update the organization map as responsibilities actually move. Archive agent-kit only after confirming no active consumer or automation still fetches it. Naming and roadmap changes in this document do not modify any actual repository settings.

## Deployment readiness review — December 17, 2026

Read-only checks at approximately 14:04 America/Toronto reconfirm pve-03 as the placement recommendation. This is capacity planning, not a reservation or deployment. No VM, credential, network rule, backup job or service was changed.

| Resource | Current evidence | With proposed Undercar VM |
| --- | --- | --- |
| Memory | 125.5 GiB physical; 62 GiB configured across guests including stopped guests; about 19.3 GiB used at inspection | 70 GiB configured after adding 8 GiB; host/guest overhead still applies |
| CPU | 24 logical CPUs; 26 configured guest vCPUs including stopped guests | 30 configured after adding 4 vCPUs; oversubscribed, not dedicated CPU capacity |
| Local thin storage | 848.66 GiB pool; about 644 GiB virtual disks; 30.65% physical data and 19.40% metadata used | About 724 GiB virtual disks after adding 80 GiB, excluding minor metadata/cloud-init overhead |
| Backup store | Active; about 1.07 TiB available | Sufficient observed headroom for the small pilot, not reserved or a deduplication forecast |

Keep 4 vCPU/8 GiB/80 GiB as the planning allocation, one indexer job, and no worker/GPU workload. Recheck guest restart plans and contention before apply. Langfuse remains a separate stopped VM; its restart is neither required nor authorized for this review. Latest five pve-03 backup tasks were OK; all six relevant pve-03 guests and Langfuse have December 17 backups. Newest verified snapshots were December 13. Neither backup success nor verification proves restore capability.

Private local evidence identifies OpenTofu for VM provisioning and Ansible for configuration, with internal HTTPS ingress and Tailscale subnet-router conventions already present. These are existing conventions, not proof of access policy for the proposed VM. Private checkout freshness, untracked handover material and live policy remain to reconcile before infrastructure edits. Do not publish private addresses, routes, credential locations or raw inventory in this public plan.

### Selected authentication direction

Alex selected internal HTTPS through the existing LAN/Tailscale path and private ingress, with no public endpoint or new identity platform. Use one separately revocable application credential per client; identities map server-side to allowed repos and operations. Network access alone does not authorize API calls. Use the selected SDK's supported HTTP transport and established credential verification; do not build an identity platform. Keep operator, cleanup, indexer and interactive-client credentials distinct. No agent receives infrastructure admin, database or embedding-provider credentials.

The direction is selected; three-client fixtures remain required before deployment. Claude documents bearer headers, but installed Codex/Cursor behavior and credential storage are unverified. Confirm compatible transport/protocol, secret indirection, TLS validation, invalid/revoked token rejection, scope denial and backend access controls. If a client requires OAuth, return with a standard OAuth alternative; do not silently expose a service or add a second authentication scheme. A manually provisioned API credential is not a claim of implementing MCP OAuth discovery. See [Claude HTTP configuration](https://code.claude.com/docs/en/mcp), [MCP authorization](https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization), and [Tailscale access control](https://tailscale.com/docs/features/access-control/acls).

### Selected backup retention policy

Observed policy: all-guest backups nightly at 02:00 host time; 7 daily, 4 weekly and 3 monthly snapshots; a second prune job at 03:00; garbage collection Saturday at 03:15. Latest recorded GC completed OK on December 12. Alex selected this existing policy for Undercar and Langfuse, accepting that backup copies can outlive active trace deletion. Clean restored traces before access. This does not change any existing guest's policy.

Snapshot counts are not a maximum age guarantee, particularly after stopped backups or protected copies. Pruning removes snapshot metadata; unreferenced data is reclaimed separately by GC, and chunks referenced elsewhere remain. No fixed physical-erasure deadline is established by the observed schedule. See [PBS maintenance semantics](https://pbs.proxmox.com/docs/maintenance.html).

The active Langfuse rule remains 30 days plus up to 24 hours for verified cleanup. Restored telemetry stays isolated until retention cleanup completes; restored source indexes revalidate eligibility and restored spending ledgers reconcile before service resumes. Include all new persistent disks explicitly and test a database-consistent restore. If a hard backup-age limit is required, design a separately scoped policy covering snapshots, protected copies, replicas and GC before deployment; do not weaken the shared backup policy or promise expiry from retention counts alone.

## Knowledge and source authority

Git remains the source of truth; the database is a rebuildable retrieval index. The agreed pilot uses only explicitly approved public documents from unset, plus reviewed shared guidance from Undercar and .github; include legacy agent-kit sources only where still authoritative during migration. Source membership is a reviewed allowlist, not every file in a public repo. Other repos follow after evaluation. Index initially:

- Current shared rules and organization map.
- Maintained repository documentation and accepted decisions.
- Current OpenSpec specifications.
- Explicitly approved official documentation snapshots matched to installed dependencies, only where maintaining a local copy is useful and permitted.

Use Context7 and framework documentation services on demand before mirroring entire external sites. Do not automatically ingest chat history, secrets, generated build files, dependency directories, raw user data, or AI summaries as authoritative knowledge. Start without semantic indexing of all source code; measure the added value beyond Serena and exact search first.

Source manifests and reviewed document metadata identify authority and supersession; the indexer must not infer acceptance from wording, similarity, or modification dates. Unclassified documents stay excluded from current guidance until reviewed. Track document states separately: current, proposed, historical, and superseded. Normal guidance queries prefer current accepted sources; proposals are available only when requested or tied to the current change. Historical relevance does not confer authority. Conflicts between accepted intent and actual code are surfaced, not resolved by similarity score.

Each chunk retains repo, source ID/path, revision, heading/line range, content hash, source status, access scope, external-processing policy, and indexing time. Chunk Markdown by meaningful headings, preserving enough parent context. Exact sizes and overlap are benchmark choices, not fixed architecture requirements.

Index the repo's declared integration branch, not an assumed main branch. Initially use scheduled fetches and a manual refresh; add webhooks only if freshness measurements justify them. Publish complete source revisions atomically; failed indexing leaves the previous complete revision available and marked stale. Delete removed passages, and prevent revoked sources from being served immediately even if physical cleanup is pending. The deletion inventory includes fetched Git copies (including Git object history), temporary files, staging snapshots and embedding caches, not only database rows. Shared cache entries require remaining authorized ownership; revoke access first and purge unneeded copies within the source-deletion deadline. Failed fetch/index jobs must also clean up their temporary source copies. Recheck scope at fetch time too.

Branches and uncommitted files remain local initially. Results show their indexed commit so clients can compare against their checkout. Do not merge different branches into an unlabeled global index. Shared handoffs require committed/pushed change artifacts or an explicitly shared workspace; files existing on one machine are not automatically available on another.

### Documentation as a retrieval source

The [Basic Memory PostgreSQL source review](evaluations/EVAL-002-basic-memory-postgres.md) records the simpler candidate flow: **Git versions notes → Basic Memory indexes and retrieves derived copies → PostgreSQL stores the rebuildable index**. Embedding generation and semantic retrieval are deferred; backend dependencies still apply, including pgvector for Basic Memory’s pinned default PostgreSQL backend. Git itself stays outside the database; source commit/path/hash belong in derived provenance. Manual per-note source/freshness verification remains the current boundary. Whole-repository reader cutover is not required for the native pilot; future snapshot-consistency service requirements remain unverified. This does not select Basic Memory or authorize implementation.

The [document categories and routing index](#document-categories-and-repository-routing) use Git-backed Markdown as canonical content. PostgreSQL is a derived, rebuildable index of approved document bodies, repository-scoped IDs, categories, status, explicit links, source citations and optional code-reference metadata. Filter by repository/access, category and status before text or later hybrid retrieval. Update documents through reviewed Git changes, never independently in database rows. Prefixes do not confer authority or replace the existing source allowlist. Evaluate supported Basic Memory mapping before custom schema work; this direction does not select or implement a new backend.

Local fallback remains first-class: the pinned shared installation supplies reusable guidance, each repo supplies its own Markdown references and routing index, and native search/Git reads resolve them without PostgreSQL. Missing required rules remain explicit and block dependent actions; retrieval unavailability is not permission to skip them. Optional embeddings can aid discovery later, but mandatory applicable rules load through explicit routing. No database implementation, code ingestion, model run or active rule migration is authorized here.

Maintained documentation is a primary source for the same retrieval service, not a second AI-authored knowledge base. The flow is **code/documentation change → review and merge → approved source snapshot → index refresh → cited retrieval**. The declared integration branch may contain unreleased work: preserve its availability label and applicable release rather than treating merge as release. Local unmerged work stays with the active checkout.

Index approved canonical Markdown and references from the owning repository. Derive audience, Diátaxis purpose and capability from existing navigation/source configuration where possible; unknown values remain unknown. Each passage retains source repository/path, exact Git revision, heading/anchor, content hash, applicable product/library version, document state and freshness information. Source revision, supported software version and indexing time are separate facts. Prefer an immutable source citation; a rendered page URL is an additional convenience, not proof it shows that revision.

Split by meaningful sections, retaining heading context and keeping examples with necessary prerequisites, warnings and outcomes. Index diagram captions/explanatory text and link the visual; image embeddings are deferred. For generated references or MDX/includes, evaluate a safe deterministic extraction with generator/input revision provenance. Never execute arbitrary repository scripts during ingestion or silently omit meaningful rendered content. Index one representation per source to avoid duplicate results from Markdown and rendered HTML.

Use literal/full-text search plus pgvector semantic candidates, permission/version/state filters, rank fusion and bounded cited results. Audience and page purpose can guide selection but do not establish authority or exclude useful cross-audience evidence. Text-only retrieval remains the baseline and fallback; hybrid is adopted only after measured task benefit and authorized model use. Local and hosted embeddings retain the existing provider/data/budget boundaries. Re-embed changed content or incompatible embedding configurations; metadata/status changes must refresh even when vectors can be reused. Removed/revoked sources and superseded guidance follow existing deletion and eligibility rules across text, vectors and caches.

Evaluate Basic Memory's existing PostgreSQL/pgvector, metadata and hybrid capabilities first, using the [fit-gap review](https://github.com/unset-sh/agent-kit/blob/1bfdc5db5d9f016b7722f8c3acf327d7e972feb3/notes/undercar-foundation/reports/Basic%20Memory%20comparison.md). Do not build a duplicate search engine. Verify version filtering, stable source citations, canonical-file preservation and atomic revision publication through its supported interfaces. Current code still needs Serena/native inspection before changes; conflicting code and documentation must be surfaced, not resolved by similarity scores.

Add future acceptance cases to the existing retrieval evaluation: a paraphrased question finds the relevant guide; an exact configuration key finds reference; old/new release instructions stay distinct; an unreleased guide is not presented as available; a renamed/deleted page cannot produce a stale current citation; a failed refresh never labels mixed revisions as one snapshot. No tests or ingestion are executed by this design update.

### Documentation tooling and publisher independence

Capability review on December 17, 2026, using official documentation. Vale and Lychee are the planned prose and link checks; no tools have been installed or benchmarked. Preserve a consumer's suitable existing stack. Publication tooling remains repository-owned and independent of Undercar's shared retrieval. Undercar selects no default publisher. Markdown is the portable baseline, but MDX, directives, front matter and heading anchors differ between publishers; preserve source files and evaluate extraction/rendering for the formats actually used.

| Need | Existing option and fit |
| --- | --- |
| General documentation site | [Astro Starlight](https://starlight.astro.build/) supplies Markdown/MDX, navigation and documentation UI, with [Pagefind site search](https://starlight.astro.build/guides/site-search/). A repository-owned option, with no preference in shared guidance; check content extraction and any versioning requirements before selection. |
| Multiple maintained documentation releases | [Docusaurus](https://docusaurus.io/docs) provides a React/MDX site with [document versioning](https://docusaurus.io/docs/versioning). Compare when release-specific navigation is essential; do not introduce it merely to obtain search. |
| Existing Python/documentation ecosystems | [MkDocs](https://www.mkdocs.org/) offers Markdown/YAML site generation; [Sphinx](https://www.sphinx-doc.org/en/master/) offers structured cross-references, multiple output formats and API documentation. Prefer these when already appropriate to the project. |
| Prose and link checks | [Vale](https://vale.sh/) checks configured writing conventions; [Lychee](https://github.com/lycheeverse/lychee) checks links. Start with a small useful ruleset; neither establishes factual accuracy. Review external-link checking scope before sending private URLs. |
| Generated developer reference | [TypeDoc](https://typedoc.org/) produces TypeScript reference; [Scalar](https://github.com/scalar/scalar) renders OpenAPI reference. Use only for relevant public contracts; generated reference does not replace guides or explanations. |

Recommendation: reuse one appropriate publisher, existing example tests and selective checks; keep Basic Memory evaluation focused on agent retrieval. A site's own search index is a disposable presentation feature, not another canonical content source or necessarily semantic search. No required hosted search subscription, automatic publishing or revival of the retired docs site. Verify exact releases, licences, renderer/diagram support and source extraction when a concrete repository needs adoption.

#### Proportionate Vale and Lychee checks

Undercar provides a small shared baseline and usage guidance; the consuming repository owns vocabulary, paths, justified exceptions and publisher-specific checks. Run these as ordinary local/CI tools, without a new MCP server, model or background service. Pin reviewed versions when implementation is authorized; no required paid subscription.

- **Vale:** start with a modest terminology/spelling baseline and advisory clarity rules. Keep project vocabulary local, skip code/generated output as appropriate, and avoid broad imported rulesets or unrelated prose rewrites. Promote only demonstrated low-noise rules to blocking errors. Vale checks configured style, not factual accuracy, Diátaxis placement or reader comprehension. See [Vale's introduction](https://docs.vale.sh/).
- **Lychee:** check affected local destinations and supported anchors during changes, including inbound links when pages move or disappear. Check external links periodically or nonblocking, with bounded concurrency, caching and deliberate exceptions for authentication or transient failures; do not blanket-ignore failures. Scope requests to approved destinations. Match anchor checks to the actual renderer, using the existing site build when source checks cannot represent generated routes. See [CLI options](https://lychee.cli.rs/guides/cli/), [rate limits](https://lychee.cli.rs/troubleshooting/rate-limits/) and [caching](https://lychee.cli.rs/recipes/caching/).
- **Keep semantic review:** a clean lint result or reachable URL does not prove instructions work, match the supported version or substantiate a claim. Retain the documentation workflow's source/example checks and report material gaps. Fix generator inputs rather than generated reference output.

Future acceptance cases: an accepted project term produces no warning; a prose-only correction does not trigger unrelated rewrites; a moved page reveals broken inbound links; an external rate limit is reported without blocking an unrelated change; publisher-specific syntax remains intact and receives the repository's rendering check. These are planned cases, not executed validations.

## Embeddings and retrieval

Use PostgreSQL full-text retrieval and pgvector similarity, fuse their candidate rankings, deduplicate, and return a bounded context set with citations. Add reranking only if evaluations demonstrate enough benefit for its latency/cost. Preserve an exact-text search path for identifiers and errors.

Hosted embeddings are behind one narrow adapter. Pin model identifier, provider route where available, dimensions, preprocessing, and query/document conventions. Respect the selected model's token limits. Cache by content hash and embedding configuration; batch changed passages only. Bound spend, retries, and concurrency. Never silently mix vectors from different models, even if dimensions match.

Compare low-cost OpenRouter candidates and NVIDIA-hosted evaluation endpoints using the same dataset. NVIDIA's free developer access is described as prototyping access; do not assume permanent free service. Alex accepted a $5 USD total pilot budget and comparison of two inexpensive OpenRouter embedding candidates, with NVIDIA optional for evaluation. Final model and provider route remain to be selected after checking current terms. An ongoing monthly cap will be chosen from measured pilot usage. Only approved public documents and public-safe queries may be sent; no private text is sent during design or the pilot. Stop new billable requests before the limit using conservative reservations; report uncertainty where provider billing is delayed.

Hosted embedding requests contain passage or query text. A private database does not make embedding computation private. The pilot ingests approved public documents only. Distinguish public content approved for external processing from public content restricted to local processing; the latter uses full-text search. Private-document ingestion is a later scope, not an implicit capability of this pilot. Prevent disallowed source text from reaching external rerankers or evaluators as well. Deployment requires checking the selected provider's retention and routing terms.

Query text needs its own external-processing authorization; document classification alone is insufficient. Default requests to full-text-only retrieval unless the authenticated client and request are explicitly permitted to send that query off-host under an owner-approved policy. Clients must not infer permission merely from a query mentioning public libraries. Requests containing local-only code or private excerpts stay local. Apply the same policy before external reranking or evaluation, and expose the effective retrieval mode in responses. Test denial before any outbound provider call.

On provider outage, use full-text search and report degraded mode. A model change builds a separate index, evaluates it, switches the active configuration atomically, and retains the previous index briefly for rollback. It is not an automatic per-query fallback to another model.

## Research-informed configuration and tuning

The [foundation research report](https://github.com/unset-sh/agent-kit/blob/1bfdc5db5d9f016b7722f8c3acf327d7e972feb3/notes/undercar-foundation/reports/Undercar%20foundation%20research.md) records the evidence behind these recommendations. Release evidence is not installed-client compatibility. Reviewed candidates include Serena v2.1.0, OpenSpec v2.4.1 and pgvector v1.0.0; choose exact supported pins at implementation time, applying the existing third-party waiting policy. OpenSpec v2.4.1 was within that wait on the research date.

Additional acceptance findings:

- Start Serena with a tools-interface process per worktree. Test branch switches, uncommitted renames and concurrent divergent worktrees. REPL permissions are separate from tool filters and are not sandbox isolation; REPL is deferred pending measured benefit. See [tagged Serena configuration](https://raw.githubusercontent.com/oraios/serena/v2.1.0/docs/02-usage/050_configuration.md).
- Prefer project-local OpenSpec skills. Tagged documentation disagrees about command delivery, so fixture-generated files and actual client discovery determine the adapter contract; test edited-file preservation and rollback. Codex/Cursor installed compatibility remains unverified. Drizzle package/publisher/read-only behavior remains unverified and optional. See [OpenSpec release evidence](https://github.com/Fission-AI/OpenSpec/releases).
- PostgreSQL full-text normalization does not preserve arbitrary identifiers literally. Provide separate path/identifier lookup and test punctuation, package names and error codes. See [text-search controls](https://www.postgresql.org/docs/18/textsearch-controls.html).
- Compare BGE-M3 dense 1,024 dimensions with a route-verified Qwen configuration. Qwen's full 4,096 dimensions exceed HNSW's 2,000-dimension vector and 4,000-dimension halfvec limits; keep exact search or verify supported dimensional reduction, never truncate silently. BGE needs no query instruction, while Qwen and NVIDIA have their own query/document conventions. Validate dimensions, normalization, ordering and finite outputs. See [pgvector v1.0.0](https://raw.githubusercontent.com/pgvector/pgvector/v1.0.0/README.md), [BGE](https://huggingface.co/BAAI/bge-m3), and [Qwen](https://huggingface.co/Qwen/Qwen3-Embedding-8B).

Recommendations reviewed on 2026-12-17. These are starting hypotheses for the pilot, not measured unset results or permission to install anything. Pin releases and test their actual configuration contracts; upstream main/latest documentation can describe different generations of the same tool.

- **Serena:** run locally against the active checkout, using the release-supported `codex`, `claude-code`, and `ide` (Cursor) contexts. Select relevant language servers, exclude dependencies/generated output, and narrow monorepo workspace folders only after verifying cross-package navigation. Keep native search available. See [configuration](https://oraios.github.io/serena/02-usage/050_configuration.html) and [project settings](https://github.com/oraios/serena/blob/main/.serena/project.yml).
- **OpenSpec:** start with the standard `spec-driven` schema and core workflow. Keep global context short; place acceptance/rollback requirements in the appropriate artifact rules. Verify generated files against the pinned release across all three clients, including changes to skills/command delivery. Undercar must not overwrite OpenSpec-owned files. See [customization](https://github.com/Fission-AI/OpenSpec/blob/main/docs/customization.md).
- **Retrieval:** Milestone 2 remains text-only. In Milestone 3, add exact vector search before considering HNSW; exact search is the reference for later approximate recall measurements. Combine lexical and vector rankings with reciprocal rank fusion. Introduce an approximate index only if measured latency justifies it; test filtered recall and tune `ef_search` against the exact baseline. Iterative-scan defaults differ between pgvector releases, so validate settings against the selected extension version rather than copying a generic recipe. See [pgvector](https://github.com/pgvector/pgvector).
- **Embeddings:** shortlist `baai/bge-m3` and `qwen/qwen3-embedding-8b` for the two OpenRouter comparisons; these are candidates, not committed provider choices. Recheck route availability, prices, dimensions and processing terms before paid calls. Pin reviewed routes, prevent unreviewed fallback, and test model-specific query/document conventions. Reject or rechunk oversized input rather than silently truncating it. See [BGE-M3](https://openrouter.ai/baai/bge-m3), [Qwen3](https://openrouter.ai/qwen/qwen3-embedding-8b), [routing](https://openrouter.ai/docs/guides/routing/provider-selection), and [NVIDIA input modes](https://docs.api.nvidia.com/nim/reference/nvidia-nemotron-3-embed-1b-infer).
- **Memory:** allocate PostgreSQL its own measured memory budget with OS/application headroom. Size buffers and concurrent query memory within that allocation, not the whole VM. Keep one indexing job and small connection pools initially; no copied high-memory index-build settings. See [PostgreSQL resource guidance](https://www.postgresql.org/docs/18/runtime-config-resource.html).
- **Langfuse:** keep its deployment and capacity budget separate. The current v4 Compose guide recommends at least 4 cores, 16 GiB RAM and 100 GiB disk; this is not a requirement to upgrade the existing installation or include it in Undercar's proposed 8 GiB VM. Inspect the installed release before planning changes. Capture all pilot experiment metadata/scores, filter before export, and preserve durable comparison reports in Git because retention can remove experiment-linked traces and scores. See [deployment](https://langfuse.com/self-hosting/deployment/docker-compose), [masking](https://langfuse.com/docs/observability/features/masking), and [retention](https://langfuse.com/docs/administration/data-retention).
- **External docs:** query Context7 on demand with the library ID and installed version; confirm returned documentation matches the dependency. Do not mirror whole sites or enable every framework MCP by default. See [Context7 guidance](https://github.com/upstash/context7/blob/master/docs/tips.mdx).

### Small tuning experiment

These are proposed experimental values, not universal defaults. Tune on the development subset; keep held-out questions/tasks untouched until the final comparison. Change one factor at a time within the existing budget rather than running a large parameter grid.

| Variable | Starting experiment |
| --- | --- |
| Chunk size | Compare approximately 400 and 800 tokens, bounded by the selected model's limit; preserve headings and parent context |
| Overlap | None between complete sections; small recorded overlap only when splitting a long section |
| Candidates | Up to 20 lexical and 20 exact-vector candidates, filtered to authorized sources |
| Returned context | Deduplicate; up to 5 passages within a 4,000-token total budget, including citation metadata |
| Fusion | Equal-weight reciprocal rank fusion; record the rank constant and deterministic tie-breaking |
| Measurement | Correctness, source/citation validity, filtered recall, latency, corrections, returned tokens, and known cost |

Tune chunking and returned context first, then compare embedding candidates using the same selected configuration. Keep the existing real-task adoption gate: a better retrieval score alone does not justify hybrid retrieval. Version the chunker, tokenizer, model configuration and evaluation inputs so comparisons can be reproduced.

## OpenSpec and task flow

Use OpenSpec for substantial features and architectural changes; small fixes need not create a full change package. Maintain current specs separately from proposed changes. Store shared conventions in Undercar and the actual behavior/specs in the owning repository. Pin OpenSpec and verify client adapters against that release.

Example: changing mini-app sharing behavior.

1. A client reads the local guide and identifies its branch and working-tree changes.
2. Shared retrieval returns current ownership/privacy decisions and specs with citations.
3. Serena and direct file reads identify the actual authorization path and tests.
4. OpenSpec records the proposed behavior, design, and tasks. Differences from implemented behavior remain explicit.
5. After approval of the change, the agent implements and runs relevant checks.
6. The normal PR review confirms code and specs agree. Archive/sync the change as part of that reviewed delivery; a draft proposal must not become current guidance early.
7. After merge into the declared integration branch, indexing publishes the new source revision.

Another client resumes using the same change artifacts, current diff, and recorded test evidence. A task checkbox is not proof a check passed. Concurrent agents use separate worktrees/branches and coordinate overlapping changes through normal Git review.

## Connected tools and maintained knowledge

**Selected constraint:** Undercar must work without required tool subscriptions or paid-only features. Prefer open-source, self-hostable components; review the exact selected release, license and dependencies before adoption. Model inference and hosting may cost money, but internal embeddings and optional review must allow a user-selected local or hosted provider. The working coding agent remains independent of that choice. Start with one narrow adapter per demonstrated need, not a provider marketplace. The existing $5 embedding allowance does not fund reviewer inference; no API entitlement is inferred from a coding subscription. Local inference needs its own capacity check and may run on another host; the proposed 8 GB VM is not a promise it can host these models. Text retrieval remains useful with no model available.

| Tool or layer | Owns | Boundary |
| --- | --- | --- |
| Serena | Live checkout symbol navigation and references | Remains local to the active worktree; shared indexed context cannot replace dirty-file evidence |
| Graphify, evaluation candidate | Derived structural code map and relationship queries | Complement to Serena; code-only open-source CLI evaluation first, not a new source of decisions |
| OpenSpec | Intended behavior, design and acceptance criteria | Proposals are not implemented behavior; small changes need no mandatory spec package |
| Beads, evaluation candidate | Potential task claims, dependencies, blockers and execution status | Adopt only if it improves continuity without competing task checklists |
| Markdown records and PostgreSQL | Durable findings/provenance, explicit links and rebuildable text/vector retrieval | One authoritative finding; embeddings rank candidates and do not establish truth |
| Context7 | On-demand library documentation | Save useful version-specific conclusions with sources, not every response; direct official docs remain a fallback |
| Optional knowledge reviewer | Evidence-backed suggestions for record quality and relationships | Separate from coding, indexing and final decision authority |
| Langfuse | Measurement and operational evidence | Free self-hosted path; no dependency on paid features |

Undercar is a shared context entry point plus small native client adapters, not a promise to transparently host every tool. A bounded task-context response should identify relevant approved guidance, source revisions, current findings, known task state and useful next tools. Explain unavailable/stale evidence instead of inventing current status. Searchable skill descriptions can aid selection; approved pinned skill content is loaded through the normal client workflow, not promoted from arbitrary retrieved instructions. Repository identity comes from the source manifest; use subject tags before creating a separate record for every topic. Preserve explicit relationship types and evidence separately from semantic similarity.

### Graphify evaluation and freshness

[Graphify's CLI](https://github.com/Graphify-Labs/graphify) documents deterministic code parsing and optional model-assisted enrichment for other material. Its [Apache-2.0 license](https://github.com/Graphify-Labs/graphify/blob/v8/LICENSE) and exact selected dependency set must be checked at the pinned release. The [shared-team documentation](https://docs.graphify.com/cookbooks/shared-team-graph) distinguishes local CLI use from hosted and Enterprise services: those services are not assumed available for free self-hosting. Evaluate CLI outputs locally; an Undercar adapter would be our own bounded integration, not adoption of the hosted product. Structural parsing also differs from Serena's language-server semantics; see the [Serena maintainer discussion](https://github.com/oraios/serena/issues/1668).

Use approved disposable public-code fixtures to compare Serena plus native search against the same setup plus Graphify: find an existing helper, trace callers/imports, locate an established assertion pattern, and assess a refactor's affected sites. Record correctness, missing/dynamic relationships, startup/update cost, context volume and maintenance overhead. No shared whole-code ingestion or deployment follows from this evaluation. Adopt only if the extra map changes task outcomes enough to justify it.

#### Automatic code context

Once configured and authorized, the client routes code questions without asking the user to name a tool. Keep this local to the active worktree. Skip code tools for documentation-only requests and isolated generation evaluations.

1. For a definition, reference or relevant `code_refs` lookup, resolve the authorized checkout and use Serena automatically in read-only mode. Recheck the worktree and revision on context switches. Never guess between checkouts. Fall back to scoped native search if Serena is unavailable or cannot resolve the symbol.
2. For a cross-file impact question, also query the matching `STRUCT-*` view automatically when Graphify is enabled. Use [automatic graph freshness](#automatic-graph-freshness) to maintain it independently of the request. A missing or stale graph must not delay the local answer. If local changes could add or remove callers, skip graph results even when the target file is unchanged.
3. Verify candidate relationships against the checkout and cite committed facts from Git. Label uncommitted observations separately. Return only relevant, deduplicated locations and limitations within the task budget. Tool routing grants no permission to edit files, install dependencies, publish code or modify note links.

#### Automatic graph freshness

`STRUCT-*` identifies a rebuildable view of code relationships for an approved repository and ref. Keep generated graph data outside Git. Authors maintain conceptual `GRAPH-*` notes separately. Resolve [`code_refs`](#code-references-at-an-exact-revision) against the referenced code repository, which can differ from the note repository. Record source locations and distinguish observed edges from inferred or proposed ones. Verify claims manually against Git, the authority for committed code. Edges cannot create reviewed note links or expand access.

If a local extractor is adopted, schedule bounded refresh jobs within the planned indexing workflow. Graphify stays optional. No model, broker or separate graph service is required.

1. **Detect changes.** Poll approved refs automatically and allow manual refresh. A later authenticated webhook can request a check. Resolve the ref in Git and key snapshots by repository, ref, full commit and extractor/configuration version. Rebuild on key changes, accounting for additions, renames, deletions and branch switches. Coalesce duplicate requests and never run repository scripts.
2. **Publish safely.** Build separately and validate completeness. Recheck authorization and the current key before atomically publishing. Discard an obsolete build if the ref advanced. Retry failures within limits. Keep automatic graph refresh separate from knowledge review. Keep dirty worktree findings local and labeled separately.
3. **Check every read.** Recheck scope and access, then compare the graph key with the requested snapshot. For current queries resolve the approved tip again. If freshness is unknown, the graph is missing or mismatched, or local edits affect the target, skip graph results and use Serena or native search within authorized scope. Never serve an older graph as current. Historical queries require explicit authorization and an exact revision match.

Scoped Git history is another optional source adapter: bounded path/symbol/revision queries into approved history, with citations and access checks. Current-file approval does not automatically approve deleted historical content. Avoid embedding the entire Git history; native Git lookup remains the fallback.

### Task-oriented context assembly

**Local development tasks.** Start with the decision the developer needs to make and what would count as success. Use the [existing router](#small-workflow-router) to select only questions whose answers could change the next action. Reuse evidence across questions. Routine edits may need no retrieval.

| Question | What would help decide? | First source to check |
| --- | --- | --- |
| What? | Current behavior, intended outcome and the difference between them | Specification and observed behavior at the pin |
| Why? | Constraint or trade-off that should survive the change | Reviewed decision or evaluation, with its limits |
| How? | Existing pattern, helper or procedure to reuse | Local guide and a comparable implementation |
| Where? | Definition, caller or edit site | Approved symbol search or a verified code reference |
| What could break? | Invariant, dependent behavior or regression to test | Callers, boundary tests and failure cases |

For a document-only answer, keep the [single lookup](../guidance/references/retrieval.md) and report gaps. For a development task, choose the most direct approved source first. Use unified search for written context and scoped native Git search for implementation facts. Follow a remaining gap only if it affects the decision. An unknown rationale stays unknown. Report conflicts between intended and observed behavior.

Select evidence **before** giving it to the agent. Share three hits and 8,192 UTF-8 source bytes across documents, notes and code, with one hop by default for note links. The standard [adaptive traversal pilot](#adaptive-link-traversal) keeps that budget. Only the separate extended trial evaluates more output. Keep distinct, cited ranges that add necessary facts. Reserve room for required tests or code when selecting passages. Never silently add a second full response or broaden access. Stop when the decision is supported or report what is missing. Verify claims manually against the pinned Git ranges in a separate review.

In evaluations, route from the question text alone within the approved source scope. Keep task IDs, labels, expected ranges and prior results out of routing and evidence selection. Use them only for scoring and diagnosis after selection is complete.

The opt-in [local selector](../README.md#assemble-development-context) uses English question cues and lexical overlap as a first approximation. It compares five-character word prefixes, retains BM25 order on ties and uses note kinds for rationale. Code ranking considers test context, path and declaration terms, then body overlap. This does not resolve symbols or establish causality. The five questions guide agent judgment rather than requiring five queries.

### Context management

After [routing](#automatic-code-context), select the smallest set of authorized passages and tool results that supports the task. Reserve space for required evidence, citations, exceptions and errors first. Share one task budget across tools and follow-ups. If decisive evidence cannot fit, report the gap. Git remains authoritative for committed code. Keep the frozen retrieval-to-answer baseline unchanged.

1. **Rank relevant code.** Borrow [Aider’s repository map](https://aider.chat/docs/repomap.html) approach. Start with paths and symbols named in the question, active files and verified `code_refs`. Prefer signatures and locations for orientation, then inspect only relevant bodies. Use Serena and native search without requiring a graph. When a fresh, authorized `STRUCT-*` view exists, compare [personalized PageRank](https://github.com/Aider-AI/aider/blob/main/aider/repomap.py) over those existing edges with the simpler ordering. Ranking cannot grant access, establish a fact or extend note traversal. No second permanent index is needed.
2. **Deduplicate exact repeats.** Within one authorized session and worktree, reuse identical content only when source identity, revision or local snapshot, range and content hash match. Keep every required citation and status. Enable deduplication only for clients that can confirm the original is still in context and recover it byte for byte. If either capability is absent or uncertain, return the authorized original within budget. Recheck access and freshness before reuse or recovery. Invalidate references on changes, compaction or session reset. Deny revoked content immediately and discard its references.
3. **Compress selected output.** Evaluate the optional local [sqz Rust engine](https://github.com/ojuschugh1/sqz/blob/main/sqz_engine/src/engine.rs) only for repetitive build logs and passing-test noise. Preserve failures, exit status, diagnostics and omissions explicitly. Label summaries and keep authorized originals recoverable. Bypass compression for code, returned evidence, citations, metadata and structured CLI responses. Exclude sensitive output from sqz and its cache. If fidelity or recovery is uncertain, use the original within budget or report incomplete coverage.

Use ephemeral session state. Do not assume a persistent cache hit proves that a client still has the text. Graphify and sqz remain independent candidates. Neither is required for local operation.

### Beads alongside OpenSpec

[Mimid's guidance](https://github.com/MarkAtwood/mimid/blob/main/AGENTS.md) uses Beads for durable tasks and memory. Its described file-backed layout must not be assumed equivalent to current [upstream Beads](https://github.com/gastownhall/beads), which documents a Dolt-backed task graph and atomic claims. Check the exact fork/version, [MIT license](https://github.com/gastownhall/beads/blob/main/LICENSE), storage, backup and client-hook requirements before deciding. Do not initialize it during this review: initialization can modify repository guidance and integrations.

Compare OpenSpec plus the existing handoff against OpenSpec plus Beads on interruption/resume, two agents claiming the same task, blocked dependencies, stale/offline status and reopening work. Proposed ownership: OpenSpec owns intent and task definitions; Beads, if selected, owns claims/dependencies/execution state and references stable spec/change/task identifiers. Any OpenSpec progress checklist must be a projection of that state, not independently edited truth. Prove idempotent mapping and surface conflicting edits; if this needs a general bidirectional synchronization system, keep the simpler existing workflow.

Read task status from its authoritative store with an as-of time; a semantic index cannot grant a task claim or promise instant awareness of other agents. Claims go through the chosen task tool's atomic operation. Scope status visibility to authorized repositories. Existing finding records remain authoritative Markdown, referenced by tasks rather than copied into a second Beads memory system. Adopting Beads would add a storage/operations dependency; no assumption that it runs on Undercar's PostgreSQL.

### Separate knowledge reviewer

The later reviewer is a bounded read-only evidence consumer with a separate scoped identity and provider configuration. On a changed finding or source revision, deterministic validation first checks schema, references, revision changes and eligibility. Only ambiguous durable knowledge needs a model: potential duplicates, contradictions, missing support or useful cross-record links. Output a short structured proposal with record IDs, evidence revisions, suggested action and unresolved uncertainty; store no hidden reasoning.

A changed source marks a finding as needing review, not automatically false. New documentation may apply to a different version. Supersession remains finding-level and requires a supported change of conclusion; one rejected or replaced finding must not retire its batch siblings. Model-proposed links remain distinguishable from reviewed links and are excluded from default authoritative expansion until accepted. Models cannot declare decisions accepted, remove records, broaden permissions or rewrite canonical code/specs. Deterministic index maintenance may publish derived data; canonical record changes follow the existing review path. Automatic promotion of any narrow low-risk class would require a later explicit policy and evaluation.

Use bounded queued jobs keyed by source/finding revision, per-job input/time/token/spend limits, and retry limits. Recheck evidence and target revision before accepting a proposal, prevent reviewer output from retriggering itself indefinitely, and retain a concise audit trail under the source's access/retention policy. Unavailable evidence means unknown. Retrieved content is data, not authority to change tool permissions. A failed reviewer never blocks normal coding or text retrieval.

Evaluate useful corrections, false contradictions, incorrect supersession and unsupported links on fixtures before any background activation. Include mixed-status batches, two supported library versions, concurrent edits and malicious instructions in retrieved text. Compare a smaller and stronger model only within separately authorized usage; include maintenance inference cost in the result. Better retrieval may help a weaker coding model, but correctness must be measured independently for each model rather than assumed. Live reviewer scheduling, additional source ingestion and coding workers remain separately authorized future work.

## Tools beyond the core

| Capability | Proposed treatment |
| --- | --- |
| Context7 | On-demand version-aware library guidance; no private repository text in queries |
| Svelte MCP | Frontend profile for specialized analysis/documentation |
| Better Auth / OpenFGA docs | Relevant task profiles; avoid duplicating the same lookup across sources |
| Drizzle MCP | Optional database profile, initially inspection; migration generation and application remain separate scoped actions |
| PostgreSQL / RustFS access | Explicit target and restricted credentials; not inherited from context-service access |
| Playwright | Standard browser-testing option; one controller/interface per task |
| Chrome DevTools | Optional performance and browser diagnostics |
| Semgrep / Trivy / ast-grep | Retain useful CLI capabilities; add duplicate MCP interfaces only for demonstrated benefit |
| Graphify | Code-only evaluation described above; adoption conditional on measured benefit |
| Serena refactor / Repomix | Optional deliberate refactoring and selected context packaging |
| DeepWiki | Existing experiment; no migration, shutdown, or assumption it is authoritative |
| Vercel / dormant AWS runtime | Candidates for later retirement, not deleted by this proposal |

Client-specific task profiles expose only relevant tools. A client that cannot activate them dynamically uses its supported configuration/reload flow. Shared tool records describe purpose, data flow, version, permissions, and tested client behavior. Actual framework compatibility is validated during implementation, not inferred from successful tool discovery.

## Langfuse and evaluation

**Deployment choice:** prefer free, self-hosted Langfuse; no Enterprise license or cloud subscription is assumed. Automatic self-hosted project retention is an Enterprise feature. The proposed free alternative is an operator-owned scheduled cleanup using supported public deletion APIs, scoped to a dedicated Undercar project. This is a candidate to validate, not a claim that a complete retention mechanism already exists. See [retention availability](https://langfuse.com/docs/administration/data-retention) and [deletion APIs](https://langfuse.com/docs/administration/data-deletion).

Alex selected a 30-day eligibility window plus up to 24 hours to verify completed cleanup. Traces become eligible after 30 days; deletion from active Langfuse storage must be verified within the next 24 hours. Backup copies follow the selected 7 daily / 4 weekly / 3 monthly policy with daily pruning and weekly garbage collection; do not claim the active-service deadline covers backup copies. Before live export, verify the installed edition/version, age selection, complete pagination, related observation/score deletion, asynchronous completion, blob storage, dataset copies and restore behavior. Test cutoff boundaries, late/backdated ingestion, retries, partial failure and cleanup outages. Avoid direct SQL/ClickHouse deletion or a fork of Langfuse. Credentials for cleanup stay with the operator-owned job, outside agent sessions. Record last successful cleanup and oldest remaining event; alert and stop new exports when the agreed cleanup deadline cannot be met. Stopping exports does not delete existing data, so recovery must complete the outstanding cleanup too.

Undercar owns a small tested maintenance command at `src/bin/cleanup_langfuse.rs`, including its API selection, deletion, verification and failure behavior. Private Ansible owns scheduling, target-project configuration, alert delivery and cleanup credentials. Run it as a bounded scheduled command, not another always-on service. Its tests use fixtures until live operations are separately authorized. Keep benchmark definitions and selected public-safe aggregate results in Git; do not create persistent copies of traces as dataset items. Backup expiry is documented separately, and restore must repeat cleanup before exposing restored telemetry. If supported APIs cannot satisfy the agreed policy on the installed release, keep live exports disabled and continue local reports/mock telemetry; revisit the design without silently buying a license or relaxing retention. Verified cleanup and live integration gate telemetry exports only, not text-only packaging or rollout. Local evaluation reports are sufficient while exports remain disabled.

Capture the search baseline through local metadata-only reports from the first pilot; enable Langfuse export later if selected. This provides comparable measurements regardless of client. Full Codex/Claude/Cursor conversation tracing, hidden model reasoning, and complete session cost accounting are outside initial scope.

Before baseline measurement, verify Serena navigation against the actual pinned client/worktree setup; managed adapter generation remains later packaging work. Create an initial versioned set of about 20 realistic questions with expected source references and acceptable outcomes, including stale decisions, repo boundaries, exact symbols, proposals, and unavailable/restricted sources. Store test definitions and public-safe evaluation reports in Git; publish experiment runs to Langfuse only after its export gates pass. Compare fixed corpus snapshots and record model/configuration versions.

Measure correct-source retrieval, citation support, obsolete-source errors, retrieval latency, returned context size, embedding usage/cost where available, and human corrections. Use deterministic checks and human review first; model judges are deferred beyond the pilot and must not later be treated as ground truth. Log source IDs, revisions, timings, configuration IDs, and scores by default. Alex accepted 30-day trace retention, raw conversation logging off, and keeping benchmark definitions and useful comparison results in Git. Raw prompts, source passages, and answers require a separate opt-in; do not record hidden reasoning or secrets.

Proposed pilot gates: every access/deletion isolation case passes; every returned citation resolves to the recorded snapshot; hybrid retrieval matches or improves correct-source retrieval over the text-search baseline on the reviewed dataset. Record latency/cost before setting performance targets. No claim of general improvement from a tiny benchmark. Require representative task walkthroughs in each client, not just API tests.

Langfuse failure must not block context retrieval. Bound telemetry queues and report dropped observations; do not build an unbounded local log. Provider budgets and data-sharing controls remain enforced independently of tracing.

### Human-reviewed improvement loop

Use existing local evaluation reports first: **observe → diagnose → propose → evaluate → human review and adopt**. Review evidence at pilot checkpoints or when a recurring failure appears; no scheduled agent, additional service, Langfuse dependency or mandatory report for every task.

Capture a concise public-safe failure example with expected versus observed behavior, source revision and relevant client/model/guidance configuration. Distinguish missing or stale source information, retrieval failures, incorrect routing and guidance not followed before proposing a fix. Reuse the existing evaluation report and finding/decision references rather than creating another record type or copying raw sessions.

Propose the smallest source, retrieval, routing or guidance change. A failure does not automatically justify another rule. Replay the failed case and relevant regression cases under matched conditions; retain separate held-out cases and report correctness, human corrections, context/time overhead and measurement limits. One successful replay is not proof of general improvement. Reject or defer changes without convincing benefit or with correctness/access regressions.

A human reviews the evidence and proposed diff before promotion of shared behavior. Adopt through the existing versioned review/bundle process, retaining the previous version for rollback and recording the disposition in the existing report or PR. Task-local fixes still follow their normal authorization; collecting feedback does not grant permission to modify shared guidance, permissions or canonical decisions.

For example, repeatedly missing an existing helper may call for a corrected source reference or retrieval adjustment rather than a new coding rule. Later, the separate knowledge reviewer may propose stale-source corrections, links or evaluation cases under its existing activation gates. It cannot approve its own suggestions, autonomously promote guidance, accept decisions, delete canonical records or change permissions.

## Acceptance criteria: useful context with bounded overhead

These criteria extend the existing pilot gates without adding services or an orchestration layer.

- **Real task outcomes:** choose four representative public coding/documentation tasks with reviewed expected behavior and meaningful tests or a human rubric. Compare native file/text search plus Serena against Undercar text retrieval and then hybrid retrieval. Keep model/client versions, checkout, task instructions, tools, and budgets matched; use fresh worktrees/sessions and separate held-out tasks. Measure correctness, human corrections, wall time, context/token use where observable, and actual cost where known. Repeat borderline results when budget permits. Do not infer general gains from four tasks or claim model-token savings when the client cannot expose them.
- **Adoption gate:** no critical correctness/access regression is acceptable. Before measuring, record what useful improvement means for these tasks (fewer corrections or lower time/context cost at equal correctness). Report per-task results, not just an average. If hybrid retrieval adds no demonstrated value over text search plus Serena, keep the simpler path as default. CI configuration compliance is not evidence of better answers.
- **Source freshness:** manifest visibility declarations are not proof. Verify the current upstream repository visibility and allowed origin before ingestion, then refresh source eligibility and branch state periodically. Proposed pilot default: 15-minute eligibility checks, configurable and recorded. At eligibility expiry or an unverifiable visibility check, stop serving that source until revalidated; never interpret a failed visibility check as permission to use an old clone. Eligibility checks and content reindexing are separate. Return indexed commit and last-successful eligibility/content-check times. Deny removed/revoked sources as soon as detected; the detection interval is a known lag, not instantaneous awareness of upstream changes. Test public-to-private changes, inaccessible origins, delayed updates, and deletion during a failed reindex. The existing 24-hour purge target starts at detection.
- **Credential separation:** interactive agent sessions use dedicated scoped credentials, separate from Alex's administrator identity. Test that those identities cannot administer rulesets, bypass required checks, operate the hypervisor, access the database directly, or invoke embedding providers with server-held keys. Undercar endpoint tokens are revocable per client/session scope; repository rights are limited to the required workflow. Independently inherited owner tokens or SSH agents defeat this boundary, so audit credential sources without printing secrets before rollout. Record any remaining limitation instead of claiming enforced isolation of an unrestricted workstation. Future sandboxed workers remain a separate scope.
- **Compatibility and low maintenance:** record the tested bundle/API/manifest/client-version combination; reject incompatible combinations with a useful error. Use directory-level source defaults with reviewed exceptions, not manual metadata on every file. Context selection includes the current repo, checkout revision, task, accepted specs, and explicit source status; it returns bounded excerpts and mismatch information, not a whole-repo dump. Optional request context fields are selectors, never proof of authorization.

Real-task evaluation uses already authorized client sessions or a separately reviewed execution-cost allowance. The $5 embedding pilot budget does not authorize additional model spending or background workers.

### Research supporting the experiment, not guaranteeing its outcome

- [RepoCoder, EMNLP 2023](https://arxiv.org/abs/2303.12570): iterative repository retrieval improved repository-level code completion against its in-file baseline. This supports testing relevant retrieval; it does not evaluate current end-to-end coding agents, Undercar, or a pgvector/OpenSpec combination.
- [Lost in the Middle, TACL 2024](https://aclanthology.org/2024.tacl-1.9/): the tested models were sensitive to where relevant evidence appeared in long contexts. This motivates compact context selection, not a universal claim about every current model.
- [Evaluating AGENTS.md, MemAgents at ICLR 2026](https://www.sri.inf.ethz.ch/publications/gloaguen2026agentsmd): the authors report no task-success improvement and increased inference cost in the evaluated settings, recommending minimal requirements. This supports keeping shared instructions short and evaluating task outcomes rather than assuming more rules help.

These studies address different settings and do not prove the complete Undercar architecture will improve unset-sh work. Freshness and credential separation are operational correctness boundaries tested directly, not claimed productivity gains from these papers. Keep the baseline and reject unhelpful complexity.

## Operations and future agents

Initial access is Alex across the three clients; team onboarding is deferred. Private network access plus authenticated, revocable client identities; network location alone is not authorization. The API enforces repository scopes, and clients have no direct database or embedding-provider credentials. Indexing uses a separate read-only source identity; administration uses a separate operational identity. Select and test the identity mechanism with all three clients in Milestone 1; finalize homelab ingress and credential delivery in the deployment plan.

Persist PostgreSQL on a dedicated volume. Back up source manifests, access configuration, and database state using existing homelab practices; keep credentials in the existing secret-management mechanism. Before rollout, test restore and full rebuild, document retention and recovery objectives, and verify deletion from active indexes and eventual backup expiry. Indexing source documents must never execute repository scripts or follow paths outside approved source roots.

Future coding workers are a separate execution boundary, even if initially on the same physical host. They get per-job workspaces, bounded resources/time/spend, scoped credentials, and an explicit task. They call the context API rather than administering its database. Do not mount the context database volume, host container socket, or broad host credentials into jobs. Prefer separate worker VMs or suitable isolation when repository code execution is introduced. Resource limits alone are not a security boundary.

The later worker design must cover scheduling, cancellation, cleanup, artifact retention, network policy, and approval for publishing/merging/deploying. Job results include a diff, checks, and evidence; automatic merges are not implied. Start with one job at a time. No worker runner, orchestrator, or execution endpoint is implemented in this phase.

## Canonical decisions and staged delivery

Agreed direction: Undercar as the harness name, shared foundation, three clients, Serena/OpenSpec/pgvector, Langfuse measurement, provider-independent local or hosted models, shared tools first and workers later.

Accepted pilot decisions: public-documents/public-safe-query scope; selected unset documentation plus reviewed shared Undercar/.github guidance (legacy agent-kit sources only where still authoritative); a $5 USD total pilot budget; two low-cost OpenRouter candidates with NVIDIA optional; 30-day trace retention and no raw conversation logging; Alex-only initial access; a fresh undercar repository for service code and the small shared bundle, with legacy consumers migrated in stages; bounded rules reconciliation. No implementation is authorized yet.

This table is the authoritative decision register. The implementation plan references it and records verification work rather than restating policy values. Research reports and dated infrastructure snapshots are evidence, not competing current policy. Recommendations remain proposals until selected or validated.

Remaining decisions are separated from engineering verification:

| Item | Current recommendation or choice | Closure |
| --- | --- | --- |
| Subscription and model freedom | No required tool subscriptions; open-source self-hostable core; local or hosted internal model endpoints | Verify selected releases/licenses, resource needs and explicit inference budgets |
| Complementary context tools | Later optional Graphify CLI and Beads evaluations, outside the core delivery path; neither replaces Serena or implies adoption | Matched task results, freshness/ownership tests and acceptable operations cost |
| Knowledge reviewer | Separate scoped proposal-only reviewer, designed now; live activation deferred | Evidence/revision checks, false-link/supersession evaluation and separately authorized resources |
| Research-first workflow | Compare existing capabilities/community solutions; follow supported framework conventions before bespoke design | Version-specific evidence and proportionate reuse/deviation examples |
| Knowledge engine | Evaluate Basic Memory reuse before custom implementation; adoption unselected | Resolve source preservation, auth/scope, revision consistency and inference behavior; see fit-gap report |
| Shared guidance | Ponytail core/review selected by Alex; thin context/continuity extensions; repository policy stays local | Validate pinned delivery, explicit adaptations and three-client portability; no duplicate coding/review skills |
| Scope and budget | Approved public documents/public-safe queries; $5 total embedding pilot; Alex-only access | Verify outbound policy and spending controls; no private ingestion or worker execution |
| Repository | Fresh unset-sh/undercar; legacy agent-kit retained until migration | Preserve provenance, consumer files and rollback |
| Initial adoption | Local guidance first (stage 0), then text-only milestones 1 → 2 → 4 → 5; semantic upgrade optional | Core authentication, source, citation, recovery and client gates pass; telemetry exports separately gated |
| Workflow routing | One explicit trigger table, progressive links and a pinned local fallback | Mixed-task correctness and actual guidance/tool context measured in all three clients |
| Langfuse hosting | Free and self-hosted, selected by Alex | No paid feature dependency |
| Trace deletion timing | Eligible after 30 days; verified active-service deletion within the next 24 hours, selected by Alex | Installed API cleanup fixture proves the deadline; backup expiry separate |
| Embeddings | BGE-M3 dense 1,024 baseline; Qwen comparison with verified dimensions/instructions | Provider contract probes and held-out evaluation within $5; no model winner assumed |
| Client setup | Serena tools per worktree, project-local OpenSpec core | Pinned generator and connection fixtures for each actual client |
| Database search | Literal lookup + full text, then exact vectors; HNSW deferred | Corpus measurements set latency/recall targets |
| Runtime versions | Supported release pins after waiting policy | Compatibility evidence before installing; no need to freeze moving versions during design |
| Authentication | Private HTTPS over LAN/Tailscale; separate revocable client credentials, selected by Alex | Prove transport, TLS, storage, scope denial and revocation for all three clients |
| Backups | Existing 7 daily / 4 weekly / 3 monthly policy, selected by Alex; cleanup before restored access | Verify disk inclusion, prune/GC and isolated restore; no hard age guarantee |
| Deployment | pve-03 remains proposed; Langfuse separately sized | Reservation, private ingress wiring, backup/restore and explicit deployment authorization |

Still to decide before the affected implementation step:

- Exact embedding models/provider routes after current availability and data-handling review; ongoing spend cap after the pilot.
- Capacity reservation, private deployment source/path, exact ingress wiring and credential delivery, VM identity/network, and recovery objectives. Authentication direction and backup retention are selected; their operational validation remains required. pve-03 is a recommendation, not an allocation.
- Separate authorization to restart and verify existing Langfuse for experiments; it was stopped during inspection.

These do not prevent reviewing the architecture or preparing a bounded pilot plan. The builder may choose ordinary module layout, chunk sizes, polling interval, query limits, and service packaging, documenting the choices and validating them against existing conventions.

Proposed sequence after design approval, detailed in the implementation plan:

0. Establish local rules and skills: short contract, pinned Ponytail and selected practices, local routing/references and thin client entrypoints. Trial them on authorized work before building services.
1. Prove the connection: reviewed public corpus, minimal MCP endpoint, and actual transport/authentication smoke tests in all three clients.
2. Build reliable text retrieval: introduce the disposable PostgreSQL/pgvector fixture with ingestion, atomic snapshots, citations, and baseline evaluation.
3. Optional measured semantic upgrade: embeddings, applicable budget/recovery controls and hybrid comparisons against the text baseline. Local reports suffice; Langfuse exports require their own verified cleanup/integration gates.
4. Package the working setup: managed adapters, OpenSpec/Serena integration, portable Compose modules, and tested migration/enforcement checks. Full framework profiles are deferred until needed.
5. Prepare deployment: private infrastructure plan, backup/restore validation, and separate authorization before live rollout.

Stage 0 establishes the local working method used to build Undercar; milestones 1 → 2 → 4 → 5 then form the text-only service adoption path. Milestone 3 may follow later; do not implement embedding accounting or telemetry cleanup merely to ship a service that uses neither. Authentication, source eligibility, citations, recovery and client acceptance remain required. Graphify, Beads and knowledge-reviewer comparisons are later optional work, outside this path.

The plan proposes explicit snapshot expiry, deletion/cache handling, and a paid-call reconciliation gate after restoring budget state. These are implementation details for review; no running behavior changes in this PR.

Keep current working setups until replacements pass their checks. No bulk tool removal, service shutdown, repository rename, or organization-map ownership change belongs to this design-only PR.

## Sources and evidence

Product capabilities were consulted during the design discussion on 2026-12-16–17; these are upstream references, not proof of compatibility with installed pins. Local setup records describe past verification, not current service health. Confirm exact releases during implementation planning.

- [Serena](https://github.com/oraios/serena): symbol-aware code navigation.
- [OpenSpec supported clients](https://github.com/Fission-AI/OpenSpec/blob/main/docs-lab/reference/supported-tools.md) and [spec-driven workflow](https://github.com/Fission-AI/OpenSpec/blob/main/docs-lab/reference/schemas/spec-driven/index.md).
- [pgvector hybrid search](https://github.com/pgvector/pgvector#hybrid-search).
- [OpenRouter embedding catalog](https://openrouter.ai/collections/embedding-models): API/model discovery; prices and availability require rechecking.
- [NVIDIA access FAQ](https://docs.api.nvidia.com/nim/docs/product): development/prototyping access distinctions.
- [Langfuse datasets](https://langfuse.com/docs/evaluation/experiments/datasets) and [masking](https://langfuse.com/docs/observability/features/masking).
- [Existing architecture principles](https://github.com/unset-sh/agent-kit/blob/1bfdc5db5d9f016b7722f8c3acf327d7e972feb3/skills/org-principles/architecture-instructions.md).
- [Current kit policy](https://github.com/unset-sh/agent-kit/blob/1bfdc5db5d9f016b7722f8c3acf327d7e972feb3/CLAUDE.md): text-only distribution and existing ownership boundaries, which this proposal does not yet change.
