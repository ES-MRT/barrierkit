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
  check                   run fmt, clippy, the kit-specific checks and the tests
  advisories [Cargo.lock] list the crates of a lock with a known advisory or a
                          withdrawn version (asks osv.dev and crates.io)
  macos-smoke [example...] open each example as a macOS app and check its window (macOS only)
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
    portable=bk/charts,bk/color-picker,bk/shell,bk/testing,bk/mockup,simple/thumbnailing,simple/sound,simple/launch,simple/recents,simple/disks
    features=$portable,bk/tracy
    cargo fmt --all -- --check
    # The scripts below read every platform's crates without the network.
    cargo fetch --locked
    if command -v shellcheck >/dev/null 2>&1; then
        shellcheck -x "$script_dir/dev.sh" "$script_dir"/scripts/*.sh
    else
        printf 'dev.sh: shellcheck not found; the shell scripts are not linted\n' >&2
    fi
    "$script_dir/scripts/check-design-tokens.sh"
    "$script_dir/scripts/check-client-only-deps.sh"
    "$script_dir/scripts/check-platform-cfg.sh"
    "$script_dir/scripts/check-layers.sh"
    "$script_dir/scripts/check-links.sh"
    "$script_dir/scripts/check-recipes.sh"
    "$script_dir/scripts/tengen-css.sh" | diff -u "$script_dir/docs/barrierkit/tengen.css" -
    grep -A 1 '^name = "tracy-client-sys"$' "$script_dir/Cargo.lock" | grep -q '"0.28.0"' ||
        fail 1 "tracy-client-sys left 0.28.0, the client of the flake's Tracy (docs/barrierkit/19-profiling.md)"
    cargo clippy --locked -p bk --lib -- -D warnings
    cargo clippy --locked --workspace --lib --examples --tests --features "$features" -- -D warnings
    # The compositor's side of the protocol, which no crate of the kit turns on.
    cargo clippy --locked -p limitless --lib --features client,server -- -D warnings
    for feature in pdf text mime launch recents disks; do
        cargo clippy --locked -p simple --lib --tests --features "$feature" -- -D warnings
    done
    if [ "$(uname -s)" = Darwin ]; then
        clippy_linux "$portable"
    fi
    "$script_dir/scripts/check-render-loop.sh"
    cargo test --locked --workspace --lib --test thumbnailer --features "$features"
}

# Lints the Linux code on a Mac. Nothing is linked: DOCS_RS leaves Skia out and `echo` answers for pkg-config; `tracy`
# stays out because its client is C++ and needs a cross compiler.
clippy_linux() {
    target=aarch64-unknown-linux-gnu
    if [ ! -d "$(rustc --print sysroot)/lib/rustlib/$target" ]; then
        printf 'dev.sh: the Linux code is not linted; run "rustup target add %s"\n' "$target" >&2
        return
    fi
    DOCS_RS=1 PKG_CONFIG=echo PKG_CONFIG_ALLOW_CROSS=1 cargo clippy --locked --target "$target" \
        --workspace --lib --tests --features "$1" -- -D warnings
}

case "${1:-}" in
    check)
        check
        ;;
    advisories)
        shift
        "$script_dir/scripts/check-advisories.sh" "$@"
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
