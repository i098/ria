#!/usr/bin/env bash
# Builds Ria's engine (the Ardia recipe at Helium 0.22.2, unchanged) on this Mac.
# Usage: engine/helium/build.sh            run every step that has not finished
#        ENGINE_BUILD_ROOT=<dir> ...       build somewhere else (default ~/ria-engine-build)
# Needs the `ardia` submodule (git submodule update --init), git and python3. Takes hours and ~50 GB of disk.
# Output: $AC_CHROMIUM_BUILD/chromium_git/chromium/src/out/Release_GN_arm64, the ENGINE_DIR of the live tests.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
ardia=$(cd "$here/../../ardia" && pwd)
[[ -f "$ardia/engine/patches/series" ]] || { echo "build.sh: run: git submodule update --init ardia" >&2; exit 64; }
[[ "$(uname -s)" == Darwin ]] || { echo "build.sh: the engine builds on a Mac only" >&2; exit 64; }

export AC_CHROMIUM_BUILD="${ENGINE_BUILD_ROOT:-$HOME/ria-engine-build}"
cb=$AC_CHROMIUM_BUILD
steps=$ardia/engine/patches/build
mkdir -p "$cb/logs"
export CHROMIUM_SRC=$cb/chromium_git/chromium/src

# 01-sync.sh calls GNU `timeout`, which macOS lacks: add a stand-in that only kills on expiry.
if ! command -v timeout >/dev/null; then
  mkdir -p "$cb/shim"
  printf '#!/bin/sh\nsecs=$1; shift\nexec perl -e '"'"'alarm shift; exec @ARGV'"'"' "$secs" "$@"\n' > "$cb/shim/timeout"
  chmod +x "$cb/shim/timeout"
  export PATH="$cb/shim:$PATH"
fi

clone_at() { # url commit dir
  [[ -d "$3/.git" ]] || git clone --quiet "$1" "$3"
  git -C "$3" fetch --quiet origin "$2" 2>/dev/null || true
  git -C "$3" -c advice.detachedHead=false checkout --quiet "$2"
}
pin() { awk -v s="[$1]" -v k="$2" '$0 == s { on = 1; next } /^\[/ { on = 0 } on && $1 == k { print $3 }' "$steps/helium-pins.ini"; }

clone_at https://chromium.googlesource.com/chromium/tools/depot_tools.git origin/main "$cb/depot_tools"
# gn needs depot_tools' own Python; its luci-auth warning is harmless.
[[ -f "$cb/depot_tools/python3_bin_reldir.txt" ]] || "$cb/depot_tools/ensure_bootstrap" >/dev/null 2>&1 || true
for r in helium-chromium:helium helium-macos:helium-macos; do
  clone_at "$(pin "${r%%:*}" url)" "$(pin "${r%%:*}" commit)" "$cb/${r##*:}"
done

step() { # name command...   (a finished step is recorded in $cb/.ria-steps and skipped on a rerun)
  local name=$1
  shift
  if grep -qx "$name" "$cb/.ria-steps" 2>/dev/null; then echo "build.sh: $name already done" >&2; return; fi
  echo "build.sh: $name" >&2
  "$ardia/scripts/agent/locked" chromium --as ria -- "$@"
  echo "$name" >> "$cb/.ria-steps"
}

step 01-sync "$steps/01-sync.sh" --apply
step 03-helium python3 "$steps/03-helium.py" --apply --work "$cb/work" \
  --domsub-cache "$cb/domsubcache.tar.gz" --report "$cb/logs/helium-patches.tsv"
step 04-series "$steps/04-series.sh" --apply
step 02-gn-args "$steps/02-gn-args.sh" --apply

# engine-build caps the job count by memory and CPU itself; `nice` keeps other work on this Mac responsive.
nice -n 19 "$ardia/scripts/agent/engine-build" --as ria
echo "build.sh: ENGINE_DIR=$CHROMIUM_SRC/out/Release_GN_arm64" >&2
