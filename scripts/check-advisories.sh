#!/usr/bin/env bash
# Prints the published advisories (OSV, which carries RustSec) and the yanked versions of a Cargo.lock.
# Needs the network, so `dev.sh check` does not run it.
set -euo pipefail

lock=${1:-$(dirname "$0")/../Cargo.lock}
packages=$(awk '/^name = /{name=$3} /^version = /{version=$3} /^source = "registry/{print name, version}' "$lock" |
    tr -d '"' | LC_ALL=C sort)

advisories=$(jq -Rn '{queries: [inputs | split(" ") | {version: .[1], package: {name: .[0], ecosystem: "crates.io"}}]}' <<<"$packages" |
    curl -sSf --data @- https://api.osv.dev/v1/querybatch |
    jq -r '[.results[].vulns // [] | .[].id] | unique[] | "https://api.osv.dev/v1/vulns/\(.)"' |
    xargs -r curl -sSf |
    jq -r '.affected[0] as $of | "\($of.package.name) \(.id) \($of.database_specific.informational // "vulnerability"): \(.summary)"' |
    LC_ALL=C sort)

yanked=$(cut -d' ' -f1 <<<"$packages" | uniq | awk '{
        path = length($0) < 3 ? length($0) : length($0) == 3 ? "3/" substr($0, 1, 1) : substr($0, 1, 2) "/" substr($0, 3, 2)
        print "url = https://index.crates.io/" tolower(path "/" $0)
    }' |
    curl -sSfK - | jq -r 'select(.yanked) | "\(.name) \(.vers)"' | LC_ALL=C sort | comm -12 - <(echo "$packages") | sed 's/$/ yanked/')

found=$(printf '%s\n' "$advisories" "$yanked" | sed '/^$/d')
printf '%s\n' "$found"
! grep -qvE '^$| unmaintained: ' <<<"$found"
