"""GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 Description 1–2."""

import invoices
from lxml import etree as ET

EXPECTED = {
    "text-both": [],
    "text-owner": ["text.owner"],
    "text-bidder": ["text.bidder"],
    "text-legacy-label": [],
    "text-label": ["text.label"],
    "text-shared-label": ["text.label"],
    "text-scope": [],
    "text-bidder-only": ["text.short-bidder"],
    "text-outline": [],
    "text-wrong-flag": ["text.outline"],
    "text-short": [],
    "text-short-flag": ["text.short"],
    "text-short-bidder": ["text.short-bidder"],
}
MARKED = {"80", "81", "82", "83", "85", "86"}


def complement(label, role):
    return (
        f'<TextComplement MarkLbl="{label}" Kind="{role}">'
        "<ComplCaption><span>A</span></ComplCaption>"
        "<ComplBody><span>B</span></ComplBody>"
        "<ComplTail><span>C</span></ComplTail></TextComplement>"
    )


def samples(version):
    a, b = "<ComplTSA>Yes</ComplTSA>", "<ComplTSB>Yes</ComplTSB>"
    owner, bidder = complement("1", "Owner"), complement("2", "Bidder")
    yield "text-both", a + b, owner + bidder, ""
    yield "text-owner", b, owner + bidder, ""
    yield "text-bidder", a, owner + bidder, ""
    duplicate = complement("+01", "Bidder")
    if version == "3.1":
        yield "text-legacy-label", a + b, owner + duplicate, ""
    else:
        yield "text-label", a + b, owner + f"<Text><p>{duplicate}</p></Text>", ""
        yield "text-short-bidder", a, "", bidder
        yield (
            "text-shared-label",
            a + b,
            complement("1", "Bidder"),
            complement("+01", "Owner"),
        )
        yield "text-scope", a + b, bidder, owner
        yield "text-bidder-only", None, "", bidder
    # Description 2 names ComplTSB in 3.1, ComplTSA from 3.2 onward.
    good, bad = (b, a) if version == "3.1" else (a, b)
    yield "text-outline", good, "", owner
    yield "text-wrong-flag", bad, "", owner
    yield "text-short", None, "", owner
    yield "text-short-flag", None, "", owner


def bills(cases, root):
    for xsd, path, version, phase, family, kind in cases:
        if kind in {"category-zero", "embedded"}:
            yield xsd, version, phase, family, path.read_bytes()
    for _, xsd, version, phase, _, raw in invoices.originals(root):
        yield xsd, version, phase, "Invoice", raw


def replace(desc, test, flags, detail, short):
    outline = ""
    if short:
        mark = "" if test == "text-short-flag" else "<OutlTSA>Yes</OutlTSA>"
        outline = f"<OutlineText>{mark}<OutlTxt>{short}</OutlTxt></OutlineText>"
    content = (
        outline
        if flags is None
        else f"<CompleteText>{flags}<DetailTxt>{detail}</DetailTxt>{outline}</CompleteText>"
    )
    ns = ET.QName(desc).namespace
    desc[:] = ET.fromstring(f'<Description xmlns="{ns}">{content}</Description>')


def variants(cases, root):
    for xsd, version, phase, family, raw in bills(cases, root):
        tree = ET.fromstring(raw, ET.XMLParser(no_network=True, resolve_entities=False))
        first, *rest = tree.findall(".//{*}BoQ//{*}Item/{*}Description")
        if family != "Award":
            # BVBS AVA X81 repeats MarkLbl across different positions.
            replace(rest[0], "text-short", None, "", complement("1", "Owner"))
        for test, flags, detail, short in samples(version):
            if family != "Award" and test not in {
                "text-shared-label",
                "text-scope",
                "text-bidder-only",
            }:
                continue
            replace(first, test, flags, detail, short)
            target = root / "generated" / f"{version}-{phase}-{test}.xml"
            target.write_bytes(ET.tostring(tree, encoding="utf-8"))
            yield xsd, target, version, phase, family, test


# 3.2 §4.6.15, 3.3/3.4 §4.6.16. MarkLbl is xs:integer.
def codes(desc, v, ph, ns):
    xpath = desc.xpath
    labels = set()
    for group in xpath(
        "(g:CompleteText/g:DetailTxt | .//g:OutlineText/g:OutlTxt)[.//g:TextComplement]",
        namespaces=ns,
    ):
        entries = group.xpath(".//g:TextComplement", namespaces=ns)
        short = ET.QName(group).localname == "OutlTxt"
        if ph in MARKED:
            yield from markers(desc, short, {n.get("Kind") for n in entries}, v, ns)
        if v == "3.1":
            continue
        for n in entries:
            if short and n.get("Kind") == "Bidder":
                yield "text.short-bidder"
            label = int(n.get("MarkLbl"))
            if label in labels:
                yield "text.label"
            labels.add(label)


def markers(desc, short, kinds, v, ns):
    complete = desc.find("g:CompleteText", ns)
    if complete is None:
        if desc.findtext("g:OutlineText/g:OutlTSA", namespaces=ns) != "Yes":
            yield "text.short"
        return
    owner = complete.findtext("g:ComplTSA", namespaces=ns) == "Yes"
    bidder = complete.findtext("g:ComplTSB", namespaces=ns) == "Yes"
    if short:
        if not (bidder if v == "3.1" else owner):
            yield "text.outline"
    else:
        if "Owner" in kinds and not owner:
            yield "text.owner"
        if "Bidder" in kinds and not bidder:
            yield "text.bidder"


def additional(path, version, phase, family, kind):
    if (
        family not in {"Award", "Invoice", "ElementalCosting"}
        or kind in EXPECTED
        or kind in {"truncated", "entity", "utf8"}
    ):
        return
    tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
    ns = {"g": ET.QName(tree.getroot()).namespace}
    for desc in tree.xpath(
        f"/g:GAEB/g:{family}/g:BoQ//g:Description[.//g:TextComplement]", namespaces=ns
    ):
        yield from codes(desc, version, phase, ns)


def location(xml, code):
    tag = {
        "oz.leading-zero": "<BoQCtgy ",
        "text.outline": "<OutlTxt>",
        "text.short": "<OutlTxt>",
        "text.short-bidder": '<TextComplement MarkLbl="2"',
        "text.label": '<TextComplement MarkLbl="+01"',
    }.get(code, "<DetailTxt>")
    prefix = xml[: xml.index(tag)]
    return prefix.count("\n") + 1, len(prefix.rsplit("\n", 1)[-1]) + 1
