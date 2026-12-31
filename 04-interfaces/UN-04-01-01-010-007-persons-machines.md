---
id: 01a2a6ff-8d8b-7243-86e0-04d1f515bb59
code: UN-04-01-01-010-007
title: "How do agents learn where a person's machines are?"
status: current
by: [owner, agent]
files: [src/environment.rs, src/templates/environment.txt, README.md]
checked_by: [tests/environment.rs, tests/branch.rs, tests/hook.rs]
tags: [security]
---

# How do agents learn where a person's machines are?

From one private YAML file, `~/.config/undercar/environment.yaml`, which `undercar environment` reads. No repository can say where a homelab is or what runs in which virtual machine, and none may hold it. The owner asked for the list and for a template with instructions on 24 December 2026. An agent chose the rest.

**Example:** a person writes "deploy it to the homelab". The hook says only that the list knows `homelab`, because otherwise the agent would have to guess that. The agent runs `undercar environment homelab` and sees how to get in, what to be careful with, and when someone last checked that.

- **[The template](../../src/templates/environment.txt)** explains each field. `undercar environment --new` writes it, readable only by its owner, and never replaces a file. Its examples are comments, so nobody takes them for real.
- **A key is never in it,** only where it is kept. A value that looks like a password is left out, and the answer names the field. No error shows a line of the file, although the YAML package would. The check knows common forms and not every password.
- **Nothing goes into the log,** not even that the list was asked for, because logs can be shared.
- **`undercar save` and `undercar mark` refuse** a text with an address from the list: every IP address of a private network, also one in a field that was left out, any IP address under `address` or `reach`, and host names with a dot under `address`. A name without a dot, such as `nas`, can be any word. Host names in other fields are allowed, or a provider's public page could be in no note. An address that only lies in a listed range passes. If the list cannot be read, they refuse everything, because nobody can tell then. The refusal does not say which address it was, because it can reach a log. Code, commits and pull requests do not go through this check.
- **The hook names a place once a day in each session,** and not for a folder or web address of the same name.
- **Undercar connects to nothing.** It does not know whether an entry is still true. So each one says how long ago someone checked it, and asks the agent to correct what it finds different.
- **A cloud container has no such file,** and the answer says so.

**Not this:** `undercar computer` measures the computer that an agent runs on. What a project needs to be built stands in the [build note](../00-common/UN-00-03-00-110-001-build-and-test.md).
