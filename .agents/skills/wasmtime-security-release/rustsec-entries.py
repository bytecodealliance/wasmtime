#!/usr/bin/env python3
"""Generate RustSec advisory-db entries for a Wasmtime security release.

Usage: rustsec-entries.py <tmp dir> <out dir> <YYYY-MM-DD>

Inputs, all under <tmp dir>:
  rustsec/adv-full.jsonl   one advisory per line (see SKILL.md Phase 6 for the jq)
  main-prs/pr-numbers.tsv  "<GHSA id, or its prefix after GHSA- (e.g. gwgc or
                           gwgc-gc57)>\t<public main PR number>"
  rustsec/release-prs.tsv  "<N>\t<public release-N PR number>"

Replaces <out dir>/crates/ with <out dir>/crates/<pkg>/RUSTSEC-0000-0000.<i>.md,
one per advisory, and prints anything about the GitHub advisories that looks
wrong. Writes nothing and exits 1 if an advisory needs a decision first.
"""
import json, os, re, shutil, sys
T, OUT, DATE = sys.argv[1], sys.argv[2], sys.argv[3]
def tsv(path): return [l.split() for l in open(path) if l.strip()]
advs = [json.loads(l) for l in open(f"{T}/rustsec/adv-full.jsonl") if l.strip()]
mainpr = tsv(f"{T}/main-prs/pr-numbers.tsv")
relpr = {int(k): v for k, v in tsv(f"{T}/rustsec/release-prs.tsv")}
ADV = "https://github.com/bytecodealliance/wasmtime/security/advisories/"

def V(s): return tuple(int(x) for x in s.strip().split("."))
def parse_range(r):
    # returns (lo, lo_incl, hi, hi_incl) with None for unbounded
    lo = hi = None; loi = hii = False
    for part in r.split(","):
        p = part.strip().replace(" ", "")
        m = re.match(r"^(>=|<=|>|<|=)?(\d+\.\d+\.\d+)$", p)
        assert m, (r, p)
        op, v = m.group(1) or "=", V(m.group(2))
        if op == "=": lo, loi, hi, hii = v, True, v, True
        elif op == ">=": lo, loi = v, True
        elif op == ">": lo, loi = v, False
        elif op == "<": hi, hii = v, False
        elif op == "<=": hi, hii = v, True
    return lo, loi, hi, hii
def in_range(v, r):
    lo, loi, hi, hii = r
    if lo is not None and (v < lo or (v == lo and not loi)): return False
    if hi is not None and (v > hi or (v == hi and not hii)): return False
    return True
def fmt(v): return ".".join(map(str, v))

def matches(key, g): return key == g or g[5:].startswith(key)

notes, errors, entries = [], [], []
for key, n in mainpr:
    hits = [a["ghsa_id"] for a in advs if matches(key, a["ghsa_id"])]
    if len(hits) > 1: errors.append(f"pr-numbers.tsv: {key!r} matches {hits}; use a longer prefix")
