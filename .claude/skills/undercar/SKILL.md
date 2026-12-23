---
name: undercar
description: Turns on this repository's notes, so that the rules and decisions about a file appear when you open it. Load it before you first look at a file of this repository in a cloud thread of a Claude project, and again after the session was restarted.
allowed-tools: Bash(sh "${CLAUDE_SKILL_DIR}/../../../scripts/cloud-start.sh")
hooks:
  UserPromptSubmit:
    - hooks:
        - type: command
          command: sh "$CLAUDE_PLUGIN_ROOT/hook.sh"
          timeout: 20
  PreToolUse:
    - matcher: "^(Read|Edit|Write|NotebookEdit|Bash)$|^mcp__serena__"
      hooks:
        - type: command
          command: sh "$CLAUDE_PLUGIN_ROOT/hook.sh"
          timeout: 20
  SessionStart:
    - matcher: "^compact$"
      hooks:
        - type: command
          command: sh "$CLAUDE_PLUGIN_ROOT/hook.sh"
          timeout: 20
  Stop:
    - hooks:
        - type: command
          command: sh "$CLAUDE_PLUGIN_ROOT/hook.sh"
          timeout: 150
---

!`sh "${CLAUDE_SKILL_DIR}/../../../scripts/cloud-start.sh"`

The notes of this repository are on. The rules, decisions and planned work about a file now appear when you open it, each once.

- Your first task came before this. If it names a note or a file, run `undercar read CODE` or `undercar links PATH` for it.
- A helper that you start is shown nothing, even if it loads this skill. Tell it to run `undercar links PATH` before it changes a file.

If `undercar` is not installed yet, it is being built in the background. Until `command -v undercar` finds it, nothing appears, which can take a few minutes. Do other work first, or wait before you change a file.
