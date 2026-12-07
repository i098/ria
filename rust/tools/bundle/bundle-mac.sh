#!/bin/bash
set -euo pipefail

die() { printf '%s\n' "$*" >&2; exit 1; }

[[ $(uname -s) == Darwin && $(uname -m) == arm64 ]] || die 'Use an Apple silicon Mac.'
command -v blaze >/dev/null || die 'Install the patched Blaze from setup.md first.'
ulimit -Sn 10240

rust=$(CDPATH='' cd "$(dirname "$0")/../.." && pwd)
fetch="$rust/../ardia/packages/ardiacore/scripts/fetch-engine.sh"
[[ -x "$fetch" ]] || die 'Run git submodule update --init --recursive from the repository root.'
# ENGINE_DIR picks a folder that holds one engine framework; without it, the script fetches the test engine.
if [[ -n ${ENGINE_DIR:-} ]]; then
  frameworks=("$ENGINE_DIR"/*.framework)
  [[ ${#frameworks[@]} == 1 && -d ${frameworks[0]} ]] || die "ENGINE_DIR must hold exactly one .framework folder: $ENGINE_DIR"
  framework=${frameworks[0]}
else
  framework=$("$fetch")
fi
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
# shortcut: blaze ignores --remap-path-prefix, so build paths (this checkout, $HOME, and tmp checkouts that
# the blaze store cached) are blanked in place with strings of the same length; use the flag once blaze honours it.
root=$(dirname "$rust")
physical=$(cd "$root" && pwd -P)
A=$physical/ B=$root/ C=$HOME/ perl -0777 -pi -e \
  's{(?:\Q$ENV{A}\E|\Q$ENV{B}\E|\Q$ENV{C}\E|(?:/private)?/tmp/[\w.-]+/(?=rust/))}{"/" . "_" x (length($&) - 2) . "/"}ge' "$bin"
! LC_ALL=C grep -q -a -F -e "$root/" -e "$physical/" -e "$HOME/" "$bin" || die 'A build path is still in the binary.'
! LC_ALL=C grep -q -a -E '/tmp/[A-Za-z0-9._-]+/rust/' "$bin" || die 'A tmp build path is still in the binary.'
cp -cR "$framework" "$app/Contents/Frameworks/"
# The content blocker loads uBlock Origin from Resources/Extensions/ublock (`ContentBlocker::extension_path`).
"${fetch%/*}/ubo.sh"
mkdir -p "$app/Contents/Resources/Extensions"
cp -cR "${fetch%/*}/../vendor/ubo/ext" "$app/Contents/Resources/Extensions/ublock"
# The engine runs the page script in each page (`launch/host_launch.rs`).
cp "${fetch%/*}/../ios/page_script.js" "$app/Contents/Resources/"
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
