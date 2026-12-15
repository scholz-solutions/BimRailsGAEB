"""GAEB 3.1 §4.3, 3.2–3.4 §3.3 and §5.1, BVBS Texterstellung 3.3 §§2.1–2.13."""

from pathlib import Path

import bimrails_gaeb as gaeb
from lxml import etree as ET
from profiles import entries
from reach import XSI_TYPE

DATE, PROGRAM = "2026-11-17", "AVA Prüfung & Partner 1.2"
KEY = "a6371bdd-7fdc-4b7e-a88c-109205ede7cb"


def fields(words):
    return frozenset(words.split())


PRICES = fields(
    "Totals UP UP110 UPComp1 UPComp2 UPComp3 UPComp4 UPComp5 UPComp6 IT "
    "DiscountPcnt UPFrom UPAvg UPTo UPWgFrom UPWgAvg UPWgTo PriceInfo "
    "TimeQu Markup ITMarkup CashDiscount PredQty BillQty"
)
KEEP = fields(
    "NamePrj LblPrj PrjID Name LblBoQ BoQBkdn LblTx QU Qty QtySplit MarkupType "
    "MarkupSubQty QtyTBD SubDNo CompleteText OutlineText UPBkdn NoUPComps UPSpec"
)


def xml(data):
    return ET.fromstring(data, ET.XMLParser(resolve_entities=False, no_network=True))


def name(node):
    return ET.QName(node).localname


def snapshot(node):
    return (
        name(node),
        dict(node.attrib),
        (node.text or "").strip(),
        [(snapshot(c), (c.tail or "").strip()) for c in node if isinstance(c.tag, str)],
    )


def priced(doc):
    ns = ET.QName(doc).namespace
    item = doc.find(".//{*}Item")
    markup = doc.find(".//{*}MarkupItem")
    item.getparent()[:] = [item, markup]
    for n, keep in (
        (item, "QtyTBD Qty QU VAT Description SumDescr SubDescr"),
        (markup, "MarkupType Description"),
        (item.find("{*}SubDescr"), "SubDNo Description QtySpec Qty QU UPSpec"),
    ):
        n[:] = [e for e in n if name(e) in PRICES or name(e) in keep.split()]
        n.attrib.pop("RNoIndex", None)
    markup.set("RNoPart", "2")
    markup.find("{*}MarkupType").text = "AllInCat"
    doc.find(".//{*}BoQBkdn/{*}Type").text = "Item"
    unit = item.find("{*}QU")
    if unit.get(XSI_TYPE) is None:
        unit.text = "m"
    item.find("{*}Qty").text = "1234.560"
    item.find("{*}UP").text = "734.191"
    item.find("{*}SubDescr/{*}Qty").text = "1.230"
    for d in doc.iterfind(".//{*}Description"):
        if not len(d):
            ET.SubElement(
                ET.SubElement(d, f"{{{ns}}}CompleteText"), f"{{{ns}}}DetailTxt"
            )
    info = doc.find(".//{*}AwardInfo")
    info.remove(info.find("{*}MastAgrInfo"))
    ET.SubElement(doc.find("{*}GAEBInfo"), f"{{{ns}}}ProgSystem").text = "Old 0.0"
    return ET.tostring(doc)


def retained(doc):
    tags = ("BoQ", "BoQCtgy", "Item", "MarkupItem", "SubDescr")
    for n in doc.iter():
        if not isinstance(n.tag, str):
            continue
        if name(n) in tags:
            yield name(n), dict(n.attrib)
        if name(n) not in KEEP:
            continue
        if (
            name(n) == "Qty"
            and name(n.getparent()) == "Item"
            and n.getparent().find("{*}QtyTBD") is not None
        ):
            continue
        yield [
            (name(c), dict(c.attrib), c.text, None if c is n else c.tail)
            for c in n.iter()
            if isinstance(c.tag, str)
        ]


def published(doc):
    # GAEB 2008-001 X83 adds a unit-price breakdown request absent in X81.
    for n in doc.iter():
        if isinstance(n.tag, str):
            if name(n) in {"BoQ", "BoQCtgy", "Item", "MarkupItem"}:
                yield name(n), dict(n.attrib)
            if name(n) in KEEP - {"UPBkdn", "NoUPComps"}:
                yield name(n), "".join(t.strip() for t in n.itertext())


