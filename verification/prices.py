"""External X86 results and isolated field mutations based on official item rules."""

from decimal import Decimal

from lxml import etree as ET

# GAEB 3.1 §2.8.2.1 explicitly differs from 3.2 §4.6.4 and 3.3 §4.6.5.
# NotOffered is defined in 3.2 §4.6.3 and 3.3 §4.6.4.
# Free quantity is defined in 3.2 §4.6.10 and 3.3 §4.6.11.
EXPECTATIONS = {
    "components-legacy": [],
    "components": ["item.price-components"],
    "not-offered": ["item.not-offered"],
    "free": ["item.free-quantity", "item.free-split"],
}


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


def branch_issues(doc, version, phase):
    """Expected violations in dense test cases with unit operands set to one."""
    tree = ET.parse(doc, ET.XMLParser(no_network=True, resolve_entities=False))
    for item in tree.findall(".//{*}Itemlist/{*}Item"):
        # GAEB 3.1 §2.8.2.8. In later X83 schemas the choice itself
        # prevents combining the free quantity flag and a fixed quantity.
        if (
            phase == "83"
            and item.findtext("{*}QtyTBD") == "Yes"
            and item.find("{*}Qty") is not None
        ):
            yield "item.free-quantity"
        if version == "3.1" or item.find("{*}UP") is None:
            continue
        # 3.2 §§4.6.3–4, 3.3/3.4 §§4.6.4–5. In this generated scenario
        # six unit-valued components cannot sum to the unit price of one.
        if phase == "84" and item.findtext("{*}NotOffered") == "Yes":
            yield "item.not-offered"
        if (
            phase in {"80", "81", "82", "83", "84", "85", "86", "87"}
            and item.find("{*}UPComp1") is not None
        ):
            assert item.findtext("{*}UP") == "1"
            assert all(item.findtext("{*}UPComp" + str(n)) == "1" for n in range(1, 7))
            yield "item.price-components"


def references(root, rows):
    folder = root / "prices"
    folder.mkdir(exist_ok=True)
    total = 0
    for index, (_, doc, version, phase, _, kind, _) in enumerate(rows):
        if kind == "branch":
            (folder / f"{index}.rules").write_text(
                "\n".join(branch_issues(doc, version, phase)), encoding="utf-8"
            )
        if phase != "86" or kind != "foreign":
            continue
        tree = ET.parse(doc, ET.XMLParser(no_network=True, resolve_entities=False))
        with (folder / f"{index}.tsv").open("w", encoding="utf-8") as out:
            for item in tree.findall(".//{*}Itemlist/{*}Item"):
                # IT comes directly from the publisher. No recomputation here.
                value = item.findtext("{*}IT")
                if value is None:
                    raise ValueError(f"No IT in {doc} on {item.get('ID')}")
                print(item.attrib["ID"], value, sep="\t", file=out)
                total += 1
    print(f"{total} publisher X86 item totals", flush=True)


def check(doc, kind, phase, root, index):
    if kind in EXPECTATIONS or kind in ("branch", "valid", "foreign"):
        expected = EXPECTATIONS.get(kind, [])
        if kind == "branch":
            expected = (
                (root / "prices" / f"{index}.rules")
                .read_text(encoding="utf-8")
                .splitlines()
            )
        issues = doc.check_rules()
        assert [issue.code for issue in issues] == expected, (
            index,
            kind,
            issues,
        )
        assert all(
            "§" in issue.message and issue.line > 0 and issue.column > 0
            for issue in issues
        )
    if phase == "86" and kind == "foreign":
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
