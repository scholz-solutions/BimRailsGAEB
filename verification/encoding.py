"""UTF-16 witnesses for XML 1.0 §4.3.3 and Appendix F."""

import re
from itertools import groupby
from pathlib import Path
from xml.parsers.expat import ParserCreate

import bimrails_gaeb as gaeb

GENERATED = {
    ("3.1", "83"),
    ("3.3", "31"),
    ("3.3", "89"),
    ("3.4", "93"),
    ("3.4", "50.1"),
}
PUBLISHED = {("28", "84Z"), ("48", "84")}
MALFORMED = {"surrogate", "mismatch"}


def sources(rows):
    selected = {}
    for schema, path, version, phase, family, kind, valid in rows:
        key = (version if kind == "branch" else path.parent.name, phase)
        if valid and (
            (kind == "branch" and key in GENERATED)
            or (kind == "foreign" and key in PUBLISHED)
        ):
            selected.setdefault(key, (schema, path, version, phase, family))
    assert selected.keys() == GENERATED | PUBLISHED
    for key, fields in selected.items():
        data = fields[1].read_bytes().decode("utf-8-sig")
        body = re.sub(r"^<\?xml\s.*?\?>", "", data, flags=re.DOTALL)
        if key in GENERATED:
            body = body.replace("<ProgSystem>", "<ProgSystem>Größe 𐍈 ", 1)
            assert "Größe 𐍈" in body
        yield *fields, body


def utf16(text, endian, declared):
    declaration = "<?xml version='1.0' encoding='UTF-16'?>\r\n" if declared else ""
    return ("\ufeff" + declaration + text).encode("utf-16-" + endian)


def variants(body, phase):
    for endian in ("le", "be"):
        yield "plain", utf16(body, endian, False), body
        raw = utf16(body, endian, True)
        yield "declared", raw, body
        if phase in {"83", "84"}:
            for name in ("Date", "DP"):
                damaged = body.replace(f"<{name}>", f"<{name}>!", 1)
                yield name, utf16(damaged, endian, True), damaged
            wrong = "<?xml version='1.0' encoding='UTF-8'?>" + body
            yield "mismatch", utf16(wrong, endian, False), None
            high = b"\x00\xd8" if endian == "le" else b"\xd8\x00"
            yield "surrogate", raw[:2] + high + raw[2:], None


def offsets(data, reference):
    names = [
        s.split("\t")[0] for s in reference.read_text(encoding="utf-8").splitlines()
    ]
    wanted = set(names)
    parser = ParserCreate(namespace_separator=" ")
    parents = []
    actual = []
    positions = []

    def start(tag, _attrs):
        name = tag.rsplit(" ", 1)[-1]
        # GAEB Lib tgDimension/Length is decimal, tgBoQBkdn/Length is not.
        if name in wanted and (name != "Length" or parents[-1] == "Dimension"):
            positions.append(str(parser.CurrentByteIndex))
            actual.append(name)
        parents.append(name)

    parser.StartElementHandler = start
    parser.EndElementHandler = lambda _: parents.pop()
    parser.Parse(data, True)
    assert actual == names and positions, reference
    return ",".join(positions)


def location(data, kind):
    if kind not in {"Date", "DP"}:
        return 0, 0
    text = data.decode("utf-16").replace("\r\n", "\n").replace("\r", "\n")
    prefix = text[: text.index(f"<{kind}>")]
    return prefix.count("\n") + 1, len(prefix.rsplit("\n", 1)[-1]) + 1


def probes(rows):
    from check import canonical

    for schema, source, version, phase, family, body in sources(rows):
        if source.parent.name != "generated":
            assert canonical(source.read_bytes()) == canonical(body.encode()), source
        for kind, raw, expected in variants(body, phase):
            if expected is not None:
                assert canonical(raw) == canonical(expected.encode()), source
            yield schema, version, phase, family, kind, raw


def run(root, rows, verdicts):
    folder = root / "encoding"
    folder.mkdir(exist_ok=True)
    manifest = folder / "probe.tsv"
    files = []
    with manifest.open("w", encoding="utf-8") as out:
        for i, (schema, v, dp, family, kind, raw) in enumerate(probes(rows)):
            file = folder / f"{i}.xml"
            file.write_bytes(raw)
            row = schema, file, v, dp, family, kind
            files.append(row)
            print(*row, sep="\t", file=out)
    references = {}
    with (folder / "cases.tsv").open("w", encoding="utf-8") as out:
        for i, (row, answer) in enumerate(
            zip(files, verdicts(root, manifest), strict=True)
        ):
            kind = row[-1]
            data = row[1].read_bytes()
            valid = kind in {"plain", "declared"}
            assert answer.split("\t")[0] == ("valid" if valid else "invalid"), (
                row[1],
                answer,
            )
            schema = row[0]
            if valid:
                references[schema] = folder / "probe.tsv.data/decimals" / f"{i}.tsv"
            numbers = ("-", "-")
            if valid or kind == "Date":
                reference = references[schema]
                numbers = reference, offsets(data, reference)
            print(*row, int(valid), *location(data, kind), *numbers, sep="\t", file=out)
    print(len(files), "UTF-16 documents")


def unidentified(doc, file):
    assert doc.diagnostics, file
    try:
        _ = doc.phase
    except ValueError:
        return
    raise AssertionError(file)


def check(root):
    from check import canonical, check_decimals

    cases = (root / "encoding/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert cases
    for schema, group in groupby(cases, lambda line: line.split("\t")[0]):
        validator = gaeb.Schema(Path(schema))
        for line in group:
            _, file, v, dp, family, kind, valid, row, col, reference, positions = (
                line.split("\t")
            )
            raw = Path(file).read_bytes()
            doc = gaeb.Document(raw)
            assert doc.to_bytes() == raw, file
            if kind not in MALFORMED:
                assert canonical(doc.to_bytes()) == canonical(raw), file
            if kind in MALFORMED or kind == "DP":
                unidentified(doc, file)
            else:
                assert not doc.diagnostics, file
                assert (doc.version, doc.phase, doc.family) == (v, dp, family), file
                check_decimals(doc, Path(reference))
                assert [f.offset for f in doc.decimals] == list(
                    map(int, positions.split(","))
                ), file
            errors = validator.validate(doc)
            assert (not errors) == (valid == "1"), file
            assert all(e.line and e.column and e.code for e in errors), file
            if row != "0":
                assert (int(row), int(col)) in {(e.line, e.column) for e in errors}, (
                    file
                )
