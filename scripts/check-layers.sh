#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

cd "$(dirname "$0")/../crates/bk/src"

# Uses of a layer above that the kit still has: a module, then what it uses. Lines only leave this list.
allowed=$(awk '{ for (i = 2; i <= NF; i++) print $1, $i }' <<'LIST' | sort
buttons views
charts views
chrome views
compact patterns views
controls views
drag menu symbol theme
elements views
fonts menu
interaction views
modifiers views
platform accessibility buttons chrome color_panel controlled controls document
platform file_dialog font_panel gesture glass group image_well interaction
platform level main_menu menu modifiers popover popup_button rich_text scroll
platform spelling status_item style styles symbol theme titlebar views
sidebar views
styles views
text_editor font_panel views
titlebar views
traffic views
views patterns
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
        text = ""; skip = pending = 0
        module = substr(FILENAME, 3); sub(/(\.rs|\/.*)$/, "", module)
    }
    /^#\[cfg\((all\()?test/ { pending = 1; next }
    pending && /^(pub(\([a-z]+\))? )?mod [a-z0-9_]+ \{/ { skip = 1 }
    { pending = 0 }
    skip { if (/^}/) skip = 0; next }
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
