#!/bin/sh
# Runs Undercar's hook where the client ignores .claude/settings.json, as in a cloud thread of a
# Claude project. Its client works in the folder above, so this names the checkout.
root=$(cd "$(dirname "$0")/../../.." && pwd -P) || exit 0
# A session that was started in this checkout runs the hook from .claude/settings.json.
[ "$(cd "$CLAUDE_PROJECT_DIR" && git rev-parse --show-toplevel 2>/dev/null)" = "$root" ] && exit 0
command -v undercar >/dev/null || exit 0
# An older undercar refuses the argument with status 2, which would block the agent's call.
undercar hook "$root" || exit 1
