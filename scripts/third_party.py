#!/usr/bin/env python3
"""Lists the crates compiled into FpsOverlay.exe for Windows, with their licence files.

Usage: third_party.py > THIRD-PARTY-CRATES.txt (run from the repository root).
"""

import hashlib
import json
import pathlib
import re
import subprocess
import sys

LICENCE_FILE = re.compile(r"^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT|UNLICENSE)", re.IGNORECASE)

TARGET = "x86_64-pc-windows-gnu"
ROOT_CRATE = "fps-overlay"


def main() -> None:
    meta = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET]
        )
    )
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    workspace = set(meta["workspace_members"])
    root = next(pid for pid in workspace if packages[pid]["name"] == ROOT_CRATE)

    # Follow normal dependencies only: build scripts and their dependencies do not ship.
    seen, stack = set(), [root]
    while stack:
        pid = stack.pop()
        if pid in seen:
            continue
        seen.add(pid)
        for dep in nodes[pid]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                stack.append(dep["pkg"])

    shipped = sorted(
        (packages[pid] for pid in seen if pid not in workspace),
        key=lambda p: (p["name"], p["version"]),
    )
    out = sys.stdout
    out.write("Rust crates compiled into FpsOverlay.exe\n")
    out.write("========================================\n\n")
    out.write("Each crate is used under the licence named after it. The crate's own licence and\n")
    out.write("notice files follow the list; a text shared by several crates is printed once.\n\n")
    for p in shipped:
        licence = p.get("license") or "see " + (p.get("license_file") or "crate")
        source = p.get("repository") or f"https://crates.io/crates/{p['name']}"
        out.write(f"{p['name']} {p['version']}\n    {licence}\n    {source}\n")
    out.write(f"\n{len(shipped)} crates.\n")

    printed: dict[str, str] = {}
    for p in shipped:
        crate = f"{p['name']} {p['version']}"
        folder = pathlib.Path(p["manifest_path"]).parent
        files = sorted(f for f in folder.iterdir() if f.is_file() and LICENCE_FILE.match(f.name))
        out.write("\n" + "=" * 78 + f"\n{crate}\n" + "=" * 78 + "\n")
        if not files:
            out.write(f"(no licence file in the crate; licence: {p.get('license')})\n")
        for f in files:
            text = f.read_text(encoding="utf-8", errors="replace").strip()
            digest = hashlib.sha256(text.encode()).hexdigest()
            if digest in printed:
                out.write(f"--- {f.name}: same text as {printed[digest]}\n")
                continue
            printed[digest] = f"{crate} ({f.name})"
            out.write(f"--- {f.name}\n\n{text}\n\n")


if __name__ == "__main__":
    main()
