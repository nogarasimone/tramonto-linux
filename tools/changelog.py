#!/usr/bin/env python3
"""Reads CHANGELOG.md. Usage: changelog.py debian|rpm|notes|json [VERSION]"""
import datetime, json, re, sys

def releases(path="CHANGELOG.md"):
    out, cur, section = [], None, None
    for line in open(path, encoding="utf-8"):
        line = line.rstrip("\n")
        m = re.match(r"^## \[([^\]]+)\] - (\d{4}-\d{2}-\d{2})", line)
        if m:
            cur = {"version": m.group(1), "date": m.group(2), "summary": "", "changes": []}
            out.append(cur); section = None; continue
        if cur is None:
            continue
        m = re.match(r"^### (.+)", line)
        if m:
            section = m.group(1).strip(); continue
        if line.startswith("- ") and section:
            cur["changes"].append({"type": section, "text": line[2:].strip()})
        elif line.strip() and section is None and not cur["summary"]:
            cur["summary"] = line.strip()
    return out

def plain(t):
    return t.replace("`", "")

def main():
    fmt = sys.argv[1]
    upto = sys.argv[2] if len(sys.argv) > 2 else None
    rels = releases()
    if upto:  # this version and older
        idx = next((i for i, r in enumerate(rels) if r["version"] == upto), None)
        if idx is None:
            sys.exit(f"{upto} not in CHANGELOG.md")
        rels = rels[idx:]
    who = "Intarmour <support@intarmour.com>"
    for r in rels:
        d = datetime.datetime.strptime(r["date"], "%Y-%m-%d").replace(hour=12, tzinfo=datetime.timezone.utc)
        if fmt == "debian":
            print(f"tramonto ({r['version']}) stable; urgency=medium\n")
            if r["summary"]:
                print(f"  * {r['summary']}")
            for c in r["changes"]:
                print(f"  * {c['type']}: {plain(c['text'])}")
            print(f"\n -- {who}  {d.strftime('%a, %d %b %Y %H:%M:%S +0000')}\n")
        elif fmt == "rpm":
            print(f"* {d.strftime('%a %b %d %Y')} {who} - {r['version']}-1")
            if r["summary"]:
                print(f"- {r['summary']}")
            for c in r["changes"]:
                print(f"- {c['type']}: {plain(c['text']).replace('%', '%%')}")
            print()
    if fmt == "notes" and rels:
        r = rels[0]
        if r["summary"]:
            print(r["summary"] + "\n")
        section = None
        for c in r["changes"]:
            if c["type"] != section:
                section = c["type"]
                print(f"\n### {section}")
            print(f"- {c['text']}")
        print("\nInstall: `curl -fsSL https://raw.githubusercontent.com/nogarasimone/tramonto-linux/main/install.sh | sh`")
    if fmt == "json":
        print(json.dumps(rels, ensure_ascii=False, indent=2))

if __name__ == "__main__":
    main()
