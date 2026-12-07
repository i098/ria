#!/usr/bin/env bash
# Builds Ria's engine on this Mac: the Ardia recipe moved to the Helium of engine/helium/pins.ini, then strips and packs it.
# Usage: engine/helium/build.sh            run every step that has not finished
#        engine/helium/build.sh --key      print the engine key and stop
#        ENGINE_BUILD_ROOT=<dir> ...       build somewhere else (default ~/ria-engine-build-<Chromium version>)
# Needs the `ardia` submodule (git submodule update --init), git and python3. Takes hours and ~100 GB of disk.
# The recipe runs from a copy at <build>/ardia: our pins are written into it and engine/helium/patches/* applied to it;
# ardia/ is never changed. Output: <build>/RiaEngine-<key>.tar.xz, the stripped framework; its SHA-256 goes in prebuilt.tsv.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
ardia=$(cd "$here/../../ardia" && pwd)
pins=$here/pins.ini
pin() { awk -v s="[$1]" -v k="$2" '$0 == s { on = 1; next } /^\[/ { on = 0 } on && $1 == k { print $3 }' "$pins"; }
chromium=$(pin chromium version)
patches=()
[[ -d "$here/patches" ]] && while IFS= read -r p; do patches+=("$p"); done < <(find "$here/patches" -type f | LC_ALL=C sort)
# The key: <Chromium version>-<first 12 hex of the SHA-256 of pins.ini and the sorted files of patches/>.
key="$chromium-$(cat "$pins" ${patches[@]+"${patches[@]}"} | shasum -a 256 | cut -c1-12)"
[[ "${1:-}" == --key ]] && { echo "$key"; exit 0; }
[[ -f "$ardia/engine/patches/series" ]] || { echo "build.sh: run: git submodule update --init ardia" >&2; exit 64; }
[[ "$(uname -s)" == Darwin ]] || { echo "build.sh: the engine builds on a Mac only" >&2; exit 64; }

export AC_CHROMIUM_BUILD="${ENGINE_BUILD_ROOT:-$HOME/ria-engine-build-$chromium}"
cb=$AC_CHROMIUM_BUILD
mkdir -p "$cb/logs"
export CHROMIUM_SRC=$cb/chromium_git/chromium/src
unset AC_REPO

# The recipe copy: each script takes its repository from its own path, so the steps run from here.
recipe=$cb/ardia
rm -rf "$recipe"
mkdir -p "$recipe/apps/browser/assets"
cp -R "$ardia/engine" "$ardia/scripts" "$recipe/"
cp -R "$ardia"/apps/browser/assets/offline-game* "$recipe/apps/browser/assets/"
steps=$recipe/engine/patches/build
cp "$pins" "$steps/helium-pins.ini"
sed -i '' -e "s/^export CHROMIUM_VERSION=.*/export CHROMIUM_VERSION=$chromium/" \
  -e "s/^export HELIUM_TAG=.*/export HELIUM_TAG=$(pin helium-chromium tag)/" \
  -e "s/^export HELIUM_MACOS_TAG=.*/export HELIUM_MACOS_TAG=$(pin helium-macos tag)/" "$steps/env.sh"
for p in ${patches[@]+"${patches[@]}"}; do
  patch -d "$recipe" -p1 --forward --batch --quiet < "$p" || { echo "build.sh: $p does not apply to the recipe" >&2; exit 1; }
done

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
  "$recipe/scripts/agent/locked" chromium --as ria -- "$@"
  echo "$name" >> "$cb/.ria-steps"
}

step 01-sync "$steps/01-sync.sh" --apply
step 03-helium python3 "$steps/03-helium.py" --apply --work "$cb/work" \
  --domsub-cache "$cb/domsubcache.tar.gz" --report "$cb/logs/helium-patches.tsv"
step 04-series "$steps/04-series.sh" --apply
step 02-gn-args "$steps/02-gn-args.sh" --apply

# engine-build caps the job count by memory and CPU itself; `nice` keeps other work on this Mac responsive.
nice -n 19 "$recipe/scripts/agent/engine-build" --as ria
out=$CHROMIUM_SRC/out/Release_GN_arm64
echo "build.sh: ENGINE_DIR=$out" >&2

# strip-engine.sh takes an app, so the framework goes in a scratch X.app first.
pack=$cb/pack
rm -rf "$pack"
mkdir -p "$pack/X.app/Contents/Frameworks"
cp -cR "$out/Chromium Framework.framework" "$pack/X.app/Contents/Frameworks/"
"$ardia/packages/ardiacore/scripts/strip-engine.sh" "$pack/X.app" "$pack/symbols"
archive=$cb/RiaEngine-$key.tar.xz
tar --no-mac-metadata -cf - -C "$pack/X.app/Contents/Frameworks" "Chromium Framework.framework" | xz -T0 -9 > "$archive"
rm -rf "$pack"
echo "build.sh: $archive sha256 $(shasum -a 256 "$archive" | cut -d' ' -f1)" >&2
