"""UTF-16 X83. GAEB 3.3 tgPrjInfo introduces PrjID. OZ per §4.2."""

from itertools import product
from pathlib import Path
from xml.parsers.expat import ParserCreate

import bimrails_gaeb as gaeb
from conversion import PROJECT, header, rebase
from encoding import utf16
from tree_edits import fragments

KEY = "position_1_10"


def samples(source, target):
    text = source.read_text(encoding="utf-8-sig").split("?>", 1)[1].lstrip()
    loss = PROJECT.replace(b"<PrjID>", "<PrjID><!--𝄞-->".encode())
    project = "<PrjInfo><NamePrj>Höfe 𐍈</NamePrj>".encode() + loss
    raw = text.encode().replace(
        b"<Award>", project + b"<Cur>EUR</Cur></PrjInfo><Award>"
    )
    raw = raw.replace(b'RNoPart="01"', b'RNoPart="1"', 1)
    parts = fragments(raw)
    item = parts[KEY]
    assert b'RNoPart="11"' in item
    numbered = raw.replace(item, item.replace(b'RNoPart="11"', b'RNoPart="120"'))
    direct = rebase(raw, header(source), header(target))
    yield "source", raw
    yield "numbered", numbered
    yield "removed", numbered.replace(parts["position_1_9"], b"")
    yield "duplicate", raw.replace(item, item.replace(b'RNoPart="11"', b'RNoPart="10"'))
    yield "back", raw.replace(loss, b"")
    yield "invalid", direct
    yield "converted", direct.replace(loss, b"")


def bounds(raw):
    parser = ParserCreate()
    limits = []

    def start(name, _):
        if name == "PrjID":
            limits.append(parser.CurrentByteIndex)

    def end(name):
        if name == "PrjID":
            limits.append(parser.CurrentByteIndex + 2 * len("</PrjID>"))

    parser.StartElementHandler, parser.EndElementHandler = start, end
    parser.Parse(raw, True)
    first, last = limits
    return first, last


def selected(rows):
    return {
        v: (x, p)
        for x, p, v, h, _, k, valid in rows
        if h == "83"
        and valid
        and (
            (k == "foreign" and p.parent.name == "sortsys")
            or (v == "3.2" and k == "valid")
        )
    }


def run(root, rows, verdicts):
    inputs = selected(rows)
    out = root / "encoding_edits"
    out.mkdir(exist_ok=True)
    schema, source = inputs["3.3"]
    old, target = inputs["3.2"]
    probes = []
    cases = []
    for endian, declared in product(("le", "be"), (False, True)):
        folder = out / f"{endian}-{declared}"
        folder.mkdir(exist_ok=True)
        for name, data in samples(source, target):
            path = folder / name
            raw = utf16(data.decode(), endian, declared)
            path.write_bytes(raw)
            v = "3.2" if name in {"invalid", "converted"} else "3.3"
            probes.append((inputs[v][0], path, v, "83", "Award", name))
            if name == "source":
                cases.append((schema, old, folder, *bounds(raw)))
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for probe in sorted(probes):
            print(*probe, sep="\t", file=stream)
    expected = [p[-1] != "invalid" for p in sorted(probes)]
    assert (
        len(expected) == 28
        and [s == "valid" for s in verdicts(root, manifest)] == expected
    )
    with (out / "cases.tsv").open("w", encoding="utf-8") as stream:
        for case in cases:
            print(*case, sep="\t", file=stream)


def exact(doc, schema, path):
    assert doc.to_bytes() == path.read_bytes(), path
    assert not doc.diagnostics and not schema.validate(doc) and not doc.check_rules(), (
        path
    )


def check(root):
    cases = (root / "encoding_edits/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 4
    for line in cases:
        xsd, old_xsd, folder, start, end = line.split("\t")
        schema, old = gaeb.Schema(Path(xsd)), gaeb.Schema(Path(old_xsd))
        base = Path(folder)
        raw = (base / "source").read_bytes()
        doc = gaeb.Document(raw)
        exact(doc, schema, base / "source")
        assert old.validate(gaeb.Document((base / "invalid").read_bytes()))
        result = doc.convert("3.2")
        exact(result.document, old, base / "converted")
        (loss,) = result.losses
        assert not result.open and loss.reason and loss.path == "/GAEB/PrjInfo/PrjID"
        assert loss.offset == int(start) and loss.original == raw[int(start) : int(end)]
        back = result.document.convert_release("3.3", "2021-05")
        assert not back.open and not back.losses
        exact(back.document, schema, base / "back")
        duplicate = gaeb.Document((base / "duplicate").read_bytes())
        assert not schema.validate(duplicate)
        assert any(e.code == "oz.duplicate" for e in duplicate.check_rules())
        try:
            doc.renumber(schema, KEY, "10")
        except ValueError as exc:
            assert "oz.duplicate" in str(exc)
        else:
            raise AssertionError("duplicate OZ accepted")
        numbered = doc.renumber(schema, KEY, "120")
        exact(numbered.remove(schema, "position_1_9"), schema, base / "removed")
        exact(numbered, schema, base / "numbered")
        assert doc.to_bytes() == raw
    print(len(cases), "UTF-16 version conversions and OZ edits")
