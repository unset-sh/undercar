---
id: 01a2cd60-5022-7366-8d27-b94369ccacdf
code: UN-04-02-01-010-011
title: "Where are the files that a person writes for themselves?"
status: current
by: [owner, agent]
files: [src/personal.rs, src/guides.rs]
checked_by: [src/personal.rs, tests/work.rs]
---

# Where are the files that a person writes for themselves?

All in `~/.config/undercar/`, or below `XDG_CONFIG_HOME`: `work.yaml`, `environment.yaml`, `github.yaml`, `guides/` and `skills/`. The owner asked for one place to edit on 31 December 2026. What Undercar writes for itself, such as logs and the list of connections, stays in `~/.local/share/undercar`, because nobody edits it.

**Example:** a person wrote `work.yaml` when it still belonged in `~/.local/share/undercar`. The next command or hook that needs it moves it, with its permissions, and reads it in the new place.

- **It never replaces a file.** It makes a hard link and then removes the old name, because a rename would overwrite a file that another process has just made.
- **It reads the file where it is** if that is a link, if the new folder can't be written, as in a client's sandbox, or is on another file system, or if that folder is in a Git repository. Many people share `~/.config` through Git, and the list of machines is private.
- **It moves nothing while `XDG_CONFIG_HOME` names another folder,** and still finds the file in the other places. One call with that variable would otherwise take the file away from every program without it, such as a desktop app.
- **Two different files are an error** that names both, and the hook tells the agent. An editor that still had the old file open can write it again, and a limit in the file that nobody reads would be lost without a word. Meanwhile `undercar save` refuses, as with any list of machines that can't be read.
- **A place that can't be checked is an error too,** and never counts as empty. Otherwise `undercar save` would let an address through that is on the list.
- **With `UNDERCAR_HOME` the three YAML files stay in that folder,** as before. Tests and trials set it, and they must neither read nor move what the person really uses. Guides and skills follow `XDG_CONFIG_HOME` alone.

**Not this:** `.undercar.toml` and `undercar/` hold what a repository says to everyone who works in it.
