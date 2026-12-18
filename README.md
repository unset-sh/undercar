# Undercar

Local guidance for coding agents, with shared context and tools planned later.

Start at [AGENTS.md](AGENTS.md). The [working contract](guidance/contract.md) defines shared boundaries; the [router](guidance/router.md) selects Ponytail and on-demand guidance. Only Investigation and Resume/handoff are custom skills.

This is a local-only bundle: no services, database, MCP endpoint, hooks, installers or package dependencies. Claude has a thin [entrypoint](CLAUDE.md); other clients should read AGENTS.md through their supported repository-instruction mechanism. Actual discovery and behavior have not yet been verified across Codex, Claude Code and Cursor. No global client settings are changed.

The broader design remains in [agent-kit](https://github.com/unset-sh/agent-kit/tree/d18c8cf45dd122f83855e42ad445b9fff1a57a30/docs/superpowers), with local-first/bootstrap refinements in [PR #63](https://github.com/unset-sh/agent-kit/pull/63). This commit does not migrate those documents or authorize services.

Ponytail is vendored at a fixed revision with its MIT notice; see [provenance](vendor/ponytail/PROVENANCE.md). A repository-wide licence has not yet been selected. Third-party files retain their own licence.
