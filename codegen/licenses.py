"""Collect the license texts of the Rust crates compiled into the wheel.

Usage: licenses.py [--check]. The wheel links its Rust dependencies
statically, and their licenses (MIT, Apache-2.0, BSD and others) require
the license text to accompany the binary. The texts are written to
bindings/python/LICENSES-rust.txt, which the wheel ships; with --check
nothing is written and the exit status says whether the file is current.

A crate is included if the extension module depends on it other than as a
build or development dependency, on any platform. Procedural macros run at
compile time and are not part of the binary.
"""

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "bindings" / "python" / "LICENSES-rust.txt"
PACKAGE = "bimrails-gaeb-python"
TEXTS = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT")


def metadata() -> dict:
    result = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    )
    return json.loads(result.stdout)


def linked(data: dict) -> list[dict]:
    """The packages of other authors that end up in the extension module."""
    packages = {p["id"]: p for p in data["packages"]}
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    start = next(i for i, p in packages.items() if p["name"] == PACKAGE)
    seen, queue = {start}, [start]
    while queue:
        for dep in nodes[queue.pop()]["deps"]:
            target = packages[dep["pkg"]]
            macro = any("proc-macro" in t["kind"] for t in target["targets"])
            normal = any(k["kind"] is None for k in dep["dep_kinds"])
            if normal and not macro and dep["pkg"] not in seen:
                seen.add(dep["pkg"])
                queue.append(dep["pkg"])
    members = set(data["workspace_members"])
    found = [packages[i] for i in seen - members]
    return sorted(found, key=lambda p: (p["name"], p["version"]))


def texts(package: dict) -> list[tuple[str, str]]:
    folder = Path(package["manifest_path"]).parent
    files = sorted(
        f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(TEXTS)
    )
    return [(f.name, f.read_text(encoding="utf-8", errors="replace")) for f in files]


def report(data: dict) -> str:
    out = [
        "Licenses of the Rust crates compiled into this package.",
        "Written by codegen/licenses.py. DO NOT EDIT.",
        "",
    ]
    missing = []
    for package in linked(data):
        name = f"{package['name']} {package['version']}"
        files = texts(package)
        if not files:
            missing.append(name)
        out += [
            "=" * 78,
            name,
            f"License: {package['license']}",
            f"Source: {package['repository'] or package['homepage'] or 'crates.io'}",
            "=" * 78,
            "",
        ]
        for file, text in files:
            lines = [line.rstrip() for line in text.strip().splitlines()]
            out += [f"--- {file} ---", "", *lines, ""]
    if missing:
        sys.exit(f"no license text in the sources of: {', '.join(missing)}")
    return "\n".join(out)


def main() -> None:
    text = report(metadata())
    if "--check" not in sys.argv[1:]:
        OUTPUT.write_text(text, encoding="utf-8")
        return
    current = OUTPUT.read_text(encoding="utf-8") if OUTPUT.exists() else ""
    if current != text:
        sys.exit(f"{OUTPUT.relative_to(ROOT)} is out of date: run codegen/licenses.py")


if __name__ == "__main__":
    main()
