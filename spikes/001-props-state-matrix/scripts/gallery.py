#!/usr/bin/env python3
"""Build a static gallery page from the rendered matrix snapshots."""
import html
import json
import pathlib

root = pathlib.Path(__file__).resolve().parent.parent
matrix = json.loads((root / "matrix.json").read_text())
component = matrix["component"]
tests = root / "components" / "tests" / component
cards = []
for fixture_name in matrix["fixtures"]:
    for state_name in matrix["states"]:
        cell = f"{fixture_name}__{state_name}"
        snapshot = (tests / f"{cell}.snapshot.html").read_text().strip()
        cards.append(
            f'<section class="cell"><h2>{html.escape(fixture_name)} / {html.escape(state_name)}</h2>'
            f'<pre class="markup">{html.escape(snapshot)}</pre>'
            f'<div class="live">{snapshot}</div></section>'
        )
page = """<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>props x state matrix</title>
<style>
body{background:#31393b;color:#f5f1e8;font:14px system-ui;padding:2rem}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:1rem}
.cell{background:#242a29;border:1px solid #3c403e;border-radius:12px;padding:1rem}
h2{font-size:12px;font-weight:500;margin:0 0 .75rem}
.markup{white-space:pre-wrap;color:#979797;font-size:11px;margin:0 0 .75rem}
.live .tree-item{list-style:none;color:#f5f1e8}
.tree-item--closed .tree-children{opacity:0}
.tree-toggle{display:flex;gap:.5rem;align-items:center;background:none;border:0;color:inherit}
.tree-disc{width:12px;height:12px;border-radius:50%;display:grid;place-items:center;background:#353535}
.tree-children{padding-left:2.2rem;color:#979797;list-style:none}
</style></head><body><h1>props x state matrix</h1><div class="grid">
""" + "\n".join(cards) + "\n</div></body></html>\n"
out = root / "out" / "index.html"
out.parent.mkdir(exist_ok=True)
out.write_text(page)
print("gallery %s (%d cells)" % (out, len(cards)))
