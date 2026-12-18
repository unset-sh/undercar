# Undercar

Local guidance for coding agents, with shared context and tools planned later.

Start at [AGENTS.md](AGENTS.md). The [working contract](guidance/contract.md) defines shared boundaries; the [router](guidance/router.md) selects Ponytail and on-demand guidance. Only Investigation and Resume/handoff are custom skills.

This is a local-only bundle: no services, database, MCP endpoint, hooks or package dependencies. A [local bundle installer](docs/local-installation.md) can copy pinned guidance into an explicit directory; it does not configure clients or migrate repositories. Claude has a thin [entrypoint](CLAUDE.md); other clients should read AGENTS.md through their supported repository-instruction mechanism. Actual discovery and behavior have not yet been verified across Codex, Claude Code and Cursor. No global client settings are changed.

The [design](docs/design.md) and [implementation plan](docs/plan.md) describe the next stages and current progress. They were transferred from agent-kit PR #63 with pinned source/evidence links. Local guidance is merged; services and cross-client acceptance remain future work.

Ponytail is vendored at a fixed revision with its MIT notice; see [provenance](vendor/ponytail/PROVENANCE.md). A repository-wide licence has not yet been selected. Third-party files retain their own licence.
