"""Replay independently judged cases against an installed platform wheel."""

import sys
from pathlib import Path

import bimrails_gaeb
from check import check_python
from corpus import verify_corpus


def cases(manifest: Path):
    for line in manifest.read_text(encoding="utf-8").splitlines():
        schema, instance, version, phase, family, kind, verdict = line.split("\t")
        if verdict not in {"True", "False"}:
            raise ValueError(f"Unknown verdict: {verdict}")
        yield (
            Path(schema),
            Path(instance),
            version,
            phase,
            family,
            kind,
            verdict == "True",
        )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("conformance checks require Python assertions")
    if (
        not Path(bimrails_gaeb.__file__)
        .resolve()
        .is_relative_to(Path(sys.prefix).resolve())
    ):
        raise RuntimeError("expected an installed wheel in the test environment")
    verify_corpus(Path(sys.argv[1]))
    rows = list(cases(Path(sys.argv[1]) / "cases.tsv"))
    if not rows:
        raise ValueError("empty manifest")
    check_python(rows, Path(sys.argv[1]))
    print(sys.version, bimrails_gaeb.__file__, len(rows), "cases passed")
