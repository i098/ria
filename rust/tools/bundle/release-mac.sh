#!/bin/bash
# Build Ria.app and Ria.dmg from the current checkout and attach the disk image to a draft GitHub prerelease.
# Run on an Apple silicon Mac from a checkout that has the commit pushed.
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
identity=$(sed -n 's/^Signed: //p' <<<"$out")
[[ -f "$dmg" ]] || die 'bundle-mac.sh printed no disk image path.'

tag="mac-${sha:0:9}"
asset="$(dirname "$dmg")/Ria-mac-arm64-${sha:0:9}.dmg"
mv "$dmg" "$asset"
gh release create "$tag" "$asset" --draft --prerelease --target "$sha" --title "Ria for Mac ${sha:0:9}" \
  --notes "Ria.app built from $sha, signed with \`$identity\` (\`-\` is ad hoc), not notarized. Apple silicon only.
Open the disk image, drag Ria to Applications, then run once in Terminal:
\`xattr -dr com.apple.quarantine /Applications/Ria.app && open /Applications/Ria.app\`"
rm -rf "$(dirname "$dmg")"
