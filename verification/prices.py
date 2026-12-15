"""External X86 results and isolated field mutations based on official item rules."""

from copy import deepcopy
from decimal import Decimal
from pathlib import Path

import allocations
import bimrails_gaeb as gaeb
import costs
import descriptions
import discounts
import invoices
import lump
import numbering
import refcodes
import requirements
import surcharges
import sustainability_rules
import takeoff_rules
from lxml import etree as ET
from profiles import entries
from valuation import DECIMAL

# GAEB 3.1 §2.8.2.1 explicitly differs from 3.2 §4.6.4 and 3.3 §4.6.5.
# NotOffered is defined in 3.2 §4.6.3 and 3.3 §4.6.4.
# Free quantity is defined in 3.2 §4.6.10 and 3.3 §4.6.11.
EXPECTATIONS = {
    **allocations.EXPECTED,
    **costs.EXPECTED,
    **descriptions.EXPECTED,
    **lump.EXPECTED,
    **numbering.CASES,
    **requirements.EXPECTED,
    **surcharges.EXPECTED,
    **takeoff_rules.EXPECTED,
    "components-legacy": [],
    "components": ["item.price-components"],
    "not-offered": ["item.not-offered"],
    "free": ["item.free-quantity", "item.free-split"],
}


def rates():
    lines = (
        Path(__file__)
        .with_name("rounding.tsv")
        .read_text(encoding="utf-8")
        .splitlines()
    )
    assert len(lines) == 24
    return [line.split("\t") for line in lines]


def rounding_cases(samples, root):
    sources = {path.parent.name: path for _, path, *_ in samples}
    for xsd, version, phase, namespace, family in entries(root / "files"):
        if phase != "86" or version == "3.1":
            continue
        tree = ET.parse(
            sources["77" if version == "3.2" else "58"],
            ET.XMLParser(no_network=True, resolve_entities=False),
        )
        tree.find("{*}GAEBInfo/{*}Version").text = version
        tree.find("{*}GAEBInfo/{*}VersDate").text = xsd.stem.split("_")[-1]
        ns = ET.QName(tree.getroot()).namespace
        first = tree.find(".//{*}Itemlist/{*}Item")
        items = first.getparent()
        rows = rates()
        for category in list(first.iterancestors("{*}BoQCtgy")):
            category.getparent()[:] = [category]
            category.set("RNoPart", "1")
            category.find("{*}Totals/{*}Total").text = str(
                sum(Decimal(r[-1]) for r in rows)
            )
        items[:] = []
        for n, (qty, price, rate, _, _, total) in enumerate(rows, 1):
            item = deepcopy(first)
            item.set("ID", f"round{n}")
            item.set("RNoPart", str(n))
            item.find("{*}Qty").text = qty
            item.find("{*}UP").text = price
            discount = ET.Element(f"{{{ns}}}DiscountPcnt")
            discount.text = rate
            it = item.find("{*}IT")
            it.addprevious(discount)
            it.text = total
            items.append(item)
        target = root / "generated" / f"rounding-{version}.xml"
        data = ET.tostring(tree, encoding="utf-8").replace(
            ns.encode(), namespace.encode(), 1
        )
        target.write_bytes(data)
        yield xsd, target, version, phase, family, "rounding"


class DisplayDecimal(Decimal):
    def __format__(self, _spec):
        return super().__format__(".2f")


def check_rates():
    for row in rates():
        qty, price, rate, before, discount, after = map(Decimal, row)
        for number in (Decimal, DisplayDecimal):
            result = gaeb.line_amounts(number(qty), number(price), number(rate))
            assert (result.before_discount, result.discount, result.after_discount) == (
                before,
                discount,
                after,
            ), row


def variants(cases, root):
    for xsd, path, version, phase, family, _ in cases:
        archive = path.parent.name
        if archive not in {"42", "48", "67", "52", "71"} or phase not in {"83", "84"}:
            continue
        if archive == "42" and phase != "84":
            continue
        if phase == "83":
            kinds = ["free"]
        elif version == "3.1":
            kinds = ["components-legacy"]
        else:
            kinds = ["components", "not-offered"]
        for kind in kinds:
            doc = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
            mutate(doc, kind)
            target = root / "generated" / f"{archive}-{kind}.xml"
            doc.write(target, encoding="utf-8")
            yield xsd, target, version, phase, family, kind


def mutate(doc, kind):
    first = doc.find(".//{*}Item")
    ns = ET.QName(first).namespace
    if kind.startswith("components"):
        part = doc.find(".//{*}Item/{*}UPComp1")
        part.text = str(Decimal(part.text) + Decimal("0.001"))
    elif kind == "not-offered":
        flag = ET.Element(f"{{{ns}}}NotOffered")
        flag.text = "Yes"
        first.insert(0, flag)
        first.find("{*}UP").text = "0.000"
    elif kind == "free":
        flag = ET.Element(f"{{{ns}}}QtyTBD")
        flag.text = "Yes"
        first.insert(0, flag)
        ET.SubElement(first, f"{{{ns}}}QtySplit")


