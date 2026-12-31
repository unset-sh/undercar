---
id: 01a2cd6d-a178-735d-8b10-bf0015fe46fd
code: UN-04-02-01-430-004
title: "Does a private file stay in force while it moves, is doubled or can't be read? Try five moments"
status: current
by: agent
files: ["src/personal.rs"]
---

# Does a private file stay in force while it moves, is doubled or can't be read? Try five moments

Not by itself. The files hold limits for agents and addresses that no shared text may contain, so "there is no file" is the dangerous wrong answer. All tests of the move passed, and a fresh review then brought it about in several ways. Try these when you change where such a file is or how it is found:

- **The folder can't be read,** as in a client's sandbox. Take its permissions away and run without root's override. `undercar mark` with an address from the list must refuse.
- **Two different files exist,** because an editor wrote the old one again. Look at what the hook says, not only at the command.
- **One program has another `XDG_CONFIG_HOME`,** for a single call or always. The others must still find the file afterwards.
- **It moves between finding and reading it.** Start a dozen calls at once in fresh home folders, half of them with that variable, a hundred times. A single run almost never shows it.
- **The folder belongs to a Git repository,** as with shared settings. A new or moved private file would be committed by mistake.
