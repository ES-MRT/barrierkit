#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

violations=
for platform in x86_64-unknown-linux-gnu aarch64-apple-darwin; do
  metadata=$(cargo metadata --locked --offline --all-features --format-version 1 --filter-platform "$platform")
  violations+=$(jq -r '
  . as $m
  | ($m.resolve.nodes | map({(.id): [.deps[].pkg]}) | add) as $deps
  | ($m.packages | map({(.id): .name}) | add) as $name
  | def closure:
      . as $ids
      | ([$ids[], ($ids[] | $deps[.][])] | unique) as $next
      | if $next == $ids then $ids else $next | closure end;
    def reach($crate):
      [$m.packages[] | select(.name == $crate and .source == null) | .id]
      | if . == [] then error("\($crate) is not a workspace member") else . end
      | closure | map($name[.]);
  [
    (reach("bk")[] | select(. == "winit") | "bk pulls \(.)"),
    ($name[] | select(test("^(tokio|gtk|glutin|tray-icon|freya|freya-winit|laye-rs|otto-.+)$"))
      | "the workspace pulls \(.)"),
    (("ctdesign", "ctappearance", "limitless") as $crate
      | reach($crate)[] | select(startswith("freya") or contains("skia"))
      | "\($crate) pulls \(.)")
  ] | unique[]
' <<<"$metadata")
  violations+=$'\n'
done
# On its own: in the workspace limitless, for the compositor, turns on the server side of wayland-protocols.
crates=$(cargo tree --locked --offline -p bk --all-features --target x86_64-unknown-linux-gnu -e normal --prefix none -f '{p}')
if grep -q '^wayland-server ' <<<"$crates"; then violations+='bk pulls wayland-server'; fi
violations=$(sort -u <<<"$violations" | sed '/^$/d')

if [ -n "$violations" ]; then
  while IFS= read -r line; do echo "check-client-only-deps: $line"; done <<<"$violations" >&2
  exit 1
fi
