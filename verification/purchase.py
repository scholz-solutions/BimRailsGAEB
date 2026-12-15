"""GAEB 3.1 §§4.3, 7.1 and 3.2–3.4 §§3.3, 9.1. Material orders from X94."""

from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from confirmation import normalized
from lxml import etree as ET
from reach import XSI_TYPE
from tender import DATE, PROGRAM, name, xml


def canonical(doc):
    doc.attrib.pop("{http://www.w3.org/2001/XMLSchema-instance}schemaLocation", None)
    ET.cleanup_namespaces(doc)
    ns = ET.QName(doc).namespace
    return ET.tostring(doc, method="c14n").replace(
        ns.encode(), ns.replace("/DA94/", "/DA96/").encode(), 1
    )


def choices(source, path):
    quote = xml(source.read_bytes())
    ns = ET.QName(quote).namespace
    first, second, third, fourth, fifth, *_ = quote.findall(".//{*}OrderItem")
    for item, chara in ((first, "alternate"), (second, "provis")):
        field = ET.Element(f"{{{ns}}}ItemChara")
        field.text = chara
        item.insert(0, field)
    for item, indicator in (
        (third, "no supply"),
        (fourth, "alternate"),
        (fifth, "change"),
    ):
        field = ET.Element(f"{{{ns}}}DeliveryChara")
        field.text = indicator
        item.find("{*}ArtNo").addprevious(field)
    path.write_bytes(ET.tostring(quote, encoding="UTF-8"))


def reference(path, mode):
    if path.parent.name == "sortsys":
        path = path.with_suffix(".x96")
    source = normalized(path.read_bytes())
    header = source.find("{*}GAEBInfo")
    header[:] = header[:2]
    ns = ET.QName(source).namespace
    ET.SubElement(header, f"{{{ns}}}Date").text = DATE
    ET.SubElement(header, f"{{{ns}}}ProgSystem").text = PROGRAM
    if path.parent.name == "sortsys":
        return source, []
    order = source.find("{*}Order")
    order.find("{*}DP").text = "96"
    info = order.find("{*}OrderInfo")
    if info is not None:
        for node in list(info):
            if name(node) in ("PartNo", "OrderConfNo", "CallOrder"):
                info.remove(node)
    # X96 tgDP only admits 96. Preserve 94 as tgNormalizedString in the payment terms.
    for field in order.findall("{*}OrderInfo/{*}SpecialPayTime"):
        if field.get(XSI_TYPE) == "tgDP":
            del field.attrib[XSI_TYPE]
    if mode == "partial":
        ns = ET.QName(order).namespace
        call = ET.Element(f"{{{ns}}}CallOrder")
        call.text = "COfromOffer"
        info.insert(int(info.find("{*}Inquiry") is not None), call)
        number = ET.Element(f"{{{ns}}}PartNo")
        number.text = "A&125"
        info.find("{*}OfferNo").addnext(number)
        for node in order.findall("{*}OrderItem")[1:]:
            order.remove(node)
        order.find("{*}OrderItem/{*}Qty").text = "23.40"
    return source, items(order, mode)


def items(order, mode):
    missing = []
    for item in order.findall("{*}OrderItem"):
        if mode == "full" and item.findtext("{*}ItemChara") in {"alternate", "provis"}:
            order.remove(item)
            continue
        indicator = item.find("{*}DeliveryChara")
        if indicator is not None:
            if indicator.text in {"no supply", "alternate"}:
                order.remove(item)
                continue
            item.remove(indicator)
        if item.find("{*}Qty") is None:
            missing.append("phase.quantity")
    if order.find("{*}OrderItem") is None:
        missing.append("phase.items")
    return missing


def issue(doc, key):
    if key == "-":
        return doc.derive("96", DATE, PROGRAM)
    return doc.prepare_purchase(
        DATE,
        PROGRAM,
        number="A&125",
        call_order="COfromOffer",
        quantities={key: Decimal("23.40")},
    )


def quotes(rows, out):
    for xsd, path, v, h, _, kind, good in rows:
        if h == "94" and good:
            yield xsd, path, v, kind
            if kind == "order-keyed":
                alt = out / f"{v}.X94"
                choices(path, alt)
                yield xsd, alt, v, "choices"


def run(root, rows, verdicts):
    out = root / "purchase"
    out.mkdir(exist_ok=True)
    schemas = {v: x for x, _, v, h, *_ in rows if h == "96"}
    manifest = out / "probe.tsv"
    count = 0
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for origin, path, v, kind in quotes(rows, out):
            if kind == "choices":
                print(origin, path, v, "94", "Order", kind, sep="\t", file=probe)
                count += 1
            xsd = schemas[v]
            doc = gaeb.Document(path.read_bytes())
            proof = path.with_suffix(".x97") if path.parent.name == "sortsys" else "-"
            for mode in (
                ("full", "partial") if kind in {"order-keyed", "choices"} else ("full",)
            ):
                target, missing = reference(path, mode)
                key = (
                    target.find(".//{*}OrderItem").get("ID")
                    if mode == "partial"
                    else "-"
                )
                data = issue(doc, key).document.to_bytes()
                assert canonical(normalized(data)) == canonical(target), path
                p = out / f"{count}.X96"
                p.write_bytes(data)
                print(xsd, p, v, "96", "Order", mode, sep="\t", file=probe)
                print(
                    xsd,
                    origin,
                    path,
                    p,
                    v,
                    key,
                    ",".join(missing) or "-",
                    proof,
                    sep="\t",
                    file=cases,
                )
                count += 1
    assert verdicts(root, manifest) == ["valid"] * count


def rejected(doc, key):
    for changes, code in (
        ({"number": "B" * 16}, "phase.number"),
        ({"call_order": "V"}, "phase.input"),
        ({"quantities": {key: Decimal("0.001")}}, "phase.quantity"),
        ({"quantities": {"unknown": Decimal(1)}}, "phase.id"),
        ({"quantities": {"position_1_2": Decimal(1)}}, "phase.input"),
    ):
        try:
            doc.prepare_purchase(DATE, PROGRAM, **changes)
        except ValueError as exc:
            assert code in str(exc)
        else:
            raise AssertionError(code)


def check(root):
    cases = (root / "purchase/cases.tsv").read_text(encoding="utf-8").splitlines()
    schemas = {}
    for case in cases:
        xsd, origin, path, p, version, key, expected, proof = case.split("\t")
        raw = Path(path).read_bytes()
        doc = gaeb.Document(raw)
        if key != "-" and Path(path).parent.name == "purchase":
            rejected(doc, key)
        result = issue(doc, key)
        assert [d.code for d in result.open] == (
            [] if expected == "-" else expected.split(",")
        )
        target = result.document
        assert target.to_bytes() == Path(p).read_bytes()
        assert (target.version, target.phase) == (version, "96")
        for schema, item in ((origin, doc), (xsd, target)):
            if schema not in schemas:
                schemas[schema] = gaeb.Schema(Path(schema))
            assert not schemas[schema].validate(item)
        assert not target.check_rules()
        assert doc.to_bytes() == raw
        if proof != "-":
            assert not target.check_order(gaeb.Document(Path(proof).read_bytes()))
    assert len(cases) >= 191
    print(len(cases), "X94/X96 cases checked against Sortsys and XSD")
