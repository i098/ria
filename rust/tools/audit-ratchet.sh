#!/usr/bin/env bash
# Ratchet for the ohmyrust fast audit (plan section 6.7).
# Usage: OHMYRUST_DIR=<ohmyrust clone> audit-ratchet.sh <base ref>
# Runs skills/ohmyrust/scripts/audit.mjs on rust/ at <base ref> and on the working tree, counts the findings
# per (file, rule), and exits 1 when a count is higher on the head or a new file has a finding.
# The audit exit code is ignored. Waivers live in rust/.ohmyrust/project.json as
# {rule, file, reason} with file relative to rust/; add one only for a finding with a real reason.
set -euo pipefail

[ $# -eq 1 ] || { echo "usage: $0 <base ref>" >&2; exit 2; }
base=$1
: "${OHMYRUST_DIR:?set OHMYRUST_DIR to an ohmyrust checkout}"
audit="$OHMYRUST_DIR/skills/ohmyrust/scripts/audit.mjs"
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/base"
git -C "$repo" archive "$base" rust | tar -x -C "$tmp/base"

node "$audit" --cwd "$tmp/base/rust" --json > "$tmp/base.json" || true
node "$audit" --cwd "$repo/rust" --json > "$tmp/head.json" || true

node - "$tmp/base.json" "$tmp/head.json" <<'JS'
const fs = require("node:fs");
const count = (p) => {
  const m = new Map();
  for (const f of JSON.parse(fs.readFileSync(p, "utf8")).findings) {
    const k = `${f.file}\t${f.rule}`;
    m.set(k, (m.get(k) || 0) + 1);
  }
  return m;
};
const base = count(process.argv[2]);
const head = count(process.argv[3]);
const baseFiles = new Set([...base.keys()].map((k) => k.split("\t")[0]));
let bad = 0;
for (const [k, n] of head) {
  const [file, rule] = k.split("\t");
  const was = base.get(k) || 0;
  if (n > was) {
    bad += 1;
    const why = baseFiles.has(file) ? `${was} -> ${n}` : `new file, ${n}`;
    console.log(`${file} ${rule}: ${why}`);
  }
}
if (bad) {
  console.log(`audit ratchet FAILED: ${bad} (file, rule) pair(s) got worse`);
  process.exit(1);
}
console.log("audit ratchet passed");
JS
