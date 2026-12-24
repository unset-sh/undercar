---
id: 01a2a689-2879-757e-9356-1005b38aa6d6
code: UN-00-06-00-520-006
title: "Which own code do Rust packages replace, and where was no package better?"
status: current
by: agent
files: [Cargo.toml, src/shell.rs, src/setup.rs, src/hook.rs, src/branch.rs]
checked_by: [src/shell.rs, src/named.rs, src/links.rs]
sources:
  - {id: S1, url: "https://docs.rs/tree-sitter-bash/0.25.1", read: 2026-12-24, version: 0.25.1}
  - {id: S2, url: "https://docs.rs/brush-parser/0.5.0", read: 2026-12-24, version: 0.5.0}
  - {id: S3, url: "https://docs.rs/jsonc-parser/0.34.2", read: 2026-12-24, version: 0.34.2}
---

# Which own code do Rust packages replace, and where was no package better?

Packages escape addresses, remove the codes of a terminal and send signals, because each was already built for another package and does it more completely. For shell commands, client settings and secrets, the tried or considered packages were worse here. The owner asked on 24 December 2026 to keep looking for packages before writing code. An agent chose which.

| Task | Package |
| --- | --- |
| Escapes in addresses | `percent-encoding` |
| Colors and links in the output of a program | `anstream`. A sequence that never ends hides the rest of a text, so each line is read alone |
| Stopping a program and what it started | `rustix`, on Unix |

**Instead of:**

- **tree-sitter-bash for shell commands** [S1]: it ends a text after `<<E` at the first line that only begins with `E`, such as `Err(...)`, and takes the rest for commands. This happened in 1 of 235 commands of earlier sessions. 200 KB of `<<` took 36 seconds.
- **brush-parser for shell commands** [S2]: it read all 235, but 26 open brackets took 1.2 seconds and 20 took 0.02, so each one more nearly doubles it. 3,000 nested ones crashed it, and it has no time limit. The hook reads every command, so it must never hang. It also adds 13 packages. yash-syntax is under the GPL.
- **jsonc-parser for the settings of clients** [S3]: it changes the layout of a file written in one line, and `undercar remove` could not bring it back. It also writes each hook over about 13 lines.
- **A package that finds secrets:** none was tried. The large ones bring hundreds of rules and their own search engine for a check of 30 lines.

`commands` in [shell.rs](../../src/shell.rs) is therefore our own, and the only place that splits a shell text for guides and runbooks. `walk` in [hook.rs](../../src/hook.rs) stays apart, because it also follows the folder that the shell is in. A command after a `case` pattern inside `$(...)` is not seen as one of its own.

**Change it when:** tree-sitter-bash compares the whole last line, or `walk` needs more of the shell's grammar.
