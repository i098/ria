#!/bin/bash
set -euo pipefail

die() { printf '%s\n' "$*" >&2; exit 1; }

[[ $(uname -s) == Darwin && $(uname -m) == arm64 ]] || die 'Use an Apple silicon Mac.'
command -v blaze >/dev/null || die 'Install the patched Blaze from setup.md first.'
ulimit -Sn 10240

rust=$(CDPATH='' cd "$(dirname "$0")/../.." && pwd)
fetch="$rust/../ardia/packages/ardiacore/scripts/fetch-engine.sh"
[[ -x "$fetch" ]] || die 'Run git submodule update --init --recursive from the repository root.'
framework=$("$fetch")
(cd "$rust" && CARGO_TARGET_DIR="$rust/target" blaze build -p ria-app)

# RIA_SIGN_IDENTITY picks the signing identity; `-` signs ad hoc. Default: the first Developer ID, else Apple Development identity.
if [[ -z ${RIA_SIGN_IDENTITY+set} ]]; then
  ids=$(security find-identity -v -p codesigning)
  RIA_SIGN_IDENTITY=$(grep -o '"Developer ID Application: [^"]*"' <<<"$ids" || grep -o '"Apple Development: [^"]*"' <<<"$ids" || echo -)
  RIA_SIGN_IDENTITY=$(head -1 <<<"$RIA_SIGN_IDENTITY" | tr -d '"')
fi

scratch=$(mktemp -d "${TMPDIR:-/tmp}/ria-bundle.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
volume="$scratch/Ria"
app="$volume/Ria.app"
bin="$app/Contents/MacOS/ria-app"
mkdir -p "${bin%/*}" "$app/Contents/Frameworks"
cp "$rust/crates/ria-app/src/launch/Info.plist" "$app/Contents/Info.plist"
cp "$rust/target/debug/ria-app" "$bin"
# shortcut: blaze ignores --remap-path-prefix, so the build paths in panic locations are blanked in place with
# strings of the same length; use the flag once blaze honours it.
root=$(dirname "$rust")
physical=$(cd "$root" && pwd -P)
for prefix in "$root/" "$physical/" "$HOME/"; do
  PREFIX=$prefix perl -0777 -pi -e 's{\Q$ENV{PREFIX}\E}{"/" . "_" x (length($ENV{PREFIX}) - 2) . "/"}ge' "$bin"
done
! LC_ALL=C grep -q -a -F -e "$root/" -e "$physical/" -e "$HOME/" "$bin" || die 'A build path is still in the binary.'
cp -cR "$framework" "$app/Contents/Frameworks/"
codesign --force --sign "$RIA_SIGN_IDENTITY" "$app" ||
  die "codesign failed with \"$RIA_SIGN_IDENTITY\". Unlock the login keychain, or set RIA_SIGN_IDENTITY=- to sign ad hoc."
codesign --verify --strict "$app"
ln -s /Applications "$volume/Applications"
hdiutil create -quiet -volname Ria -srcfolder "$volume" -format UDZO "$scratch/Ria.dmg"
trap - EXIT

printf 'Signed: %s\n' "$RIA_SIGN_IDENTITY"
printf 'Bundle: %s\n' "$app"
printf 'Disk image: %s\n' "$scratch/Ria.dmg"
printf 'Launch: RIA_DATA_DIR=%q %q\n' "$scratch/profile" "$bin"
