#!/bin/bash
# Build Ria.app and Ria.dmg from the current checkout and publish the disk image as a GitHub prerelease.
# Run on an Apple silicon Mac from a checkout that has the commit pushed. Usage: release-mac.sh [tag]
set -euo pipefail

die() { printf '%s\n' "$*" >&2; exit 1; }

command -v gh >/dev/null || die 'Install gh and run gh auth login.'
here=$(CDPATH='' cd "$(dirname "$0")" && pwd)
sha=$(git -C "$here" rev-parse HEAD)
git -C "$here" diff --quiet HEAD -- || die 'Commit or stash your changes first.'
git -C "$here" branch -r --contains "$sha" | grep -q . || die 'Push this commit first.'

out=$("$here/bundle-mac.sh")
printf '%s\n' "$out"
dmg=$(sed -n 's/^Disk image: //p' <<<"$out")
[[ $(sed -n 's/^Signed: //p' <<<"$out") == - ]] && signature='an ad hoc signature' || signature='a developer identity'
[[ -f "$dmg" ]] || die 'bundle-mac.sh printed no disk image path.'

tag=${1:-mac-${sha:0:9}}
asset="$(dirname "$dmg")/Ria-$tag-mac-arm64.dmg"
mv "$dmg" "$asset"
gh release create "$tag" "$asset" --prerelease --target "$sha" --title "Ria $tag for Mac" \
  --notes "Ria.app built from $sha, signed with $signature, not notarized. Apple silicon only.
Open the disk image, drag Ria to Applications, close any \"Ria cannot be opened\" dialog (it holds every launch while open), then run once in Terminal:
\`xattr -dr com.apple.quarantine /Applications/Ria.app && open /Applications/Ria.app\`"
rm -rf "$(dirname "$dmg")"
