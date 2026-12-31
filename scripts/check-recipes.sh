#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

blocks=$(mktemp -d)
trap 'rm -rf "$blocks"' EXIT

extract() {
    awk -v dir="$blocks" -v doc="$1" '
        /^[[:space:]]*```rust$/ {
            n++; file = dir "/" doc "-" n ".rs"; inside = 1
            indent = $0; sub(/```rust$/, "", indent); next
        }
        /^[[:space:]]*```$/ { inside = 0; next }
        inside { if (index($0, indent) == 1) $0 = substr($0, length(indent) + 1); print > file }
    ' "$2"
}

for doc in docs/barrierkit/*.md docs/barrierkit/examples/*.md .claude/skills/barrierkit-app/*.md; do
    extract "$(basename "$doc" .md)" "$doc"
done

status=0
grep -lq 'fn main' "$blocks"/02-first-app-*.rs 2>/dev/null || {
    printf 'check-recipes: no program found in 02-first-app.md\n' >&2
    status=1
}
for block in "$blocks"/*.rs; do
    grep -q 'fn main' "$block" 2>/dev/null || continue
    programs=crates/bk/examples
    found=0
    for recipe in "$programs"/*.rs; do
        cmp -s "$block" "$recipe" && found=1 && break
    done
    if [ "$found" = 0 ]; then
        printf 'check-recipes: a program in %s is not a file of %s/\n' "$(basename "$block")" "$programs" >&2
        sed 's/^/  /' "$block" >&2
        status=1
    fi
done
# The page of controls shows functions, not whole programs: each block is in a program as it is, spaces aside.
squeeze() { tr -d '[:space:]' < "$1"; echo; }
for recipe in crates/bk/examples/*.rs; do squeeze "$recipe"; done > "$blocks/programs"
for block in "$blocks"/interactive-elements-*.rs; do
    grep -qF "$(squeeze "$block")" "$blocks/programs" && continue
    printf 'check-recipes: this code of interactive-elements.md is in no program of crates/bk/examples/\n' >&2
    sed 's/^/  /' "$block" >&2
    status=1
done
for example in crates/bk/examples/*.rs; do
    name=$(basename "$example" .rs)
    grep -q "crates/bk/examples/$name\.rs" docs/barrierkit/examples/*.md \
        && grep -q "(\.\./assets/examples/$name\.webp)" docs/barrierkit/examples/*.md \
        && [ -f "docs/barrierkit/assets/examples/$name.webp" ] && continue
    printf 'check-recipes: %s has no section with its picture in docs/barrierkit/examples/\n' "$example" >&2
    status=1
done
exit "$status"
