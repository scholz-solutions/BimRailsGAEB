"""Reproducible byte mutations of every release and every external sample."""

import random
from itertools import groupby
from pathlib import Path

import bimrails_gaeb as gaeb


def mutate(data):
    rng = random.Random(data)
    for _ in range(2):
        i = rng.randrange(len(data))
        end = min(len(data), i + rng.randrange(1, 128))
        head, segment, tail = data[:i], data[i:end], data[end:]
        yield head + bytes([data[i] ^ (1 << rng.randrange(8))]) + data[i + 1 :]
        yield head + tail
        yield head + segment * rng.randrange(2, 6) + tail
        yield head + rng.randbytes(end - i) + tail
        yield head + data[rng.randrange(len(data)) :]
        yield head + b"\0" + segment + tail


def run(root, rows, verdicts):
    folder = root / "fuzz"
    folder.mkdir(exist_ok=True)
    manifest = folder / "probe.tsv"
    files = []
    with manifest.open("w", encoding="utf-8") as probe:
        for xsd, path, v, dp, family, kind, _ in rows:
            if kind not in {"valid", "foreign"} and path.parent.name != "dangl-opencde":
                continue
            for data in mutate(path.read_bytes()):
                file = folder / f"{len(files)}.xml"
                file.write_bytes(data)
                files.append((xsd, file))
                print(xsd, file, v, dp, family, "fuzz", sep="\t", file=probe)
    decisions = verdicts(root, manifest)
    with (folder / "cases.tsv").open("w", encoding="utf-8") as stream:
        for pair, decision in zip(files, decisions, strict=True):
            assert decision == "valid" or decision.startswith("invalid"), decision
            print(*pair, int(decision == "valid"), sep="\t", file=stream)
    print(len(files), "byte mutations,", decisions.count("valid"), "valid")


def check(root):
    cases = (root / "fuzz/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert cases
    for schema, group in groupby(cases, lambda line: line.split("\t")[0]):
        validator = gaeb.Schema(Path(schema))
        for line in group:
            _, file, valid = line.split("\t")
            raw = Path(file).read_bytes()
            doc = gaeb.Document(raw)
            assert doc.to_bytes() == raw
            errors = validator.validate(doc)
            assert (not errors) == (valid == "1"), (
                file,
                valid,
                [e.message for e in errors[:3]],
            )
            assert all(e.line and e.column and e.code for e in errors)
            if not doc.diagnostics:
                doc.check_rules()
