"""Generate the Rust models of the GAEB XSDs and the central model.

Usage: rust.py DATA [--check]. DATA is the folder fetch.py fills. The code is
written to crates/bimrails-gaeb/src/generated; with --check nothing is written
and the exit status says whether the committed code is current.

The central model holds, per GAEB type, the union of its fields over all
XSDs. Per type the generator writes one function that reads it and one that
writes it, and per XSD a shape: the attributes and child elements the type
has there, in the order of the XSD. Where a child element has types in
different XSDs that cannot be copied into each other, the generator declares
a function in the trait `Open` and the crate does not compile until model.rs
implements it.

The parts are in `rustgen`: `xsd` reads the XSDs, `shape` and `central` build
the models, and the `emit_*` modules write the Rust code.
"""

from __future__ import annotations

import subprocess
import sys
from collections import defaultdict
from pathlib import Path

from rustgen.central import Variant, build
from rustgen.emit_central import emit_central, emit_open, value_only
from rustgen.emit_schemas import emit_schemas
from rustgen.emit_types import TypeWriter
from rustgen.out import Out
from rustgen.xsd import classify, load, name_schemas

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates/bimrails-gaeb/src/generated"


def generate(files: Path) -> dict[Path, str]:
    schemas = load(files)
    name_schemas(schemas)
    classify([n for s in schemas for n in s.nodes])
    centrals = build(schemas)
    variant_of: dict[int, Variant] = {}
    by_central: dict[str, list[Variant]] = defaultdict(list)
    for c in centrals.values():
        for i, (n, sh) in enumerate(zip(c.variants, c.shapes, strict=True), start=1):
            v = Variant(c, n, sh, i)
            variant_of[n.key] = v
            by_central[c.name].append(v)
    roots = sorted({s.root.name for s in schemas})
    files_out: dict[Path, str] = {}
    central = emit_central(centrals, roots)
    extra = []
    promoted = {
        f.target for c in centrals.values() for f in c.fields.values() if f.promoted
    }
    for name in sorted(promoted):
        extra += ["", *value_only(centrals[name])]
    files_out[OUT / "central.rs"] = central + "\n".join(extra) + ("\n" if extra else "")
    open_rs, _ = emit_open(centrals)
    files_out[OUT / "open.rs"] = open_rs
    files_out[OUT / "schemas.rs"] = emit_schemas(schemas, variant_of)
    mw = TypeWriter(centrals, variant_of)
    mods = []
    for c in sorted(centrals.values(), key=lambda c: c.module):
        files_out[OUT / "xsd" / f"{c.module}.rs"] = mw.module(c, by_central[c.name])
        mods.append(c.module)
    xsd_mod = Out()
    xsd_mod("//! Every GAEB type in the XSDs, one module per type.")
    xsd_mod()
    for m in mods:
        xsd_mod(f"pub(crate) mod {m};")
    files_out[OUT / "xsd.rs"] = xsd_mod.text()
    top = Out()
    top("//! Code generated from the official GAEB XSDs by codegen/rust.py.")
    top()
    top("pub mod central;")
    top("pub(crate) mod open;")
    top("pub mod schemas;")
    top("pub(crate) mod xsd;")
    files_out[OUT / "mod.rs"] = top.text()
    return files_out


def rustfmt(files: dict[Path, str]) -> dict[Path, str]:
    out = {}
    for path, text in files.items():
        result = subprocess.run(
            ["rustfmt", "--edition", "2024", "--emit", "stdout", "--quiet"],
            input=text,
            capture_output=True,
            text=True,
            check=True,
            cwd=ROOT,
        )
        out[path] = result.stdout
    return out


def main() -> int:
    files = Path(sys.argv[1]) / "files"
    check = "--check" in sys.argv[2:]
    wanted = rustfmt(generate(files))
    existing = {p: p.read_text() for p in OUT.rglob("*.rs")} if OUT.exists() else {}
    stale = sorted(
        {p for p in wanted if existing.get(p) != wanted[p]}
        | (set(existing) - set(wanted))
    )
    if check:
        for p in stale:
            print(f"out of date: {p.relative_to(ROOT)}")
        return 1 if stale else 0
    for p in set(existing) - set(wanted):
        p.unlink()
    for p, text in wanted.items():
        p.parent.mkdir(parents=True, exist_ok=True)
        if existing.get(p) != text:
            p.write_text(text)
    print(
        f"{len(wanted)} files, {sum(t.count(chr(10)) for t in wanted.values())} lines"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
