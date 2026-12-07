#!/usr/bin/env bash
# Runs every live check on one engine and prints the end-to-end flow table (plan v5 section 8).
# Usage: check-engine.sh <ENGINE_DIR>, on macOS; ENGINE_DIR holds `Chromium Framework.framework`.
# It runs each `live*` test target of ria-engine-sys, ria-host-mac and ria-app, collects their
# `flow=F<n> pass|fail` lines, and prints one row for each of F1 to F14: pass, fail or absent.
# live_windows prints no flow line; its exit status is row F5. Exit 1 when a row is `fail`.
set -uo pipefail

[ $# -eq 1 ] || { echo "usage: $0 <ENGINE_DIR>" >&2; exit 2; }
engine=$(cd "$1" && pwd) || exit 2
framework="$engine/Chromium Framework.framework"
[ -d "$framework" ] || { echo "no Chromium Framework.framework in $engine" >&2; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
logs=$(mktemp -d "${TMPDIR:-/tmp}/ria-check-engine.XXXXXX")
flows="$logs/flows"
: > "$flows"
# Flow F11 needs the content blocker; prepare uBlock Origin as `bundle-mac.sh` does, when the ardia scripts exist.
ubo="$root/../ardia/packages/ardiacore/scripts/ubo.sh"
if [ -z "${RIA_UBLOCK_DIR:-}" ] && [ -x "$ubo" ] && "$ubo" > "$logs/ubo.log" 2>&1; then
  export RIA_UBLOCK_DIR="${ubo%/scripts/ubo.sh}/vendor/ubo/ext"
fi
echo "ublock ${RIA_UBLOCK_DIR:-none}"

for crate in ria-engine-sys ria-host-mac ria-app; do
  # The `name = "live..."` lines of the crate's [[test]] tables.
  for target in $(sed -n 's/^name = "\(live[a-z_]*\)"$/\1/p' "$root/crates/$crate/Cargo.toml"); do
    log="$logs/$crate-$target.log"
    echo "run $crate --test $target" >&2
    (cd "$root" && ENGINE_DIR="$engine" blaze test -p "$crate" --test "$target") > "$log" 2>&1
    status=$?
    echo "target $crate/$target exit $status (log $log)"
    grep -E '^flow=F[0-9]+ (pass|fail)$' "$log" >> "$flows"
    if [ "$crate/$target" = ria-host-mac/live_windows ]; then
      [ "$status" -eq 0 ] && echo "flow=F5 pass" >> "$flows" || echo "flow=F5 fail" >> "$flows"
    fi
  done
done

version=$(/usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" "$framework/Resources/Info.plist" 2>/dev/null)
echo "engine $engine"
echo "chromium ${version:-unknown}"
failed=0
for n in $(seq 1 14); do
  # A flow fails when any check of it failed, and passes only when one passed.
  if grep -qx "flow=F$n fail" "$flows"; then
    row=fail
    failed=1
  elif grep -qx "flow=F$n pass" "$flows"; then
    row=pass
  else
    row=absent
  fi
  printf 'F%-2s %s\n' "$n" "$row"
done
exit "$failed"
