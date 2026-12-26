"""Gathers the licences of every library that ends up in the programs, on Windows and on Linux.

usage: tools/notices.py        writes licenses/libraries.txt; run it when Cargo.lock has changed

Reads what cargo has downloaded and nothing else. Libraries used only while building or testing are left out.
"""
import json, re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TARGETS = ["x86_64-pc-windows-gnu", "x86_64-unknown-linux-gnu"]
WANTED = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense|ofl|ufl)|licen[cs]e\.(txt|md)$", re.I)

def used(target):
    """The packages that are linked into the programs for that system."""
    told = subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target], cwd=ROOT, check=True, capture_output=True, encoding="utf-8")
    d = json.loads(told.stdout)
    packages, nodes = {p["id"]: p for p in d["packages"]}, {n["id"]: n for n in d["resolve"]["nodes"]}
    todo = [i for i, p in packages.items() if p["name"] == "wavelodia"]
    seen = set(todo)
    while todo:
        for dep in nodes[todo.pop()]["deps"]:
            if dep["pkg"] not in seen and any(k["kind"] is None for k in dep["dep_kinds"]):
                seen.add(dep["pkg"])
                todo.append(dep["pkg"])
    return [packages[i] for i in seen if packages[i]["source"]]

def texts(package):
    folder = Path(package["manifest_path"]).parent
    # Fonts lie deeper, each with its own licence beside it.
    files = [f for f in [*folder.glob("*"), *folder.glob("fonts/*"), *folder.glob("LICENSES/*")] if f.is_file() and WANTED.search(f.name) and f.suffix not in (".rs", ".ttf")]
    return [(f.name, f.read_text("utf-8", "replace").replace("\r\n", "\n").strip()) for f in sorted(files)]

every = {(p["name"], p["version"]): p for t in TARGETS for p in used(t)}
found, without = {}, []
for (name, version), p in sorted(every.items()):
    own = texts(p)
    for file, text in own:
        # The same text with other spacing is the same text.
        found.setdefault(" ".join(text.split()), (text, []))[1].append(f"{name} {version}")
    if not own:
        without.append(f"{name} {version}")

out = ["Libraries in the programs, and their licences", "", f"Made by tools/notices.py from Cargo.lock. {len(every)} libraries.", "",
    "Symphonia (MPL-2.0) is used unchanged. Its source: https://github.com/pdeljanov/Symphonia and https://crates.io/crates/symphonia",
    "The Rust standard library, Copyright (c) The Rust Project Contributors, MIT or Apache-2.0: https://github.com/rust-lang/rust",
    "Fonts in epaint_default_fonts: Ubuntu Light, Copyright 2011 Canonical Ltd, UFL-1.0. Noto Emoji, Copyright 2013 Google Inc.,",
    "OFL-1.1. Hack, Copyright (c) 2018 Source Foundry Authors, MIT, and Copyright (c) 2003 Bitstream Inc. emoji-icon-font, Copyright",
    "(c) 2014 John Slegers, MIT. The whole texts are below.", ""]
for (name, version), p in sorted(every.items()):
    who = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in p["authors"])
    out.append(f"{name} {version}  {p['license'] or 'see below'}  {p['repository'] or ''}" + (f"  by {who}" if name + ' ' + version in without and who else ""))
if without:
    out += ["", "Published without the text of their licence, which is one of those below: " + ", ".join(without) + "."]
for text, names in sorted(found.values(), key=lambda v: v[1][0]):
    out += ["", "=" * 100, ", ".join(dict.fromkeys(names)), "=" * 100, "", text]
(ROOT / "licenses/libraries.txt").write_text("\n".join(out) + "\n", "utf-8", newline="\n")
kinds = {}
for p in every.values():
    kinds.setdefault(p["license"], []).append(p["name"])
for k, names in sorted(kinds.items(), key=lambda v: -len(v[1])):
    print(f"{len(names):4} {k}: {', '.join(sorted(names)[:6])}")
print("without a text:", len(without), file=sys.stderr)
