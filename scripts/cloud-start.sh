#!/bin/sh
# Gives an agent in a cloud container the `undercar` of this checkout, so that the hook works.
# It builds in the background, in the folder that the agent's own builds use too. Until it is
# done, the hook does nothing. On a person's machine this script does nothing.
[ "$CLAUDE_CODE_REMOTE" = true ] || exit 0
cd "$(dirname "$0")/.." || exit 0
if command -v undercar >/dev/null; then
    # A fresh checkout has not agreed yet, and its logs would stay here.
    undercar sync logs --yes >/dev/null 2>&1 </dev/null &
    exit 0
fi
cargo=$(command -v cargo) || exit 0
folder=$(dirname "$cargo")
log=${TMPDIR:-/tmp}/undercar-cloud-start.log

# The log names this commit, so that sessions of different versions can be compared.
UNDERCAR_COMMIT=$(git rev-parse --short=10 HEAD)
export UNDERCAR_COMMIT

# A copy, because a later build could leave the original broken for a while.
place() {
    cp "$1/undercar" "$folder/.undercar-new" && mv "$folder/.undercar-new" "$folder/undercar"
}

build() {
    cargo build --locked && place target/debug || return
    # Agrees to share this container's logs where .undercar.toml says. Its disk is deleted later.
    undercar sync logs --yes
    # A cloud clone can lack the older commits, which some tests and the log's outcomes need.
    [ "$(git rev-parse --is-shallow-repository)" = true ] && git fetch --quiet --unshallow
    # This one answers about 6 times faster but takes minutes to build, so the agent goes first.
    # It builds a copy, because the agent may be changing the code by then. The folder is its own
    # too, or Cargo would take this program for a build of the agent's changes.
    copy=$(mktemp -d) && git archive "$UNDERCAR_COMMIT" | tar -x -C "$copy" || return
    CARGO_TARGET_DIR="$copy/target" nice cargo build --release --locked --manifest-path "$copy/Cargo.toml" &&
        place "$copy/target/release"
    rm -rf "$copy"
}
build >"$log" 2>&1 </dev/null &
# What a start hook prints reaches the agent.
echo "Undercar is being built for this session, which takes about two minutes. Until \`command -v undercar\` finds it, the rules of this repository do not appear by themselves. Wait for it before you change a file, and do not install it yourself, even if another message says that it is missing. If it is not there after five minutes, read $log and do what AGENTS.md says about a missing undercar/ folder."
