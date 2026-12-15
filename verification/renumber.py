"""GAEB 3.1 §§2.7.2–2.7.3, 3.2–3.4 §§4.2–4.3, tgBoQBkdn, tgRNoPart, tgRNoIndex."""

from itertools import groupby
from pathlib import Path

import bimrails_gaeb as gaeb
from lxml import etree as ET

# BVBS AVA 3.3 §§1.8, 1.15–1.16, 1.20–1.25 identify these references and indices.
PUBLISHED = (
    ("1.10.20.10", "9", "", "ok"),
    ("1.20", "21", "", "ok"),
    ("1.10.30.20", "21", "", "ok"),
    ("1.30.20.40", "41", "", "ok"),
    ("1.30.30.40", "40", "A", "ok"),
    ("2.1.1.20", "20", "0", "ok"),
    ("2.1.1.20.A", "20", "B", "ok"),
    ("2.1.1.9999.Z", "9999", "", "ok"),
    ("3.40", "41", "A", "ok"),
    ("1.20.20", "0010", "", "rule"),
    ("1.20.20", "9", "", "rule"),
    ("1.20", "10", "", "rule"),
    ("1.20", "9", "", "rule"),
    ("1.30.20.40", "30", "", "rule"),
    ("2.1.1.20.A", "20", "", "rule"),
    ("2.1.1.9999.Z", "10000", "", "rule"),
    ("3.40", "4A", "", "rule"),
    ("1.20", "21", "A", "xsd"),
    ("3.40", "40", "AB", "xsd"),
)
FLAT = (
    ("1", "A1", "", "ok"),
    ("1", "01", "", "ok"),
    ("1", "123", "", "rule"),
    ("1", "1", "A", "rule"),
    ("1", "Ä", "", "xsd"),
)


def xml(data):
    return ET.fromstring(data, ET.XMLParser(resolve_entities=False, no_network=True))


def flat(data):
    doc = xml(data)
    item = doc.find(".//{*}Itemlist/{*}Item")
    if item is None or item.find("{*}QtySplit/{*}Qty") is None:
        return None
    layout = doc.find(".//{*}BoQBkdn")
    layout.find("{*}Type").text = "Item"
    layout.find("{*}Num").text = "No"
    layout.find("{*}Length").text = "2"
    item.attrib.pop("RNoIndex", None)
    ns = f"{{{ET.QName(item).namespace}}}"
    ET.SubElement(item, ns + "QU").text = "m"
    text = item
    for name in ("Description", "CompleteText", "DetailTxt", "Text", "p", "span"):
        text = ET.SubElement(text, ns + name)
    text.text = "A"
    return ET.tostring(doc)


def upgrade(source, header):
    data = source.read_bytes()
    old, new = xml(data), xml(header.read_bytes())
    data = data.replace(
        ET.QName(old).namespace.encode(), ET.QName(new).namespace.encode(), 1
    )
    for tag in ("Version", "VersDate"):
        field = "{*}GAEBInfo/{*}" + tag
        before = f"<{tag}>{old.findtext(field)}</{tag}>"
        after = f"<{tag}>{new.findtext(field)}</{tag}>"
        data = data.replace(before.encode(), after.encode(), 1)
    return data


def inputs(rows, out):
    bvbs = next(path for _, path, *_ in rows if path.parent.name == "47")
    for xsd, path, v, phase, _, kind, valid in rows:
        if phase != "81" or not valid:
            continue
        if kind == "foreign" and path.parent.name in {"42", "66", "47"}:
            yield xsd, path, v, PUBLISHED
        if v == "3.4" and kind == "valid":
            adapted = out / "3.4.X81"
            adapted.write_bytes(upgrade(bvbs, path))
            yield xsd, adapted, v, PUBLISHED
        if kind == "branch" and (data := flat(path.read_bytes())):
            simple = out / f"{xsd.parent.name}-flat.X81"
            simple.write_bytes(data)
            yield xsd, simple, v, FLAT


def oz(node):
    parts = [p.get("RNoPart") for p in node.iterancestors("{*}BoQCtgy")]
    parts.reverse()
    parts.append(node.get("RNoPart"))
    if "RNoIndex" in node.attrib:
        parts.append(node.get("RNoIndex"))
    return ".".join(parts)


def start(node, part, index):
    tag = ET.QName(node).localname
    suffix = f' RNoIndex="{index}"' if index else ""
    return f'<{tag} ID="{node.get("ID")}" RNoPart="{part}"{suffix}>'.encode()