def order_issues(tree, phase):
    # GAEB 3.1 Order and 3.2–3.4 Lib, tgOrderInfo/CallOrder and tgOrderItem 2.
    for order in tree.findall("{*}Order"):
        if phase in {"94", "96"} and order.findtext("{*}OrderInfo/{*}CallOrder") == "V":
            yield "order.call"
        if phase == "93":
            for _ in order.findall("{*}OrderItem/{*}DeliveryChara"):
                yield "order.delivery"


def branch_issues(doc, version, phase):
    """Expected violations in dense test cases with unit operands set to one."""
    tree = ET.parse(doc, ET.XMLParser(no_network=True, resolve_entities=False))
    yield from order_issues(tree, phase)
    for item in tree.findall(".//{*}Itemlist/{*}Item"):
        # GAEB 3.1 §2.8.2.8. In later X83 schemas the choice itself
        # prevents combining the free quantity flag and a fixed quantity.
        if (
            phase == "83"
            and item.findtext("{*}QtyTBD") == "Yes"
            and item.find("{*}Qty") is not None
        ):
            yield "item.free-quantity"
        yield from allocations.branch(item, phase)
        yield from lump.branch(item, version)
        if version == "3.1" or item.find("{*}UP") is None:
            continue
        # 3.2 §§4.6.3–4, 3.3/3.4 §§4.6.4–5. In this generated scenario
        # six unit-valued components cannot sum to the unit price of one.
        if phase == "84" and item.findtext("{*}NotOffered") == "Yes":
            yield "item.not-offered"
        yield from component_sum(item, phase)
    if version != "3.1":
        # GAEB 3.2–3.4 §4.4.2. Each sub-description can have its own price.
        for part in tree.findall(".//{*}Itemlist/{*}Item/{*}SubDescr"):
            yield from component_sum(part, phase)


def component_sum(item, phase):
    # X52 carries the LV (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2).
    if (
        phase in {"52", "80", "81", "82", "83", "84", "85", "86", "87"}
        and item.find("{*}UPComp1") is not None
    ):
        assert item.findtext("{*}UP") == "1"
        assert all(item.findtext("{*}UPComp" + str(n)) == "1" for n in range(1, 7))
        yield "item.price-components"


def lexical_issues(doc, version, phase, family):
    xml = ET.parse(doc, ET.XMLParser(no_network=True, resolve_entities=False))
    if family == "Order":
        yield from order_issues(xml, phase)
    # GAEB 3.2 §4.6.3, 3.3/3.4 §4.6.4. A malformed price cannot express
    # either a zero bid or the required explicit refusal.
    if phase == "84" and version != "3.1":
        for item in xml.findall(".//{*}Itemlist/{*}Item"):
            value = item.findtext("{*}UP", "").strip()
            if not DECIMAL.fullmatch(value) and item.findtext("{*}NotOffered") != "Yes":
                yield "item.offer-missing"


def rule_codes(doc, version, phase, family, kind, financial):
    if kind == "lexical":
        yield from lexical_issues(doc, version, phase, family)
    if kind == "takeoff-bvbs" or kind in descriptions.EXPECTED:
        yield from numbering.imported_numbers(doc, version)
    if kind == "branch":
        yield from branch_issues(doc, version, phase)
    else:
        yield from EXPECTATIONS.get(kind, [])
    if kind == "foreign":
        yield from allocations.foreign(doc, phase)
    yield from requirements.additional(doc, phase, kind)
    if kind in {
        "valid",
        "branch",
        "hint",
        "hint-odd",
        "hint-late",
        "hint-uri",
        "hint-date",
        "hint-no-ns",
        "split-dp",
        "mixed-text",
        "extra-attributes",
        "date",
        "invalid-id",
        "lump-excess",
        "lump-partial",
        "foreign",
    }:
        yield from numbering.missing(doc, family)
    yield from numbering.additional(doc, kind, version)
    yield from costs.additional(doc, phase, kind)
    if family == "Invoice":
        yield from financial
    yield from refcodes.additional(doc, version, phase, family, kind)
    if family == "Award":
        yield from financial
    yield from descriptions.additional(doc, version, phase, family, kind)
    yield from takeoff_rules.additional(doc, family, kind)
    yield from sustainability_rules.additional(doc, version, phase)


def verify_recalculated(oracle, published):
    def amounts(path):
        return [
            (key, Decimal(value))
            for key, value in (
                row.split("\t") for row in path.read_text(encoding="utf-8").splitlines()
            )
        ]

    assert amounts(oracle) == amounts(published), published
    published.write_bytes(oracle.read_bytes())


def contract(root, net, path, tree, index):
    name = path.parent.name
    if name in {"34", "42"}:
        name += "-" + path.stem.rsplit("-", 1)[1]
    file = name + ".tsv"
    calculated = root / "ava" / file
    verify_recalculated(calculated, root / "prices" / f"{index}.tsv")
    (bill,) = tree.findall("{*}Award/{*}BoQ")
    gross = bill.findtext("{*}BoQInfo/{*}Totals/{*}TotalGross")
    summary = "\t".join((bill.attrib["ID"], net.pop(file), gross or "-"))
    (root / "prices" / f"{index}.bill").write_text(summary, encoding="utf-8")
    return len(calculated.read_text(encoding="utf-8").splitlines())