def derive(source):
    data = source.read_bytes()
    old = xml(data)
    doc = gaeb.Document(data)
    # GAEB 3.2–3.4 §4.6.1. The two 3.1 schemas have no AwardInfo/BoQID.
    key = old.findtext("{*}Award/{*}AwardInfo/{*}BoQID")
    args = {}
    if doc.version != "3.1" and not key:
        pending = doc.derive("83", DATE, PROGRAM)
        assert any("BoQID" in e.message for e in pending.open), source
        args["boq_id"] = key = KEY
    result = doc.derive("83", DATE, PROGRAM, **args)
    other = doc.derive("83", DATE, PROGRAM, **args)
    assert doc.to_bytes() == data, source
    assert other.document.to_bytes() == result.document.to_bytes(), source
    out = xml(result.document.to_bytes())
    # GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2.
    header = {name(e): e.text for e in out.find("{*}GAEBInfo")}
    assert header == {
        "Version": doc.version,
        "VersDate": old.findtext("{*}GAEBInfo/{*}VersDate"),
        "Date": DATE,
        "ProgSystem": PROGRAM,
    }, source
    assert out.findtext("{*}Award/{*}DP") == "83", source
    assert out.findtext("{*}Award/{*}AwardInfo/{*}BoQID") == key, source
    assert not PRICES.intersection(
        name(n) for n in out.iter() if isinstance(n.tag, str)
    ), source
    assert not out.xpath(
        "//*[local-name()='Item'][*[local-name()='QtyTBD']]/*[local-name()='Qty']"
    ), source
    assert list(retained(old)) == list(retained(out)), source
    if source.parent.name in {"34", "42"} and source.stem.endswith("-001"):
        reference = xml(source.with_suffix(".X83").read_bytes())
        assert list(published(out)) == list(published(reference)), source
    return result, args.get("boq_id", "-")


def inputs(root, rows, out):
    targets = {x.parent: x for x, _, h, _, _ in entries(root / "files") if h == "83"}
    for x, p, v, h, _, kind, valid in rows:
        if h not in {"81", "82"} or kind not in {"branch", "valid", "foreign"}:
            continue
        doc = xml(p.read_bytes())
        if v == "3.1" and doc.findtext("{*}GAEBInfo/{*}VersDate") == "2007-06":
            x = targets[x.parent.with_name("39")]
        yield targets[x.parent], p, v, h, kind, valid
        if kind == "branch" and doc.find(".//{*}Item/{*}UP") is not None:
            src = out / p.name
            src.write_bytes(priced(doc))
            yield targets[x.parent], src, v, h, "priced", True
            yield x, src, v, h, "input", True
            bad = src.with_suffix(".bad")
            bad.write_bytes(
                src.read_bytes().replace(
                    b"<DP>" + h.encode() + b"</DP>", b"<DP>00</DP>"
                )
            )
            yield x, bad, v, h, "invalid", False


def run(root, rows, verdicts):
    out = root / "tender"
    out.mkdir(exist_ok=True)
    cases = sorted(inputs(root, rows, out))
    manifest = out / "probe.tsv"
    results = []
    with manifest.open("w", encoding="utf-8") as stream:
        for i, (x, p, v, h, kind, valid) in enumerate(cases):
            dst, key, pending = p, "-", False
            if kind not in {"input", "invalid"}:
                result, key = derive(p)
                dst = out / f"{i}.X83"
                dst.write_bytes(result.document.to_bytes())
                pending = bool(result.open)
                if kind == "priced":
                    assert not result.open, p
            print(x, dst, v, h, p, kind, sep="\t", file=stream)
            results.append((x, p, dst, v, h, kind, valid, key, pending))
    answers = verdicts(root, manifest)
    with (out / "cases.tsv").open("w", encoding="utf-8") as stream:
        for row, answer in zip(results, answers, strict=True):
            x, p, dst, v, h, kind, valid, key, pending = row
            expected = valid if kind in {"input", "invalid"} else not pending
            assert (answer == "valid") == expected, (p, answer)
            if kind in {"priced", "foreign"}:
                assert answer == "valid", (p, answer)
            print(x, p, dst, v, h, kind, answer == "valid", key, sep="\t", file=stream)
    assert sum(c[4] == "priced" for c in cases) >= 10
    print(len(cases), "tender cases checked with System.Xml")


def check(root):
    last = None
    for line in (root / "tender/cases.tsv").read_text(encoding="utf-8").splitlines():
        x, p, dst, _, _, kind, verdict, key = line.split("\t")
        if last != x:
            schema, last = gaeb.Schema(Path(x)), x
        if kind in {"input", "invalid"}:
            doc = gaeb.Document(Path(p).read_bytes())
            if kind == "invalid":
                try:
                    doc.derive("83", DATE, PROGRAM)
                except ValueError:
                    pass
                else:
                    raise AssertionError(p)
        else:
            result, supplied = derive(Path(p))
            assert supplied == key, p
            assert (not result.open) == (verdict == "True"), p
            unsupported(p)
            doc = result.document
            assert doc.to_bytes() == Path(dst).read_bytes(), p
        assert (not schema.validate(doc)) == (verdict == "True"), p


def unsupported(path):
    doc = gaeb.Document(Path(path).read_bytes())
    try:
        doc.derive("97", DATE, PROGRAM)
    except ValueError as exc:
        assert "97" in str(exc) and "§" in str(exc)
    else:
        raise AssertionError(path)
