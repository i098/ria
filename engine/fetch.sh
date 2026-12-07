#!/usr/bin/env bash
# Downloads a published Ria engine and prints the path of its `Chromium Framework.framework`.
# Usage: engine/fetch.sh [key]   (default: the last row of engine/prebuilt.tsv, the newest engine)
# The archive comes from the release of i098/ria in the row; its SHA-256 must match the row.
# It unpacks to ${RIA_ENGINE_CACHE:-$HOME/Library/Caches/ria-engine}/<key>; a finished key is not downloaded again.
set -euo pipefail

table=$(cd "$(dirname "$0")" && pwd)/prebuilt.tsv
die() { echo "fetch.sh: $*" >&2; exit 1; }
if [[ $# -eq 0 ]]; then row=$(awk -F'\t' 'NR > 1 && NF' "$table" | tail -n 1)
else row=$(awk -F'\t' -v k="$1" 'NR > 1 && $1 == k' "$table"); fi
[[ -n "$row" ]] || die "no engine ${1:-at all} in $table"
IFS=$'\t' read -r key _ tag sha <<<"$row"

name="Chromium Framework"
dest=${RIA_ENGINE_CACHE:-$HOME/Library/Caches/ria-engine}/$key
if [[ ! -f "$dest/.complete" ]]; then
  file=RiaEngine-$key.tar.xz
  url=https://github.com/i098/ria/releases/download/$tag/$file
  tmp=$dest.tmp-$$
  rm -rf "$tmp" && mkdir -p "$tmp"
  trap 'rm -rf "$tmp"' EXIT
  echo "fetch.sh: downloading $url" >&2
  curl -fL --retry 3 --progress-bar -o "$tmp/$file" "$url" || die "could not download $url"
  [[ "$(shasum -a 256 "$tmp/$file" | cut -d' ' -f1)" == "$sha" ]] || die "$file does not match its SHA-256 in $table"
  tar -xJf "$tmp/$file" -C "$tmp" || die "could not unpack $file"
  [[ -f "$tmp/$name.framework/Versions/Current/$name" ]] || die "$file holds no $name.framework"
  rm -f "$tmp/$file"
  touch "$tmp/.complete"
  rm -rf "$dest"
  mv "$tmp" "$dest"
  trap - EXIT
fi
echo "$dest/$name.framework"
