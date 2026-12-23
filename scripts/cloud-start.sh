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

build() {
    # The log names this commit, so that sessions of different versions can be compared.
    UNDERCAR_COMMIT=$(git rev-parse --short=10 HEAD) cargo build --locked || return
    # A copy, because a later build could leave the original broken for a while.
    cp target/debug/undercar "$folder/.undercar-new" && mv "$folder/.undercar-new" "$folder/undercar" || return
    # Agrees to share this container's logs where .undercar.toml says. Its disk is deleted later.
    undercar sync logs --yes
}
build >"$log" 2>&1 </dev/null &