def check_contract(doc, root, index):
    summary = (root / "prices" / f"{index}.bill").read_text(encoding="utf-8")
    key, net, gross = summary.split("\t")
    (result,) = doc.bill_totals()
    assert result.id == key and isinstance(result.net, Decimal)
    assert result.net == Decimal(net)
    if gross == "-":
        assert result.gross is None
    else:
        assert isinstance(result.gross, Decimal) and result.gross == Decimal(gross)


def generated_totals(folder, index, doc, kind):
    if kind == "vat":
        (folder / f"{index}.bill").write_bytes(
            (folder / f"{doc.stem}.bill").read_bytes()
        )
    if kind == "rounding":
        refs = [f"round{n}\t{row[-1]}" for n, row in enumerate(rates(), 1)]
        (folder / f"{index}.tsv").write_text("\n".join(refs) + "\n", encoding="utf-8")


def references(root, rows):
    folder = root / "prices"
    folder.mkdir(exist_ok=True)
    total = 0
    independent = 0
    net = dict(
        line.split("\t")
        for line in (root / "ava/net.tsv").read_text(encoding="utf-8").splitlines()
    )
    assert len(net) == 15
    financial = invoices.references(rows) | discounts.references(rows)
    for index, (_, doc, version, phase, family, kind, _) in enumerate(rows):
        codes = rule_codes(doc, version, phase, family, kind, financial.get(doc, ()))
        (folder / f"{index}.rules").write_text("\n".join(codes), encoding="utf-8")
        generated_totals(folder, index, doc, kind)
        if phase != "86" or kind not in {"foreign", "lump-implicit"}:
            continue
        tree = ET.parse(doc, ET.XMLParser(no_network=True, resolve_entities=False))
        with (folder / f"{index}.tsv").open("w", encoding="utf-8") as out:
            for item in tree.findall(".//{*}Itemlist/{*}Item"):
                value = item.findtext("{*}IT")
                if value is None:
                    raise ValueError(f"No IT in {doc} on {item.get('ID')}")
                print(item.attrib["ID"], value, sep="\t", file=out)
                total += 1
        if kind == "foreign":
            independent += contract(root, net, doc, tree, index)
    assert not net and independent == 5555
    print(
        f"{total} X86 line amounts, {independent} lines and 15 net totals independently recalculated",
        flush=True,
    )


def check(doc, kind, phase, root, index):
    if not doc.diagnostics:
        expected = (
            (root / "prices" / f"{index}.rules")
            .read_text(encoding="utf-8")
            .splitlines()
        )
        issues = doc.check_rules()
        assert [issue.code for issue in issues] == expected, (
            index,
            kind,
            [issue.code for issue in issues],
            expected,
        )
        assert all(
            "§" in issue.message and issue.line > 0 and issue.column > 0
            for issue in issues
        )
        locations(doc, kind, issues)
    if phase == "86" and kind in {"foreign", "vat"}:
        check_contract(doc, root, index)
    if phase == "86" and kind in ("foreign", "rounding", "lump-implicit"):
        reference = (root / "prices" / f"{index}.tsv").read_text(encoding="utf-8")
        amounts = doc.item_amounts()
        for (item_id, total), row in zip(amounts, reference.splitlines(), strict=True):
            expected_id, expected = row.split("\t")
            assert (item_id, total) == (expected_id, Decimal(expected)), (
                index,
                item_id,
                total,
                expected,
            )


def locations(doc, kind, issues):
    if kind == "wrong-discount":
        prefix = doc.to_bytes().split(b"<TotAfterDisc>", 1)[0].decode()
        assert [e.code for e in issues] == ["total.discount"]
        assert (issues[0].line, issues[0].column) == (
            prefix.count("\n") + 1,
            len(prefix.rsplit("\n", 1)[-1]) + 1,
        )
    if kind in surcharges.EXPECTED and issues:
        prefix = doc.to_bytes().split(b'<MarkupItem ID="surcharge"', 1)[0].decode()
        assert (issues[0].line, issues[0].column) == (
            prefix.count("\n") + 1,
            len(prefix.rsplit("\n", 1)[-1]) + 1,
        )
    if kind in requirements.EXPECTED and issues:
        xml = doc.to_bytes().decode("utf-8")
        assert all(
            (e.line, e.column) == requirements.location(xml, e.code) for e in issues
        )
    takeoff_rules.locations(doc, kind, issues)
    if kind in descriptions.EXPECTED:
        for issue in issues:
            assert (issue.line, issue.column) == descriptions.location(
                doc.to_bytes().decode("utf-8"), issue.code
            )
    if kind in costs.EXPECTED and issues:
        assert (issues[0].line, issues[0].column) == costs.location(
            doc.to_bytes().decode("utf-8"), kind
        )
    if kind in numbering.CASES and issues:
        xml = doc.to_bytes().decode("utf-8")
        for issue in issues:
            assert (issue.line, issue.column) == numbering.location(
                xml, kind, issue.code
            )
