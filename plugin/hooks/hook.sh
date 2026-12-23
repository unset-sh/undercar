#!/bin/sh
# Runs Undercar's hook in a cloud thread, which starts in the folder above its repositories.
# This plugin loads in every session of its person. It runs code of the checkout, so it acts for
# Undercar's own repository only.
[ "$CLAUDE_CODE_REMOTE" = true ] || exit 0
for file in "$CLAUDE_PROJECT_DIR"/*/.undercar.toml; do
    [ -f "$file" ] || exit 0
    root=$(dirname "$file")
    case $(git -C "$root" config --get remote.origin.url) in
        */unset-sh/undercar | */unset-sh/undercar.git) ;;
        *) continue ;;
    esac
    if [ "$1" = start ]; then
        sh "$root/scripts/cloud-start.sh"
    elif command -v undercar >/dev/null; then
        # An older undercar refuses the argument with status 2, which would block the agent's call.
        undercar hook "$root" || exit 1
    fi
    exit 0
done
