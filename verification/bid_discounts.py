"""GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 and X84/X85 tgItem, tgMarkupItem."""

from decimal import Decimal
from functools import cache
from pathlib import Path

import bimrails_gaeb as gaeb
from awards import rows
from lxml import etree as ET
from tender import DATE, PROGRAM, name, xml
from valuation import amounts


def items(tree):
    return tree.findall(".//{*}Itemlist/*")


def schema_cases(root):
    alternatives = {
        source: (schema, Path(path))
        for schema, path, _, source, _, mode, _ in rows(root / "alternatives/cases.tsv")
        if mode == "full"
    }
    for x, y, source, version, *_ in rows(root / "preparation/cases.tsv"):
        key = Path(source).stem
        if key == "sortsys":
            continue
        z, full = alternatives[source]
        yield (
            key,
            version,
            x,
            y,
            z,
            Path(source),
            root / "preparation" / f"{key}-1.X84",
            full,
        )


def markup_template(source, reply):
    # X85 tgMarkupItem requires MarkupType and Description even with ITMarkup.
    tree = xml(reply)
    key = tree.find(".//{*}AwardInfo/{*}BoQID")
    if key is not None:
        key.getparent().remove(key)
    bill = tree.find(".//{*}BoQ")
    original = xml(source).find(".//{*}BoQ")
    for item, quoted in zip(items(original), items(bill), strict=True):
        description = item.find("{*}Description")
        for field in list(quoted):
            description.addprevious(field)
        ET.SubElement(item, "AlterBidStatus").text = "Modified"
    for total in bill.findall(".//{*}Totals"):
        node = total.getparent()
        if name(node) == "BoQInfo":
            original.find("{*}BoQInfo").append(total)
        else:
            original.find(f".//{{*}}BoQCtgy[@ID='{node.attrib['ID']}']").append(total)
    bill.getparent().replace(bill, original)
    return xml(
        ET.tostring(tree)
        .replace(b"/DA84/", b"/DA85/")
        .replace(b"/DA83/", b"/DA85/")
        .replace(b"<DP>84</DP>", b"<DP>85</DP>")
    )


def controls(root):
    for key, v, x, y, z, src, base, full in schema_cases(root):
        request = xml(src.read_bytes())
        items(request)[0].find("{*}Qty").text = "73.789"
        rates = [
            "1.50",
            "-2.25",
            "50.00",
            "100.00",
            "0.00",
            "0.12" if v == "3.1" else "0.123456",
            "49.99",
        ]
        prices = {i: pct for i, pct in enumerate(rates)}
        yield (
            key,
            v,
            x,
            request,
            [(y, xml(base.read_bytes())), (z, xml(full.read_bytes()))],
            prices,
        )

        stem = root / "markup" / f"{key}-marked"
        source = stem.with_suffix(".X83").read_bytes()
        reply = stem.with_suffix(".bid.X84").read_bytes()
        yield (
            stem.name,
            v,
            x,
            xml(source),
            [(y, xml(reply)), (z, markup_template(source, reply))],
            {2: "5.00", 3: "2.50"},
        )


def operands(source, target, discounts):
    for i, (line, item) in enumerate(zip(items(source), items(target), strict=True)):
        assert line.get("ID") == item.get("ID")
        if name(item) == "Item":
            qty = line.findtext("{*}Qty")
            up = "9.770" if qty == "73.789" else item.findtext("{*}UP")
        else:
            # Marked 100.00 + 900.00 reduced by 5%; the next group starts afresh.
            qty = "955.00" if i in (3, 4) else "100.00"
            up = item.findtext("{*}Markup")
        yield name(item), qty, up, discounts.get(i, "0")


def price(template, source, discounts, calculated, total):
    entries = operands(source, template, discounts)
    for i, (item, args) in enumerate(zip(items(template), entries, strict=True)):
        kind, qty, up, pct = args
        if kind == "Item":
            item.find("{*}UP").text = up
            if item.find("{*}Qty") is not None:
                item.find("{*}Qty").text = qty
        else:
            item.find("{*}ITMarkup").text = qty
        it = item.find("{*}IT")
        it.text = str(calculated[args])
        if i in discounts:
            discount = ET.Element(f"{{{ET.QName(item).namespace}}}DiscountPcnt")
            discount.text = pct
            it.addprevious(discount)
    for field in template.findall(".//{*}Totals/{*}Total"):
        field.text = total


def save(folder, key, tree):
    phase = tree.findtext("{*}Award/{*}DP")
    path = folder / f"{key}.X{phase}"
    path.write_bytes(ET.tostring(tree, encoding="utf-8"))
    return path


def invalid(folder, key, tree, old):
    first = items(tree)[0]
    value = first.find("{*}DiscountPcnt")
    for label, rate in [
        ("scale", "1.001" if old else "1.0000001"),
        ("digits", "1234.56" if old else "1234.123456"),
    ]:
        value.text = rate
        yield save(folder, f"{key}-{label}", tree), rate
    value.text = "1.50"
    first.remove(first.find("{*}UP"))
    yield save(folder, f"{key}-missing", tree), "missing"


