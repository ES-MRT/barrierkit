#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

cd "$(dirname "$0")/../crates/bk/src"

# Uses of a layer above that the kit still has: a module, then what it uses. Lines only leave this list.
allowed=$(awk '{ for (i = 2; i <= NF; i++) print $1, $i }' <<'LIST' | sort
drag symbol
modifiers views
platform chrome color_panel document file_dialog gesture glass group main_menu
platform menu modifiers rich_text status_item styles symbol titlebar views
text_editor font_panel
LIST
)

layers=$(awk -F'|' '
    /^\| ([0-3] · .*|App) \|/ {
        layer = $2 ~ /App/ ? "app" : substr($2, 2, 1)
        names = $3 $4
        gsub(/\([^)]*\)/, "", names)
        n = split(names, name, "`")
        for (i = 2; i <= n; i += 2) if (name[i] !~ /::/) print name[i], layer
    }' ../../../docs/barrierkit/03-layers.md | sort)

unplaced=$(diff <(cut -d' ' -f1 <<<"$layers") <(printf '%s\n' * | sed 's/\.rs$//' | grep -vx lib | sort -u) || true)
if [[ -n "$unplaced" ]]; then
    echo "check-layers: the table of docs/barrierkit/03-layers.md (<) and the modules of crates/bk/src (>) differ:" >&2
    echo "$unplaced" >&2
    exit 1
fi

# The scan below skips test files by their name, so no test may live in another one. `localize!` writes one in each app.
inline=$(grep -rlE '^ *#\[test\]' --include='*.rs' --exclude=tests.rs ../../*/src | grep -v ctappearance/src/language.rs || true)
if [[ -n "$inline" ]]; then
    echo "check-layers: move these tests to a file of their own, <module>/tests.rs (crates/AGENTS.md):" >&2
    echo "$inline" >&2
    exit 1
fi

upward=$(find . -name '*.rs' ! -name tests.rs -exec awk '
    function modules_after(path,   item, n, i) {
        if (sub(/^\{/, "", path)) {
            while (gsub(/\{[^}{]*\}/, "", path));
            sub(/\}.*/, "", path)
        } else {
            sub(/[^a-z0-9_].*/, "", path)
        }
        n = split(path, item, ",")
        for (i = 1; i <= n; i++) {
            gsub(/^[ \t]+|[^a-z0-9_ \t].*/, "", item[i])
            if (item[i] != "") print module, item[i]
        }
    }
    function scan(   path, n, i) {
        n = split(text, path, "crate::")
        for (i = 2; i <= n; i++) modules_after(path[i])
    }
    FNR == 1 {
        scan()
        text = ""
        module = substr(FILENAME, 3); sub(/(\.rs|\/.*)$/, "", module)
    }
    { sub(/\/\/.*/, ""); text = text " " $0 }
    END { scan() }' {} + |
    awk 'NR == FNR { layer[$1] = $2; next }
        layer[$1] ~ /^[0-3]$/ && layer[$2] ~ /^[0-3]$/ && layer[$2] > layer[$1]' <(echo "$layers") - | sort -u)

new=$(comm -13 <(echo "$allowed") <(echo "$upward"))
gone=$(comm -23 <(echo "$allowed") <(echo "$upward"))
if [[ -n "$new" ]]; then
    echo "check-layers: a module uses a layer above its own (docs/barrierkit/03-layers.md#rules):" >&2
    echo "$new" >&2
fi
if [[ -n "$gone" ]]; then
    echo "check-layers: these uses are gone; delete them from the list in scripts/check-layers.sh:" >&2
    echo "$gone" >&2
fi
[[ -z "$new$gone" ]]
