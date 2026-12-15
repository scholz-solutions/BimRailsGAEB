"""Item 1–10. GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3."""

from lxml import etree as ET

TEXT = "<Description><CompleteText><DetailTxt><Text><p><span>A</span></p></Text></DetailTxt></CompleteText></Description>"
QTY, UNIT = "<Qty>1.000</Qty>", "<QU>m</QU>"
FULL = QTY + UNIT + TEXT
LEAD = "<SumDescr>Yes</SumDescr>"
PART = f"<SubDescr><SubDNo>1</SubDNo>{TEXT}</SubDescr>"
EXPECTED = {
    "req-none": ["item.quantity", "item.unit", "item.description"],
    "req-quantity": ["item.quantity"],
    "req-unit": ["item.unit"],
    "req-description": ["item.description"],
    "req-free": [],
    "req-lump": [],
    "req-lead": ["item.sub-description"],
    "req-repeat": [],
    "req-performance": [],
    "req-short": [],
    "req-identical": [],
    "req-unused": [],
    "req-new": ["item.quantity", "item.description"],
    "req-modified": ["item.description"],
    "req-change": [],
    "req-change-wrong": ["item.change-status"],
    "req-main": [],
    "req-complete": [],
    "req-without-number": [],
    "req-double-ref": [],
}
VALID = EXPECTED.keys() - {"req-without-number", "req-double-ref"}


def positions(phase):
    if phase == "81":
        yield "req-none", "", ""
        yield "req-quantity", "", UNIT + TEXT
        yield "req-unit", "", QTY + TEXT
        yield "req-description", "", QTY + UNIT
        yield "req-free", "", "<QtyTBD>Yes</QtyTBD>" + UNIT + TEXT
        yield "req-lump", "", "<LumpSumItem>Yes</LumpSumItem><QU>psch</QU>" + TEXT
        yield "req-lead", "", FULL + LEAD
        base = f'<Item ID="base" RNoPart="1"><RefDescr>Ref</RefDescr>{FULL}{LEAD}{PART}</Item>'
        repeat = '<RefDescr>Rep</RefDescr><RefRNo IDRef="base"/>'
        perf = f'<PerfDescr ID="perf"><PerfNo>1</PerfNo><PerfLbl>A</PerfLbl>{TEXT}</PerfDescr>'
        ref = '<RefPerfNo IDRef="perf"/>'
        yield "req-repeat", base, repeat + FULL + LEAD
        yield "req-performance", perf, ref + FULL
        yield "req-double-ref", perf + base, repeat + ref + FULL
    if phase == "85":
        yield "req-short", "", UNIT
        yield "req-identical", "", UNIT + "<AlterBidStatus>Identical</AlterBidStatus>"
        yield "req-unused", "", UNIT + "<AlterBidStatus>N/A</AlterBidStatus>"
        yield "req-new", "", UNIT + "<AlterBidStatus>New</AlterBidStatus>"
        yield (
            "req-modified",
            "",
            QTY + UNIT + "<AlterBidStatus>Modified</AlterBidStatus>",
        )
    if phase in {"83", "84", "86"}:
        # GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3–3.4 §4.6.3 and tgCONo.
        status = {"83": "Filed", "84": "Offered", "86": "Approved"}[phase]
        yield "req-change", "", f"<CONo>1</CONo><COStatus>{status}</COStatus>" + FULL
        yield "req-change-wrong", "", "<CONo>1</CONo><COStatus>Recog</COStatus>" + FULL
        yield "req-main", "", "<CONo>0</CONo><COStatus>Recog</COStatus>" + FULL
        yield "req-complete", "", "<CONo>999</CONo><COStatus>Recog</COStatus>" + FULL
        yield "req-without-number", "", f"<COStatus>{status}</COStatus>" + FULL


def variants(cases, root):
    for xsd, source, version, phase, family, kind in cases:
        if kind != "valid" or phase not in {"81", "83", "84", "85", "86"}:
            continue
        if phase == "84" and xsd.parent.name not in {"32", "39"}:
            continue
        doc = ET.parse(source, ET.XMLParser(no_network=True, resolve_entities=False))
        award = doc.find("{*}Award")
        for previous in award.findall("{*}BoQ"):
            award.remove(previous)
        data = ET.tostring(doc)
        for name, prior, content in positions(phase):
            boq = (
                '<BoQ ID="bill"><BoQInfo><Name>A</Name><LblBoQ>A</LblBoQ><OutlCompl>AllTxt</OutlCompl>'
                "<BoQBkdn><Type>Item</Type><Length>2</Length><Num>Yes</Num></BoQBkdn>"
                f'</BoQInfo><BoQBody><Itemlist>{prior}\n<Item ID="req" RNoPart="2">{content}</Item>'
                "</Itemlist></BoQBody></BoQ>"
            )
            path = root / "generated" / f"{source.stem}-{name}.xml"
            path.write_bytes(data.replace(b"</Award>", boq.encode() + b"</Award>"))
            yield xsd, path, version, phase, family, name


def missing(item, phase):
    ns = ET.QName(item).namespace
    tags = {
        ET.QName(n).localname
        for n in item
        if isinstance(n.tag, str) and ET.QName(n).namespace == ns
    }
    if phase != "84":
        if tags.isdisjoint({"Qty", "QtyTBD", "LumpSumItem"}):
            yield "item.quantity"
        if "QU" not in tags:
            yield "item.unit"
        if "Description" not in tags:
            yield "item.description"
    if "SumDescr" in tags and tags.isdisjoint({"RefRNo", "SubDescr"}):
        yield "item.sub-description"


def additional(path, phase, kind):
    if phase not in {"80", "81", "82", "83", "84", "85", "86"} or kind not in {
        "branch",
        "lexical",
        "foreign",
    }:
        return
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    allowed = {
        "83": {"Filed"},
        "84": {"Offered"},
        "86": {"Withdrawn", "Rejected", "ObjToRecj", "FormAckn", "Approved"},
    }
    for item in tree.findall(".//{*}Itemlist/{*}Item"):
        if phase == "85" and item.findtext("{*}AlterBidStatus") not in {
            "New",
            "Modified",
        }:
            continue
        yield from missing(item, phase)
        number = item.findtext("{*}CONo", "").strip()
        status = item.findtext("{*}COStatus")
        if (
            phase in allowed
            and status
            and number.isdecimal()
            and 0 < int(number) < 999
            and status not in allowed[phase]
        ):
            yield "item.change-status"
