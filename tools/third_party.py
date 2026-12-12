#!/usr/bin/env python3
"""Writes THIRD-PARTY-NOTICES.txt: every crate linked into the release binary with its licence texts."""
import json, os, subprocess, sys

target = sys.argv[1] if len(sys.argv) > 1 else "x86_64-unknown-linux-musl"
meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", target, "--locked"]))
root = meta["resolve"]["root"]
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
pkgs = {p["id"]: p for p in meta["packages"]}
# Normal (non-dev, non-build) dependency closure.
seen, todo = set(), [root]
while todo:
    i = todo.pop()
    for d in nodes[i]["deps"]:
        if any(k["kind"] is None for k in d["dep_kinds"]) and d["pkg"] not in seen:
            seen.add(d["pkg"]); todo.append(d["pkg"])
out = ["Tramonto™ for Linux includes the following open-source components.\n"]
for pid in sorted(seen, key=lambda p: pkgs[p]["name"]):
    p = pkgs[pid]
    out.append("=" * 78)
    out.append(f"{p['name']} {p['version']}  ({p.get('license') or 'see below'})")
    if p.get("repository"):
        out.append(p["repository"])
    d = os.path.dirname(p["manifest_path"])
    files = sorted(f for f in os.listdir(d) if f.upper().startswith(("LICENSE", "LICENCE", "COPYING", "UNLICENSE", "NOTICE")))
    for f in files:
        path = os.path.join(d, f)
        if os.path.isfile(path):
            out.append(f"--- {f} ---")
            out.append(open(path, encoding="utf-8", errors="replace").read().strip())
    if not files:
        out.append(f"Licence: {p.get('license')}. Full texts: https://spdx.org/licenses/")
out.append("")
open("THIRD-PARTY-NOTICES.txt", "w").write("\n".join(out))
print(f"THIRD-PARTY-NOTICES.txt: {len(seen)} crates")