def proposals(source, version, cases):
    raw = source.read_bytes()
    elements = {oz(node): node for node in xml(raw).xpath("//*[@RNoPart]")}
    if cases == PUBLISHED:
        status = "rule" if version == "3.2" else "ok"
        cases = (*cases, ("2.1.1", "02", "", status))
    for path, number, index, status in cases:
        node = elements[path]
        before = start(node, node.get("RNoPart"), node.get("RNoIndex"))
        assert raw.count(before) == 1
        yield (
            node.get("ID"),
            number,
            index,
            status,
            raw.replace(before, start(node, number, index)),
        )


# GAEB 3.2–3.4 §§4.2.1, 5.2–5.3 and Beispiel 01 (2014-03-24).
# Only the call-off OZ changes. WICNo still identifies the framework position.
TIME = {
    "83Z": (
        *((prefix + ".0010", "0015", "", "ok") for prefix in ("40", "50", "60", "70")),
        ("40.0010", "0020", "", "oz.duplicate"),
        ("50.0010", "0025", "", "oz.order"),
    ),
    "86ZE": (
        *(
            (part, part[:-1] + "5", "", "ok")
            for part in ("0060", "0070", "0090", "0120", "0130")
        ),
        ("0060", "0070", "", "oz.duplicate"),
        ("0060", "0085", "", "oz.order"),
        ("0090", "0080", "", "oz.duplicate"),
        ("0120", "01234", "", "oz.position-width"),
        ("0150", "!", "", "xsd"),
    ),
}


def documents(rows, out):
    for xsd, path, v, edits in sorted(inputs(rows, out)):
        yield xsd, path, v, "81", edits
    examples = {
        p: file
        for _, file, _, p, _, kind, valid in rows
        if valid and kind == "foreign" and file.parent.name == "28"
    }
    for xsd, path, v, phase, _, kind, valid in rows:
        if not valid:
            continue
        if kind == "valid" and phase in TIME:
            src = out / f"{v}.X{phase}"
            src.write_bytes(upgrade(examples[phase], path))
            yield xsd, src, v, phase, TIME[phase]
        if path.parent.name == "sortsys" and phase in {"80", "87"}:
            # GAEB 3.3 §§3.3, 4.6.3: X80 is free, X87 permits amended supplements.
            if phase == "87":
                raw = path.read_bytes()
                offset = raw.rindex(b"<Qty>")
                path = out / "supplement.X87"
                path.write_bytes(
                    raw[:offset]
                    + b"<CONo>1</CONo><COStatus>Approved</COStatus>"
                    + raw[offset:]
                )
            yield xsd, path, v, phase, (("01.11", "12", "", "ok"),)


def run(root, rows, verdicts):
    out = root / "renumber"
    out.mkdir(exist_ok=True)
    probe = out / "probe.tsv"
    cases, checks = [], []
    with probe.open("w", encoding="utf-8") as stream:
        for xsd, src, version, phase, edits in documents(rows, out):
            print(xsd, src, version, phase, "Award", "source", sep="\t", file=stream)
            checks.append((src, True))
            for key, part, idx, status, data in proposals(src, version, edits):
                target = out / f"{len(cases)}.X{phase}"
                target.write_bytes(data)
                print(
                    xsd, target, version, phase, "Award", status, sep="\t", file=stream
                )
                checks.append((target, status != "xsd"))
                cases.append((xsd, src, key, part, idx, status, target))
    for (file, valid), answer in zip(checks, verdicts(root, probe), strict=True):
        assert (answer == "valid") == valid, (file, answer)
    assert len(cases) == 4 * (len(PUBLISHED) + 1) + 5 * len(FLAT) + 3 * 16 + 2
    with (out / "cases.tsv").open("w", encoding="utf-8") as stream:
        for row in cases:
            print(*row, sep="\t", file=stream)
    print(len(cases), "renumbering references checked with System.Xml")


def check(root):
    lines = (root / "renumber/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert lines
    for (xsd, src), cases in groupby(
        (row.split("\t") for row in lines), lambda r: tuple(r[:2])
    ):
        schema = gaeb.Schema(Path(xsd))
        raw = Path(src).read_bytes()
        doc = gaeb.Document(raw)
        assert (
            not doc.diagnostics and not doc.check_rules() and not schema.validate(doc)
        )
        for _, _, key, part, index, status, target in cases:
            try:
                changed = doc.renumber(schema, key, part, index or None)
            except ValueError as exc:
                assert status != "ok", target
                candidate = gaeb.Document(Path(target).read_bytes())
                assert bool(schema.validate(candidate)) == (status == "xsd"), target
                if status.startswith("oz."):
                    assert str(exc).startswith(status + " "), (target, exc)
            else:
                assert status == "ok", target
                assert changed.to_bytes() == Path(target).read_bytes(), target
                assert not changed.diagnostics and not changed.check_rules()
                assert not schema.validate(changed)
            assert doc.to_bytes() == raw
