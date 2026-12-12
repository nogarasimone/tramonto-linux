#!/usr/bin/env python3
"""Prints the release entry for get-tramonto.app's website/src/releases.json.
Usage: release_json.py VERSION DATE DIST [BASE_URL]"""
import hashlib, json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from changelog import releases, plain

version, date, dist = sys.argv[1:4]
base = sys.argv[4] if len(sys.argv) > 4 else "https://github.com/nogarasimone/tramonto-linux/releases/download"
rel = next(r for r in releases() if r["version"] == version)
kinds = {".deb": "deb", ".rpm": "rpm", ".AppImage": "appimage", ".tar.gz": "tar"}
files = []
for f in sorted(os.listdir(dist)):
    kind = next((k for ext, k in kinds.items() if f.endswith(ext)), None)
    if not kind or version not in f:
        continue
    p = os.path.join(dist, f)
    arch = "arm64" if ("arm64" in f or "aarch64" in f) else "x64"
    files.append({"kind": kind, "arch": arch, "url": f"{base}/v{version}/{f}",
                  "sha256": hashlib.sha256(open(p, "rb").read()).hexdigest(), "size": os.path.getsize(p)})
print(json.dumps({"platform": "linux", "version": version, "date": date,
                  "notes": [plain(c["text"]) for c in rel["changes"]],
                  "summary": rel["summary"], "files": files}, ensure_ascii=False, indent=2))
