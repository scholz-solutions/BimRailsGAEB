"""GAEB §7.2.2, 3.3/2021 §7.5, 3.3/2023 and 3.4 §7.6. REB 23.003 §2.2.5."""

import base64
import re
from itertools import chain

import embedded
from lxml import etree as ET
from measurements import row
from reb_editions import document

# tgQDetermItem only permits QTakeoff and CtlgAssign, even in GAEB 3.4.
VALID = {
    "takeoff-address",
    "takeoff-duplicate",
    "takeoff-method",
    "takeoff-reference",
    "takeoff-embedded",
    "takeoff-name",
    "takeoff-data",
    "takeoff-bits",
    "takeoff-pad-bits",
    "takeoff-padding",
}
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
    "takeoff-embedded": [],
    "takeoff-reference": [],
    "takeoff-legacy": [],
    "takeoff-foreign": [],
    "takeoff-name": ["measurement.attachment-name"],
    "takeoff-data": ["measurement.attachment-data"],
    "takeoff-bits": ["measurement.attachment-data"],
    "takeoff-pad-bits": ["measurement.attachment-data"],
    "takeoff-padding": ["measurement.attachment-data"],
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


def attachments(template, root, xsd):
    # GAEB 3.3/2023 and 3.4 §7.4. Two references may share a single attachment.
    title = "Musterzeichnung.jpg"
    lines = [row(key, f"*#Bild {title}") for key in ("0001A0", "0001B0")]
    source = document(template, 2009, {1: lines})

    def embed(data, *, copies=1, ns=""):
        entry = f"<Attachment><Name>{title}</Name><Type>jpg</Type><Data>{data}</Data></Attachment>"
        entries = f"<CtlgAttachment{ns}>{entry * copies}</CtlgAttachment>"
        return source.replace("</BoQ>", entries + "</BoQ>")

    yield "reference", source
    schema = ET.parse(xsd)
    if schema.find(".//{*}element[@name='CtlgAttachment']") is None:
        yield "legacy", embed("!", copies=2)
        return
    image = (root / "files/59" / title).read_bytes()
    encoded = base64.encodebytes(image).decode()
    yield "embedded", embed(encoded)
    sample = ET.parse(next((root / "files/49").glob("*.X86")))
    single = next(
        i.text
        for i in sample.iter("{*}image")
        if i.text.endswith("=") and not i.text.endswith("==")
    )
    yield "name", embed(single, copies=2)
    yield "data", embed("file:///Musterzeichnung.jpg")
    yield "bits", embed("AB==")
    yield "pad-bits", embed("AAF=")
    yield "padding", embed("AA==AA==")
    yield "foreign", embed("!", copies=2, ns=' xmlns="urn:other"')


def attachment_codes(tree, ns):
    release = tree.findtext("g:GAEBInfo/g:VersDate", namespaces=ns)
    if release not in {"2023-01", "2026-09"}:
        return
    names = set()
    for entry in tree.findall("g:QtyDeterm/g:BoQ/g:CtlgAttachment/g:Attachment", ns):
        name = entry.findtext("g:Name", namespaces=ns)
        if name in names:
            yield "measurement.attachment-name"
        names.add(name)
        data = "".join(entry.findtext("g:Data", namespaces=ns).split())
        try:
            canonical = base64.b64encode(base64.b64decode(data, validate=True)).decode()
        except ValueError:
            canonical = None
        if data != canonical:
            yield "measurement.attachment-data"


def variants(cases, root):
    out = root / "takeoffs"
    out.mkdir(exist_ok=True)
    for xsd, path, v, h, family, kind in cases:
        if h == "31" and kind == "valid":
            template = path.read_text(encoding="utf-8")
            samples = chain(standalone(template, v), attachments(template, root, xsd))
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
    if family not in {"QtyDeterm", "Award", "Invoice"}:
        return
    raw = path.read_bytes()
    if b"QTakeoff" not in raw and b"CtlgAttachment" not in raw:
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
    if family == "QtyDeterm":
        yield from attachment_codes(tree, ns)


def locations(doc, kind, issues):
    if kind not in EXPECTED or not issues:
        return
    tag = {
        "takeoff-method": "<BoQInfo>",
        "takeoff-name": "<Name>",
        "takeoff-data": "<Data>",
        "takeoff-bits": "<Data>",
        "takeoff-pad-bits": "<Data>",
        "takeoff-padding": "<Data>",
        "takeoff-address": "<QTakeoff ",
        "takeoff-duplicate": "<QTakeoff ",
        "takeoff-bvbs": "<BVBS:Explanation>Äusnahme",
    }.get(kind, "<q:Explanation ")
    xml = doc.to_bytes().decode()
    before = xml.rsplit(tag, 1)[0]
    expected = before.count("\n") + 1, len(before.rsplit("\n", 1)[-1]) + 1
    sites = []
    if kind == "takeoff-bvbs":
        for node in re.finditer(r'<BoQCtgy [^>]+RNoPart="0[0-9]+">', xml):
            prefix = xml[: node.start()]
            sites.append((prefix.count("\n") + 1, len(prefix.rsplit("\n", 1)[-1]) + 1))
    assert [(issue.line, issue.column) for issue in issues] == [*sites, expected]
