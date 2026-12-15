"""GAEB 3.1 Order XSD and 3.2–3.4 Lib: tgOrderItem rule 2 and tgOrderInfo/CallOrder."""

from pathlib import Path
from xml.parsers import expat

import bimrails_gaeb as gaeb
from lxml import etree as ET
from tender import xml

CALLS = ("CO", "COfromCO", "COfromOffer", "CreateCOfromOffer")
DELIVERY = ("no supply", "addition", "change", "alternate")
PARTIAL = ("delivered partly, more follows", "delivered partly, more not applicable")


def variants(raw, version, phase):
    tree = xml(raw)
    ns = ET.QName(tree).namespace
    info = tree.find("{*}Order/{*}OrderInfo")
    call = ET.Element(f"{{{ns}}}CallOrder")
    info.insert(int(info.find("{*}Inquiry") is not None), call)
    call.text = "V"
    yield "V", ET.tostring(tree), "order.call" if phase in {"94", "96"} else ""
    if phase == "96":
        for value in CALLS:
            call.text = value
            yield call.text, ET.tostring(tree), ""
    if phase in {"93", "94"}:
        info.remove(call)
        values = DELIVERY if version == "3.1" else DELIVERY + PARTIAL
        for item, value in zip(
            tree.findall(".//{*}OrderItem"), values if phase == "93" else ("change",)
        ):
            delivery = ET.Element(f"{{{ns}}}DeliveryChara")
            delivery.text = value
            item.find("{*}ArtNo").addprevious(delivery)
        yield "delivery", ET.tostring(tree), "order.delivery" if phase == "93" else ""


def sites(raw, code):
    if not code:
        return "-"
    parser = expat.ParserCreate()
    locations = []
    wanted = {"order.call": "CallOrder", "order.delivery": "DeliveryChara"}[code]

    def start(tag, _attrs):
        if tag == wanted:
            line = parser.CurrentLineNumber
            locations.append(f"{code}@{line}:{parser.CurrentColumnNumber + 1}")

    parser.StartElementHandler = start
    parser.Parse(raw, True)
    assert locations
    return ",".join(locations)


def run(root, rows, verdicts):
    out = root / "order-rules"
    out.mkdir(exist_ok=True)
    manifest = out / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        for x, p, v, h, _, kind, valid in rows:
            if kind != "order-keyed":
                continue
            assert valid
            for label, raw, code in variants(p.read_bytes(), v, h):
                path = out / f"{v}-{h}-{label}.xml"
                path.write_bytes(raw)
                print(x, path, v, h, "Order", "rule", sep="\t", file=probe)
                print(x, path, sites(raw, code), sep="\t", file=cases)
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * 40, answers


def check(root):
    rows = (root / "order-rules/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(rows) == 40
    last = None
    violations = 0
    for row in rows:
        xsd, path, expected = row.split("\t")
        if xsd != last:
            schema, last = gaeb.Schema(Path(xsd)), xsd
        doc = gaeb.Document(Path(path).read_bytes())
        assert not doc.diagnostics and not schema.validate(doc), path
        issues = doc.check_rules()
        actual = ",".join(f"{d.code}@{d.line}:{d.column}" for d in issues) or "-"
        assert actual == expected, (path, actual, expected)
        assert all("§" in d.message for d in issues)
        violations += len(issues)
    assert violations == 30
    print("40 order cases and 30 exact rule violations checked")
