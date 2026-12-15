"""Reproducible byte mutations of every release and every external sample."""

import random
from itertools import chain, groupby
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


def declarations(data):
    # XML 1.0 §§2.8–2.9, 4.3.3. The generated body is UTF-8 without a declaration.
    assert data.startswith(b"<GAEB") and data.isascii()
    for prefix in (
        b'<?xml version="1.0"?>',
        b"\xef\xbb\xbf<?xml version='1.0' encoding='utf-8' standalone='yes'?>",
        b'<?xml version="1.0"\r\n standalone="no"?>',
        b'<?xml version="1.0" encoding="US-ASCII"?>',
        b'<?xml version="1.0" encoding="ISO-8859-1"?>',
        b'<?xml-stylesheet type="text/xsl"?>',
        b'<?xml version="1.1"?>',
        b'<?xml version="2.0"?>',
        b"\xef\xbb\xbf<?xml version='1.1'?>",
        b'<?xml version="1.0" encoding="UTF-16"?>',
        b'<?xml version="1.0" encoding="unknown"?>',
        b'<?xml version="1.0" standalone="invalid"?>',
        b'<?xml version="1.0"\r\n standalone="YES"?>',
        b'<?xml\tversion="1.0"?>',
        b'<?xml\nversion="1.0"?>',
        b"<?xml\rversion='1.0' encoding='UTF-8'?>",
        b'\xef\xbb\xbf<?xml\r\nversion="1.0" standalone="no"?>',
        b'<?xml\tversion="1.0" standalone="invalid"?>',
        b'<?xml\nversion="1.1"?>',
        b'<?xml\rversion="1.0" encoding="unknown"?>',
        b'<?xml\nencoding="UTF-8" version="1.0"?>',
    ):
        yield prefix + data


def run(root, rows, verdicts):
    folder = root / "fuzz"
    folder.mkdir(exist_ok=True)
    manifest = folder / "probe.tsv"
    files = []
    covered = set()
    with manifest.open("w", encoding="utf-8") as probe:
        for xsd, path, v, dp, family, kind, _ in rows:
            if kind not in {"valid", "foreign"} and path.parent.name != "dangl-opencde":
                continue
            raw = path.read_bytes()
            samples = mutate(raw)
            if kind == "valid" and v not in covered:
                covered.add(v)
                samples = chain(samples, declarations(raw))
            for data in samples:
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
