# RES · What solutions already exist?

Use the [shared header](README.md#shared-header) with `kind: research`.

## Options

Compare existing projects or approaches against the same criteria. Cite each material claim by header source ID.

## Tradeoffs and gaps

State limitations, versions and unresolved questions. Link measured EVAL results. Leave adoption to a decision record.

## Example

Research requires at least one inspected source in YAML. This illustrative ID is local to the example.

```markdown
---
id: RES-001
kind: research
title: How can a missing installer blob be obtained?
status: proposed
scope: unset-sh/undercar
tags: [git, local-installation]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/blob/599d73c91c71717d3ef46d727ea3fe8adc607425/scripts/install-bundle.ts#L13-L21"
    revision: "599d73c91c71717d3ef46d727ea3fe8adc607425"
  - id: S2
    url: "https://github.com/unset-sh/undercar/blob/599d73c91c71717d3ef46d727ea3fe8adc607425/docs/local-installation.md#L11"
    revision: "599d73c91c71717d3ef46d727ea3fe8adc607425"
---

## Options

Prepare a complete local checkout separately before retrying [S2].
Fetching on demand during installation is unavailable at this revision.
Every installer Git read disables lazy fetching [S1].

## Tradeoffs and gaps

Separate preparation keeps fetching outside the installer [S1, S2].
This source review did not measure preparation time or test recovery.
```
