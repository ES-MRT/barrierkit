#!/usr/bin/env sh
set -eu

script_dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)

require_devshell() {
    [ "$(uname -s)" = Darwin ] || [ "${BARRIERKIT_DEV_SHELL:-}" = "1" ] ||
        fail 2 "not inside the dev shell; run 'nix develop' first"
}

require() {
    command -v "$1" >/dev/null 2>&1 || fail 2 "'$1' not found"
}

fail() {
    _code=$1
    shift
    printf 'dev.sh: %s\n' "$*" >&2
    exit "$_code"
}

help() {
    cat <<'EOF'
Usage: ./dev.sh <command>

Commands:
  check                   run fmt, clippy and kit-specific checks
  macos-smoke [recipe...] open each recipe as a macOS app and check its window (macOS only)
  help                    show this message

All commands require 'nix develop', except on macOS: there they use the
user's Rust toolchain with rustfmt and clippy (docs/barrierkit/18-platform.md).
EOF
}

check() {
    require_devshell
    require cargo
    require cargo-fmt
    require cargo-clippy
    require jq
    features=bk/charts,bk/color-picker,bk/shell,bk/tracy,bk/testing,bk/mockup,simple/thumbnailing,simple/sound,simple/launch,simple/recents,simple/disks
    cargo fmt --all -- --check
    if command -v shellcheck >/dev/null 2>&1; then
        shellcheck -x "$script_dir/dev.sh" "$script_dir"/scripts/*.sh
    else
        printf 'dev.sh: shellcheck not found; the shell scripts are not linted\n' >&2
    fi
    "$script_dir/scripts/check-design-tokens.sh"
    "$script_dir/scripts/check-client-only-deps.sh"
    "$script_dir/scripts/check-platform-cfg.sh"
    "$script_dir/scripts/check-links.sh"
    "$script_dir/scripts/check-recipes.sh"
    "$script_dir/scripts/tengen-css.sh" | diff -u "$script_dir/docs/barrierkit/tengen.css" -
    cargo clippy --locked -p bk --lib -- -D warnings
    cargo clippy --locked -p bk --lib --no-default-features -- -D warnings
    cargo clippy --locked --workspace --lib --examples --tests --features "$features" -- -D warnings
    cargo clippy --locked -p ctdesign -p ctappearance -p limitless --lib -- -D warnings
    cargo clippy --locked -p simple --lib --tests --features pdf -- -D warnings
    cargo clippy --locked -p simple --lib --tests --features text -- -D warnings
    cargo clippy --locked -p simple --lib --tests --features mime -- -D warnings
    cargo clippy --locked -p simple --lib --tests --features launch -- -D warnings
    cargo clippy --locked -p simple --lib --tests --features recents -- -D warnings
    cargo clippy --locked -p simple --lib --tests --features disks -- -D warnings
    "$script_dir/scripts/check-render-loop.sh"
    cargo test --locked --workspace --lib --features "$features"
}

case "${1:-}" in
    check)
        check
        ;;
    macos-smoke)
        shift
        "$script_dir/scripts/macos-smoke.sh" "$@"
        ;;
    help|--help|-h|'')
        help
        ;;
    *)
        fail 1 "unknown command: $1"
        ;;
esac
