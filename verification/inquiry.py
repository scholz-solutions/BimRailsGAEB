"""GAEB 3.1 §§4.3, 7 and 3.2–3.4 §§3.3, 9. X83 selected supplier articles."""

from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from lxml import etree as ET
from tender import DATE, PROGRAM, name, xml


def materials(source, sample, path):
    invitation = xml(source.read_bytes())
    ns = ET.QName(invitation).namespace
    project = ET.Element(f"{{{ns}}}PrjInfo")
    invitation.insert(1, project)
    for tag, value in (("NamePrj", "H & H"), ("LblPrj", "Lager"), ("Cur", "EUR")):
        ET.SubElement(project, f"{{{ns}}}{tag}").text = value
    product = invitation.find(".//{*}Item/{*}Product")
    for pos, qty in zip(sample, ("180.670", "1.235"), strict=True):
        article = ET.SubElement(product, f"{{{ns}}}Article")
        for tag in ("ArtNo", "Qty", "QU"):
            value = qty if tag == "Qty" else pos.findtext(f"{{*}}{tag}")
            ET.SubElement(article, f"{{{ns}}}{tag}").text = value
        ET.SubElement(article, f"{{{ns}}}ArtOutline")
    path.write_bytes(ET.tostring(invitation, encoding="utf-8"))
    return product.getparent().get("ID")


def issue(doc, key, mode):
    if mode == "empty":
        return doc.derive("93", DATE, PROGRAM)
    chosen = {
        "exact": {(key, 1): None},
        "open": {(key, 2): None},
        "both": {(key, 2): Decimal("6.20"), (key, 1): None},
    }
    return doc.prepare_inquiry(DATE, PROGRAM, number="P&93", articles=chosen[mode])


def reference(source, data, mode, sample):
    invitation, inquiry = xml(source.read_bytes()), xml(data)
    assert [name(n) for n in inquiry] == ["GAEBInfo", "PrjInfo", "Order"]
    expected = [(name(n), n.text) for n in invitation[1] if name(n) != "BidCommPerm"]
    assert [(name(n), n.text) for n in inquiry[1]] == expected
    order = inquiry[2]
    assert order.findtext("{*}DP") == "93"
    assert order.findtext("{*}OrderInfo/{*}Inquiry") == "project-inquires"
    assert order.findtext("{*}OrderInfo/{*}InquiryNo") == (
        None if mode == "empty" else "P&93"
    )
    first = ("180.670", sample[0])
    rows = {
        "empty": [],
        "exact": [first],
        "open": [(None, sample[1])],
        "both": [first, ("6.20", sample[1])],
    }
    for line, (quantity, item) in zip(order[2:], rows[mode], strict=True):
        assert name(line) == "OrderItem"
        values = {"ArtNo": item.findtext("{*}ArtNo"), "QU": item.findtext("{*}QU")}
        if quantity is not None:
            values["Qty"] = quantity
        assert {name(n): n.text for n in line} == values


def sources(rows, out, sample):
    for schema, source, version, phase, _, _, good in rows:
        if phase != "83" or not good:
            continue
        if source.parent.name == "52":
            yield schema, source, version, "-", ["empty"]
        if source.name.endswith("-83-branch-1.xml"):
            path = out / source.with_suffix(".X83").name
            key = materials(source, sample, path)
            yield schema, path, version, key, ["exact", "open", "both"]


def run(root, rows, verdicts):
    out = root / "inquiry"
    out.mkdir(exist_ok=True)
    schemas = {v: x for x, _, v, h, *_ in rows if h == "93"}
    sample = xml((root / "files/sortsys/sortsys.x93").read_bytes()).findall(
        ".//{*}OrderItem"
    )[:2]
    assert Decimal(sample[0].findtext("{*}Qty")) == Decimal("180.67")
    manifest = out / "probe.tsv"
    valid = []
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for origin, source, version, key, modes in sources(rows, out, sample):
            print(
                origin, source, version, "83", "Award", "inquiry", file=probe, sep="\t"
            )
            valid.append(True)
            for mode in modes:
                target = issue(
                    gaeb.Document(source.read_bytes()), key, mode
                ).document.to_bytes()
                reference(source, target, mode, sample)
                path = out / f"{len(valid)}.X93"
                path.write_bytes(target)
                print(
                    schemas[version],
                    path,
                    version,
                    "93",
                    "Order",
                    mode,
                    file=probe,
                    sep="\t",
                )
                valid.append(mode != "open" or version != "3.1")
                print(
                    origin,
                    schemas[version],
                    source,
                    path,
                    version,
                    key,
                    mode,
                    file=cases,
                    sep="\t",
                )
    assert [v == "valid" for v in verdicts(root, manifest)] == valid


def rejected(doc, key):
    for article, qty, code in (
        (("unknown", 1), None, "phase.id"),
        ((key, 3), None, "phase.id"),
        ((key, 1), Decimal("0.001"), "phase.quantity"),
    ):
        try:
            doc.prepare_inquiry(DATE, PROGRAM, articles={article: qty})
        except ValueError as exc:
            assert code in str(exc)
        else:
            raise AssertionError(code)


def reentrant(doc, key, expected):
    class Index:
        def __index__(self):
            articles.clear()
            return 2

    articles = {(key, Index()): Decimal("6.20"), (key, 1): None}
    result = doc.prepare_inquiry(DATE, PROGRAM, number="P&93", articles=articles)
    assert not articles and not result.open and result.document.to_bytes() == expected
    articles = {(key, Index()): Decimal("6.20"), (key, 2): None}
    try:
        doc.prepare_inquiry(DATE, PROGRAM, articles=articles)
    except ValueError as exc:
        assert "duplicate article" in str(exc)
    else:
        raise AssertionError("ambiguous article selection")


def check(root):
    cases = (root / "inquiry/cases.tsv").read_text(encoding="utf-8").splitlines()
    schemas = {}
    for case in cases:
        origin, xsd, source, path, version, key, mode = case.split("\t")
        raw = Path(source).read_bytes()
        doc = gaeb.Document(raw)
        result = issue(doc, key, mode)
        expected = {"open": ["phase.quantity"], "empty": ["phase.items"]}
        assert [d.code for d in result.open] == expected.get(mode, [])
        target = result.document
        assert (target.version, target.phase) == (version, "93")
        assert target.to_bytes() == Path(path).read_bytes()
        assert doc.to_bytes() == raw
        for schema in (origin, xsd):
            if schema not in schemas:
                schemas[schema] = gaeb.Schema(Path(schema))
        assert not schemas[origin].validate(doc)
        assert bool(schemas[xsd].validate(target)) == (
            version == "3.1" and mode == "open"
        )
        assert not target.check_rules()
        if mode == "exact":
            rejected(doc, key)
        if mode == "both":
            reentrant(doc, key, Path(path).read_bytes())
    assert len(cases) == 16
    print(
        len(cases), "X83/X93 selections checked against Sortsys articles, BVBS and XSD"
    )
