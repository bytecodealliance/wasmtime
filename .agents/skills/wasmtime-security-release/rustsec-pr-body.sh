#!/usr/bin/env bash
# Build the rustsec/advisory-db PR body for a Wasmtime security release, from
# the entries committed on the current branch of the RustSec clone, filling in
# that repo's .github/pull_request_template.md.
#
# Usage: rustsec-pr-body.sh <rustsec clone> > <body file>
#
# Reads each new entry's GHSA id and `url` (the upstream PR) from the files the
# branch adds relative to origin/main, and fetches each advisory's current
# severity from GitHub. Prints nothing and exits 1 if anything is missing.
set -euo pipefail
cd "$1"

ADV=https://github.com/bytecodealliance/wasmtime/security/advisories
files=$(git diff --name-only --diff-filter=A origin/main...HEAD -- 'crates/*/RUSTSEC-0000-0000.*.md' \
  | sort -t. -k2 -n)
[ -n "$files" ] || { echo "no new RUSTSEC-0000-0000 entries on this branch" >&2; exit 1; }

pairs=$(for f in $files; do
  g=$(grep -o 'GHSA-[a-z0-9]\{4\}-[a-z0-9]\{4\}-[a-z0-9]\{4\}' "$f" | head -1)
  pr=$(sed -n 's/^url = "\(.*\)"$/\1/p' "$f")
  pkg=$(sed -n 's/^package = "\(.*\)"$/\1/p' "$f")
  [ -n "$g" ] && [ -n "$pr" ] && [ -n "$pkg" ] || { echo "$f: missing GHSA id, url or package" >&2; exit 1; }
  sev=$(gh api "repos/bytecodealliance/wasmtime/security-advisories/$g" --jq .severity) || exit 1
  printf '%s %s %s %s\n' "$g" "$pr" "$pkg" "$sev"
done)

other=$(awk '$4!="critical" && $4!="high" && $4!="medium" && $4!="low" {print $1" ("$4")"}' <<<"$pairs")
[ -z "$other" ] || { echo "advisories with unexpected severity: $other" >&2; exit 1; }

echo "## Affected crate(s)"
echo
awk '{print $3}' <<<"$pairs" | sort -u | sed 's/^/- /'
echo
echo "## Links to upstream issue(s) or PR(s)"
echo
while read -r g pr pkg sev; do
  echo "- [$g]($ADV/$g) [wasmtime#${pr##*/}]($pr)"
done <<<"$pairs"
echo
echo "## Severity"
for s in critical:CRITICAL high:HIGH medium:MODERATE low:LOW; do
  sel=$(awk -v s="${s%%:*}" '$4==s {print $1}' <<<"$pairs")
  [ -n "$sel" ] || continue
  echo
  echo "### ${s#*:}"
  echo
  for g in $sel; do echo "- [$g]($ADV/$g)"; done
done
cat <<'EOF'

## Checklist

- [x] Advisory filename(s) starts with `RUSTSEC-0000-0000` as the ID
- [x] `date` field is set to the public disclosure date
- [x] Contains a concise and descriptive title after advisory metadata
- [x] Asked maintainer(s) if publishing an advisory is appropriate
EOF