def run(root, verdicts):
    folder = root / "bid_discounts"
    folder.mkdir(exist_ok=True)
    records = list(controls(root))
    inputs = {
        args
        for _, _, _, source, targets, rates in records
        for _, template in targets
        for args in operands(source, template, rates)
    }
    values = amounts(sorted(inputs))
    assert values["Item", "73.789", "9.770", "1.50"] == Decimal("710.11")
    probes = sorted(write_cases(folder, records, values))
    assert len(probes) == 60
    manifest = folder / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for schema, path, v, phase, mode in probes:
            print(schema, path, v, phase, "Award", mode, sep="\t", file=stream)
    for row, answer in zip(probes, verdicts(root, manifest), strict=True):
        assert answer.split("\t")[0] == (
            "valid" if row[-1] == "valid" else "invalid"
        ), (row[1], answer)


def write_cases(folder, records, values):
    probes = []
    with (folder / "cases.tsv").open("w", encoding="utf-8") as out:
        for key, v, x, source, targets, rates in records:
            original = save(folder, key, source)
            probes.append((x, original, v, "83", "valid"))
            # DuckDB 1.4.4 SELECT sum(IT::DECIMAL(18,2)) over the gaebboss-core amounts.
            total = (
                "1653.61"
                if key.endswith("-marked")
                else ("32261.94" if v == "3.1" else "32261.66")
            )
            for schema, template in targets:
                price(template, source, rates, values, total)
                target = save(folder, key, template)
                phase = target.suffix[2:]
                probes.append((schema, target, v, phase, "valid"))
                print(schema, original, target, phase, sep="\t", file=out)
                if not key.endswith("-marked"):
                    for path, label in invalid(folder, key, template, v == "3.1"):
                        probes.append((schema, path, v, phase, label))
    return probes


def arguments(expected):
    address = expected.find(".//{*}CTR/{*}Address")
    keys = ("Name1", "Street", "PCode", "City")
    values = {
        "bidder": gaeb.Bidder(*(address.findtext("{*}" + field) for field in keys))
    }
    for key, tag in [
        ("prices", "UP"),
        ("markups", "Markup"),
        ("discounts", "DiscountPcnt"),
    ]:
        values[key] = {
            node.attrib["ID"]: Decimal(text)
            for node in items(expected)
            if (text := node.findtext("{*}" + tag)) is not None
        }
    if expected.findtext("{*}Award/{*}DP") == "85":
        values.update(
            permitted=True,
            statuses={n.attrib["ID"]: "Modified" for n in items(expected)},
        )
    return values


def reject(prepare, expected, version, phase):
    key = "position_1_0"
    scale, digits = (
        ("1.001", "1234.56") if version == "3.1" else ("1.0000001", "1234.123456")
    )
    tests = [
        (scale, "phase.discount"),
        (digits, "phase.discount"),
        ("unknown", "phase.id"),
        ("missing", "phase.input"),
    ]
    if phase == "85":
        tests.append(("N/A", "phase.id"))
    for label, code in tests:
        values = arguments(expected)
        if label == "unknown":
            values["discounts"]["unknown"] = Decimal("1.5")
        elif label in {"missing", "N/A"}:
            del values["prices"][key]
            if label == "N/A":
                values["statuses"][key] = label
        else:
            values["discounts"][key] = Decimal(label)
        try:
            prepare(DATE, PROGRAM, **values)
        except ValueError as exc:
            assert code in str(exc), exc
        else:
            raise AssertionError((phase, code, label))


def verify(expected, actual):
    fields = ("UP", "ITMarkup", "Markup", "DiscountPcnt", "IT")
    for left, right in zip(items(expected), items(actual), strict=True):
        assert left.attrib["ID"] == right.attrib["ID"]
        assert name(left) == name(right)
        for tag in fields:
            old, new = (node.findtext("{*}" + tag) for node in (left, right))
            if tag == "DiscountPcnt" or old is None:
                assert old == new, (tag, old, new)
            else:
                assert Decimal(old) == Decimal(new), (tag, old, new)
    for tree in (expected, actual):
        assert len(tree.findall(".//{*}Totals/{*}Total")) in (2, 4)
    for a, b in zip(
        expected.findall(".//{*}Totals/{*}Total"),
        actual.findall(".//{*}Totals/{*}Total"),
        strict=True,
    ):
        assert Decimal(a.text) == Decimal(b.text)


def check(root):
    folder = root / "bid_discounts"
    schemas = cache(gaeb.Schema)
    probes = list(rows(folder / "probe.tsv"))
    assert len(probes) == 60
    for schema, file, _, _, _, kind in probes:
        doc = gaeb.Document(Path(file).read_bytes())
        assert (not schemas(Path(schema)).validate(doc)) == (kind == "valid"), file
    records = list(rows(folder / "cases.tsv"))
    assert len(records) == 20
    for schema, source, target, phase in records:
        raw = Path(source).read_bytes()
        doc = gaeb.Document(raw)
        expected = xml(Path(target).read_bytes())
        prepare = doc.prepare_bid if phase == "84" else doc.prepare_alternative
        pair = doc.check_bid if phase == "84" else doc.check_alternative
        result = prepare(DATE, PROGRAM, **arguments(expected))
        assert not result.open, (source, result.open)
        reply = result.document
        assert not schemas(Path(schema)).validate(reply), source
        assert not pair(reply), source
        verify(expected, xml(reply.to_bytes()))
        if "-marked" not in source:
            reject(prepare, expected, doc.version, phase)
        assert doc.to_bytes() == raw