for i, a in enumerate(advs):
    g = a["ghsa_id"]
    for v in a["vulns"]:
        if v["pkg"] != v["pkg"].strip(): notes.append(f"{g}: package name has stray whitespace: {v['pkg']!r}")
        if v["eco"] != "rust": notes.append(f"{g}: ecosystem is {v['eco']!r}, not 'rust'")
    # No entries for cranelift-codegen; the Wasmtime entry covers the advisory.
    vulns = [v for v in a["vulns"] if v["pkg"].strip() != "cranelift-codegen"]
    skipped = sorted({v["pkg"].strip() for v in a["vulns"]} - {v["pkg"].strip() for v in vulns})
    if skipped: notes.append(f"{g}: no entry for {skipped}")
    pkgs = {v["pkg"].strip() for v in vulns}
    if len(pkgs) != 1:
        errors.append(f"{g}: expected one Wasmtime package, found {sorted(pkgs)}; ask the operator")
        continue
    pkg = pkgs.pop()
    for v in vulns:
        if not v["patched"]: notes.append(f"{g}: range {v['range']!r} has no patched version")
    ranges = [parse_range(v["range"]) for v in vulns]
    pv = sorted({V(v["patched"]) for v in vulns if v["patched"]})
    if not pv:
        errors.append(f"{g}: no patched versions")
        continue
    patched = []
    for j, p in enumerate(pv):
        if j == len(pv) - 1: patched.append(f">= {fmt(p)}")
        else: patched.append(f">= {fmt(p)}, < {p[0]+1}.0.0")
    lows = [r[0] for r in ranges]
    if any(l is None for l in lows): unaffected = []
    else:
        lo = min(lows); assert all(r[1] for r in ranges if r[0] == lo)
        unaffected = [f"< {fmt(lo)}"]
    # verify against the GHSA ranges on a dense grid of versions
    pr = [parse_range(x) for x in patched]; ur = [parse_range(x) for x in unaffected]
    bad = []
    majors = [v[0] for r in ranges for v in (r[0], r[2]) if v] + [p[0] for p in pv]
    for maj in range(min(majors) - 2, max(majors) + 3):
        for patch in range(0, max(p[2] for p in pv) + 10):
            v = (maj, 0, patch)
            vuln_ghsa = any(in_range(v, r) for r in ranges)
            vuln_rs = not any(in_range(v, r) for r in pr) and not any(in_range(v, r) for r in ur)
            if vuln_ghsa != vuln_rs: bad.append(fmt(v) + (" (GHSA says vulnerable)" if vuln_ghsa else " (GHSA says safe)"))
    if bad: notes.append(f"{g}: RustSec ranges differ from GHSA ranges at {len(bad)} versions, e.g. {bad[:3]}; GHSA ranges: {[v['range'] for v in vulns]}")
    cvss = a["cvss4"] or a["cvss3"]
    if not cvss: notes.append(f"{g}: no CVSS vector, leaving out the cvss field")
    cvss_line = f'cvss = "{cvss}"\n' if cvss else ""
    hits = {n for key, n in mainpr if matches(key, g)}
    if len(hits) > 1:
        errors.append(f"{g}: several main PRs in pr-numbers.tsv: {sorted(hits)}")
        continue
    n = hits.pop() if hits else None
    if not n:
        # no main PR: link the PR that landed the fix on the newest patched release branch
        newest = max(p[0] for p in pv)
        n = relpr.get(newest)
        if not n:
            errors.append(f"{g}: no main PR, and no release-{newest} PR in release-prs.tsv")
            continue
        notes.append(f"{g}: no main PR, url is release-branch PR #{n}")
    url = f"https://github.com/bytecodealliance/wasmtime/pull/{n}"
    aliases = ([a["cve_id"]] if a["cve_id"] else []) + [g]
    title = a["summary"].strip()
    pl = "\n".join(f'    "{x}",' for x in patched)
    body = f'''```toml
[advisory]
id = "RUSTSEC-0000-0000"
package = "{pkg}"
date = "{DATE}"
url = "{url}"
categories = []
keywords = []
aliases = [{", ".join(f'"{x}"' for x in aliases)}]
license = "CC0-1.0"
{cvss_line}
[versions]
patched = [
{pl}
]
unaffected = [{", ".join(f'"{x}"' for x in unaffected)}]
```

# {title}

This is an entry in the RustSec database for the Wasmtime security advisory
located at
{ADV}{g}
For more information see the GitHub-hosted security advisory.
'''
    entries.append((f"{OUT}/crates/{pkg}/RUSTSEC-0000-0000.{i}.md", body))
print("\n".join(notes))
if errors:
    print("\n".join(errors))
    print("not writing any files")
    sys.exit(1)
shutil.rmtree(f"{OUT}/crates", ignore_errors=True)
for f, body in entries:
    os.makedirs(os.path.dirname(f), exist_ok=True)
    open(f, "w").write(body)
print(len(entries), "files")
