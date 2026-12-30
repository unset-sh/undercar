#!/bin/sh
# Gives an agent in a cloud container `undercar`, so that the hook works.
# It downloads the program that .github/workflows/program.yml built from `main`, before the agent
# begins. If that fails, it builds this checkout in the background, and until then the hook does
# nothing. On a person's machine this script does nothing.
[ "$CLAUDE_CODE_REMOTE" = true ] || exit 0
cd "$(dirname "$0")/.." || exit 0
command -v undercar >/dev/null && exit 0
cargo=$(command -v cargo) || exit 0
folder=$(dirname "$cargo")
log=${TMPDIR:-/tmp}/undercar-cloud-start.log
program=${UNDERCAR_PROGRAM:-https://github.com/unset-sh/undercar/releases/download/program/undercar-linux-x64.tar.gz}

# The log names this commit, so that sessions of different versions can be compared.
UNDERCAR_COMMIT=$(git rev-parse --short=10 HEAD)
export UNDERCAR_COMMIT

# A copy, because a later build could leave the original broken for a while. It has to run here
# before it counts, because it can come from another machine.
place() {
    cp "$1/undercar" "$folder/.undercar-new" && "$folder/.undercar-new" --version &&
        mv "$folder/.undercar-new" "$folder/undercar"
}

# Leaves the commit of the downloaded program in $ready. The agent waits for this, so it gets one
# try and 10 seconds. It normally takes a few.
download() {
    [ "$(uname -sm)" = "Linux x86_64" ] || return
    new=$(mktemp -d) || return
    curl -fsSL --max-time 10 -o "$new/program.tar.gz" "$program" &&
        tar -xzf "$new/program.tar.gz" -C "$new" && place "$new" && ready=$(cat "$new/commit")
    rm -rf "$new"
}

build() {
    # Also after a download, because the agent's own first build and tests then take seconds.
    # It can fail then, because the agent may already be changing the code.
    if [ -n "$ready" ]; then
        nice cargo build --locked
    else
        cargo build --locked && place target/debug || return
    fi
    # A cloud clone can lack the older commits, which some tests and the log's outcomes need.
    [ "$(git rev-parse --is-shallow-repository)" = true ] && git fetch --quiet --unshallow
    [ "$ready" = "$UNDERCAR_COMMIT" ] && return
    # This one answers about 6 times faster but takes minutes to build, so the agent goes first.
    # It builds a copy, because the agent may be changing the code by then. The folder is its own
    # too, or Cargo would take this program for a build of the agent's changes.
    copy=$(mktemp -d) && git archive "$UNDERCAR_COMMIT" | tar -x -C "$copy" || return
    CARGO_TARGET_DIR="$copy/target" nice cargo build --release --locked --manifest-path "$copy/Cargo.toml" &&
        place "$copy/target/release"
    rm -rf "$copy"
}

ready=
download >"$log" 2>&1 </dev/null
build >>"$log" 2>&1 </dev/null &
# What a start hook prints reaches the agent.
if [ -n "$ready" ]; then
    echo "Undercar is ready, even if another message says that it is missing. The rules of this repository appear by themselves."
else
    echo "Undercar is being built for this session, which takes about two minutes. Until \`command -v undercar\` finds it, the rules of this repository do not appear by themselves. Wait for it before you change a file, and do not install it yourself, even if another message says that it is missing. If it is not there after five minutes, read $log and do what AGENTS.md says about a missing undercar/ folder."
fi
