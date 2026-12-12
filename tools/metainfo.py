#!/usr/bin/env python3
"""Writes the AppStream metainfo with <releases> filled from CHANGELOG.md."""
import os, sys
from html import escape
sys.path.insert(0, os.path.dirname(__file__))
from changelog import releases, plain

out = sys.argv[1]
items = []
for r in releases():
    lis = "".join(f"<li>{escape(plain(c['text']))}</li>" for c in r["changes"])
    items.append(f'    <release version="{r["version"]}" date="{r["date"]}"><description><ul>{lis}</ul></description></release>')
xml = open("packaging/com.intarmour.tramonto.metainfo.xml", encoding="utf-8").read()
xml = xml.replace("    <!-- RELEASES -->", "\n".join(items))
os.makedirs(os.path.dirname(out), exist_ok=True)
open(out, "w", encoding="utf-8").write(xml)
