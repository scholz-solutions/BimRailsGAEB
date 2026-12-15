"""GAEB §7.2.2, 3.3/2021 §7.5, 3.3/2023 and 3.4 §7.6. REB 23.003 §2.2.5."""

import re

import embedded
from lxml import etree as ET
from measurements import row
from reb_editions import document

# tgQDetermItem only permits QTakeoff and CtlgAssign, even in GAEB 3.4.
VALID = {"takeoff-address", "takeoff-duplicate", "takeoff-method"}
EXPECTED = {
    "takeoff-address": ["measurement.address"],
    "takeoff-duplicate": ["measurement.duplicate"],
    "takeoff-method": ["measurement.method"],
    "takeoff-bvbs": ["measurement.explanation"],
    "takeoff-prefix": ["measurement.explanation"],
    "takeoff-comment": ["measurement.comment"],
    "takeoff-long": ["measurement.length"],
    "takeoff-56": [],
    "takeoff-short": [],
    "takeoff-other": [],
}


def extension(data, text, prefix="q", namespace="BVBS"):
    name = f"{prefix}:Explanation"
    tag = f'<{name} xmlns:{prefix}="{namespace}">{text}</{name}>'
    return data.replace("</QDetermItem>", tag + "</QDetermItem>", 1)


def standalone(template, version):
    def make(address, mark=" ", short="Kabel AB-"):
        return row(address, f"{mark}{short:<9}       9110=")

    base = make("0001A0")
    yield "address", document(template, 1979, {1: [make("0 01A0")]})
    yield "duplicate", document(template, 2009, {1: [base], 2: [make("   1A0")]})
    sample = document(template, 2009, {1: [base]})
    yield "prefix", extension(sample, "Kabel AB+ZT 18-45")
    yield "other", extension(sample, "ignored", "BVBS", "urn:other")
    if version != "3.2":
        comment = document(template, 2009, {1: [make("0001A0", "*")]})
        yield "comment", extension(comment, "Kabel AB-ZT 18-45")
    short = document(template, 2009, {1: [make("0001A0", short="Öl")]})
    yield "short", extension(short, "Öl")
    title = "Dämmfläche"
    data = document(template, 2009, {1: [make("0001A0", short=title[:9])]})
    yield "56", extension(data, title.ljust(56, "ö"))
    yield "long", extension(data, title.ljust(57, "ö"))


def variants(cases, root):
    out = root / "takeoffs"
    out.mkdir(exist_ok=True)
    for xsd, path, v, h, family, kind in cases:
        if h == "31" and kind == "valid":
            samples = standalone(path.read_text(encoding="utf-8"), v)
        elif kind == "foreign" and path.parent.name == "bvbs-explanation":
            data = path.read_text(encoding="utf-8")
            assert data.count("<BVBS:Explanation>") == 17
            samples = [
                ("bvbs", data.replace(">Ausnahme mit 25 %", ">Äusnahme mit 25 %"))
            ]
        elif h in {"80", "89"} and kind == "foreign" and path.parent.name == "sortsys":
            data = embedded.attached(root / "files", h).decode()
            samples = [
                ("method", re.sub("<QtyDetermInfo>.*?</QtyDetermInfo>", "", data)),
                ("prefix", extension(data, "Kabel AB-ZT 18-45")),
            ]
        else:
            continue
        for label, xml in samples:
            target = out / f"{xsd.stem}-{label}.X{h}"
            target.write_bytes(xml.encode())
            yield xsd, target, v, h, family, f"takeoff-{label}"


def additional(path, family, kind):
    if kind not in {"branch", "lexical", "lump-partial", "lump-excess", "foreign"}:
        return
    if (
        family not in {"QtyDeterm", "Award", "Invoice"}
        or b"QTakeoff" not in path.read_bytes()
    ):
        return
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    ns = {"g": ET.QName(tree.getroot()).namespace}
    lines = tree.findall(
        f"g:{family}/g:BoQ//g:Itemlist/g:Item/g:QtyDeterm/g:QDetermItem/g:QTakeoff", ns
    )
    if lines and tree.find(".//g:QtyDetermInfo/g:MethodDescription", ns) is None:
        yield "measurement.method"
    seen = set()
    for line in lines:
        key = line.get("Row")[69:75].lstrip().upper()
        if not re.fullmatch(r"[0-9]{1,4}[A-Z][0-9]", key):
            yield "measurement.address"
        elif key.zfill(6) in seen:
            yield "measurement.duplicate"
        seen.add(key.zfill(6))


def locations(doc, kind, issues):
    if kind not in EXPECTED or not issues:
        return
    tag = {
        "takeoff-method": "<BoQInfo>",
        "takeoff-address": "<QTakeoff ",
        "takeoff-duplicate": "<QTakeoff ",
        "takeoff-bvbs": "<BVBS:Explanation>Äusnahme",
    }.get(kind, "<q:Explanation ")
    before = doc.to_bytes().decode().rsplit(tag, 1)[0]
    expected = before.count("\n") + 1, len(before.rsplit("\n", 1)[-1]) + 1
    assert [(issue.line, issue.column) for issue in issues] == [expected]
