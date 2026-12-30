---
id: 01a2a721-c772-76d8-9f99-18b9f42fc78d
code: UN-04-01-01-010-008
title: "How do agents learn which secrets a project has?"
status: current
by: [owner, agent]
files: [src/secrets.rs, README.md]
checked_by: [tests/hook.rs]
tags: [security]
---

# How do agents learn which secrets a project has?

From `secretspec.toml` in the repository, which lists the names and never needs a value. [SecretSpec](https://github.com/cachix/secretspec) gives a command the values from a keychain or password manager. The owner asked for "some kind of lockfile for secrets" that agents can reuse, and agreed to SecretSpec, on 24 December 2026. An agent chose the rest.

**Example:** the file names `PAY_KEY`. With its first task, an agent hears that name once, and `secretspec run --reason "WHY" -- COMMAND`. Later would be too late, because it would have searched `.env` files by then. It never needs to see the key.

- **[The hook](../../src/secrets.rs) passes on names only.** It takes the file in the agent's folder or the nearest one above, as SecretSpec does, and names other folders that have one.
- **A new file is read from the disk,** because everything else keeps back new files with such a name. `search` and `read` still do, or a default value in it could be shown.
- **A name that SecretSpec would not accept is only counted.** It comes from the repository and could carry an instruction.
- **What is unknown is said:** a file that Git ignores, a link, invalid TOML, names under `extends`, or no program `secretspec`.
- **Undercar never starts SecretSpec** and has no store of its own, so it holds no value that it could lose.

**It prevents accidents and not intent.** SecretSpec 0.22.0 was tried on Linux with invented secrets. Whole values were hidden in the output of a command. A key in base64, a part cut out of an address and one written to a file came through, and `secretspec get` prints a value to any program of the same person. So a key for production needs a store that asks the person each time. Nobody has tried it on a Mac or with Codex yet.

**Compared on 24 December 2026, only by their documentation:** `fnox` keeps references or encrypted values in its file and can also run a command. `varlock` describes variables in `.env.schema` and has an output format that prints values. SOPS only stores, and SecretSpec can use it. SecretSpec was chosen because its file has only names, it works with many stores, and it asks agents for a reason and records it.
