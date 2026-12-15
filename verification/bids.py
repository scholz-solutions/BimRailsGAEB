"""Public pair checks and projected prices from the BVBS Bauausführung samples."""

import shutil
from decimal import ROUND_HALF_UP, Decimal
from pathlib import Path
from statistics import mean

import bimrails_gaeb as gaeb
from lxml import etree as ET

# GAEB 3.2 §§4.5.5, 4.6.12, 4.6.15, 4.6.18 and 3.3 §§4.5.5,
# 4.6.13, 4.6.16, 4.6.19. Each variant is a single change to an X84.
EXPECTED = {
    "pair-project": ["bid.project"],
    "pair-structure": ["bid.breakdown"],
    "pair-oz": ["bid.unexpected", "bid.missing"],
    "pair-order": ["bid.order"],
    "pair-comment": ["bid.comment"],
    "pair-label": ["bid.complement", "bid.complement-missing"],
    "pair-quantity": ["bid.quantity"],
    "pair-aligned": [],
    "pair-swap": [],
}


def modify(tree, kind):
    items = tree.findall(".//{*}Itemlist/{*}Item")
    first = items[0]
    ns = ET.QName(first).namespace
    if kind == "pair-project":
        tree.find(".//{*}PrjInfo/{*}NamePrj").text = "Changed"
    elif kind == "pair-structure":
        tree.find(".//{*}BoQBkdn/{*}Length").text = "2"
    elif kind == "pair-oz":
        first.set("RNoPart", "0009")
    elif kind == "pair-order":
        first.addprevious(items[1])
    elif kind == "pair-comment":
        comment = ET.SubElement(first, f"{{{ns}}}BidComm")
        paragraph = ET.SubElement(comment, f"{{{ns}}}p")
        ET.SubElement(paragraph, f"{{{ns}}}span").text = "Comment"
    elif kind == "pair-label":
        tree.find(".//{*}TextComplement").set("MarkLbl", "70")
    elif kind == "pair-quantity":
        quantity = ET.Element(f"{{{ns}}}Qty")
        quantity.text = "1234.000"
        first.insert(0, quantity)
    elif kind == "pair-swap":
        # Equal quantities in the same category. Swap two published prices
        # and their totals. The published subtotals stay unchanged.
        for name in ("UP", "IT"):
            left, right = [i.find("{*}" + name) for i in items[:2]]
            left.text, right.text = right.text, left.text
    elif kind == "pair-aligned":
        # BVBS 2024 X83 no longer requests bidder labels 62 and 63.
        (description,) = tree.xpath(
            "//*[local-name()='Description'][.//*[@MarkLbl='62']]"
        )
        description.getparent().remove(description)


# GAEB 3.2 §§4.5.1 and 4.5.5. The published first quantity is
# exactly one, so both permitted substitutions preserve the reference totals.
QUANTITIES = {"71": ("QtyTBD", "LumpSumItem"), "72": ("Qty",)}
Q_CASES = {"pair-" + name for names in QUANTITIES.values() for name in names}


def quantities(samples, root):
    for xsd, path, version, phase, family, _ in samples:
        for name in QUANTITIES.get(path.parent.name, ()):
            tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
            first = tree.find(".//{*}Itemlist/{*}Item")
            added = ET.Element(f"{{{ET.QName(first).namespace}}}{name}")
            added.text = "1.000" if name == "Qty" else "Yes"
            if phase == "83":
                qty = first.find("{*}Qty")
                assert Decimal(qty.text) == 1
                first.remove(qty)
            first.insert(0, added)
            target = root / "generated" / f"pair-{name}.xml"
            tree.write(target, encoding="utf-8")
            yield xsd, target, version, phase, family, "pair-" + name


# GAEB 3.2–3.4 §4.6.1
KEYS = {"key-83": "71", "key-84": "72", "key-changed": "72"}


def keyed(samples, root):
    sources = {row[1].parent.name: row for row in samples}
    for kind, archive in KEYS.items():
        xsd, path, version, phase, family, _ = sources[archive]
        tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
        award = tree.find("{*}Award")
        ns = ET.QName(award).namespace
        info = award.find("{*}AwardInfo")
        if info is None:
            info = ET.Element(f"{{{ns}}}AwardInfo")
            award.find("{*}DP").addnext(info)
        key = ET.Element(f"{{{ns}}}BoQID")
        key.text = "71122c0f-5238-4d45-a0c5-8a42eecccce" + (
            "2" if kind == "key-changed" else "1"
        )
        info.insert(0, key)
        target = root / "generated" / f"{kind}.xml"
        tree.write(target, encoding="utf-8")
        yield xsd, target, version, phase, family, kind


def variants(samples, root):
    yield from keyed(samples, root)
    yield from quantities(samples, root)
    for xsd, path, version, phase, family, _ in samples:
        if path.parent.name not in {"72", "53"}:
            continue
        for kind in EXPECTED:
            if (kind == "pair-aligned") != (version == "3.3"):
                continue
            tree = ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))
            modify(tree, kind)
            target = root / "generated" / f"{version}-{kind}.xml"
            tree.write(target, encoding="utf-8")
            yield xsd, target, version, phase, family, kind


def category(node):
    return [
        n.attrib["RNoPart"] for n in reversed(list(node.iterancestors("{*}BoQCtgy")))
    ]


def reference(response, target):
    tree = ET.parse(response, ET.XMLParser(no_network=True, resolve_entities=False))
    with target.open("w", encoding="utf-8") as out:
        for item in tree.findall(".//{*}Itemlist/*"):
            if ET.QName(item).localname not in {"Item", "MarkupItem"}:
                continue
            print(
                "item",
                ".".join(category(item)),
                item.attrib["RNoPart"],
                item.get("RNoIndex", ""),
                item.findtext("{*}IT"),
                sep="\t",
                file=out,
            )
        for group in tree.findall(".//{*}BoQCtgy"):
            path = ".".join([*category(group), group.attrib["RNoPart"]])
            print("sum", path, group.findtext("{*}Totals/{*}Total"), sep="\t", file=out)
        value = tree.findtext(".//{*}BoQInfo/{*}Totals/{*}Total")
        print("sum", "", value, sep="\t", file=out)


def references(root, rows):
    sources = {
        path.parent.name: path
        for _, path, *_, kind, _valid in rows
        if kind == "foreign"
    }
    qty = {kind: path for _, path, *_, kind, _valid in rows if kind in Q_CASES}
    free, lump, one = qty["pair-QtyTBD"], qty["pair-LumpSumItem"], qty["pair-Qty"]
    keys = {kind: path for _, path, *_, kind, _valid in rows if kind in KEYS}
    native = {
        phase: path for _, path, _, phase, *_ in rows if path.parent.name == "sortsys"
    }
    pairs = [
        (native["83"], native["84"], []),
        (keys["key-83"], keys["key-84"], []),
        (keys["key-83"], keys["key-changed"], ["bid.key"]),
        (keys["key-83"], sources["72"], ["bid.key"]),
        (sources["71"], keys["key-84"], ["bid.key"]),
        (free, sources["72"], ["bid.quantity-missing"]),
        (free, one, []),
        (lump, one, []),
        (lump, sources["72"], []),
        (sources["71"], one, []),
        (sources["91"], sources["92"], []),
        (sources["71"], sources["72"], []),
        (sources["52"], sources["53"], ["bid.complement", "bid.complement"]),
    ]
    for _, path, version, _, _, kind, _valid in rows:
        if kind in EXPECTED:
            pairs.append(
                (sources["52" if version == "3.3" else "71"], path, EXPECTED[kind])
            )
    ava = root / "ava"
    for number in ("71", "52"):
        pairs.append((sources[number], ava / f"{number}-0.X84", []))
    # GAEB 2008-001 requires MarkLbl 61 in PerfNo 1003. BVBS 87 returns only PerfNo.
    pairs.append(
        (
            root / "files/42/Musterdatei_3.1_2008-001.X83",
            root / "files/87/2008-001.X84",
            ["bid.complement-missing"],
        )
    )
    write_pairs(root, pairs, sources)


def write_pairs(root, pairs, sources):
    with (
        (root / "pairs.tsv").open("w", encoding="utf-8") as out,
        (root / "bid-statistics.tsv").open("w", encoding="utf-8") as stats,
    ):
        for index, (request, response, codes) in enumerate(pairs):
            second = sources["72"] if request == sources["71"] else response
            if response.parent == root / "ava":
                second = root / "ava" / f"{request.parent.name}-1.X84"
            print(request, response, second, ",".join(codes) or "-", sep="\t", file=out)
            if not codes:
                write_statistics(stats, root, index, request, response, second)


def contributions(path):
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("item\t"):
            value = line.rsplit("\t", 1)[1]
            yield None if value == "-" else Decimal(value)


def write_statistics(manifest, root, index, request, response, second):
    offers = [response, second]
    choices = [(0, 1)]
    if response.parent == root / "ava":
        offers.append(response.with_name(f"{request.parent.name}-2.X84"))
        choices.extend([(), (2,), (0, 2), (0, 1, 2)])
    columns = []
    for column, source in enumerate(offers):
        path = root / f"bid-{index}-{column}.tsv"
        save_table(source, path)
        columns.append(list(contributions(path)))
    for n, selected in enumerate(choices):
        path = root / f"bid-{index}-{n}.stats"
        print(request, path, *(offers[i] for i in selected), sep="\t", file=manifest)
        with path.open("w", encoding="utf-8") as out:
            for row in zip(*columns, strict=True):
                values = [row[i] for i in selected if row[i] is not None]
                if not values:
                    print("-", file=out)
                    continue
                average = mean(values).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP)
                print(
                    len(values), min(values), max(values), average, sep="\t", file=out
                )


def save_table(source, output):
    if source.parent.name == "ava":
        shutil.copyfile(source.with_suffix(".tsv"), output)
    elif source.parent.name == "92":
        shutil.copyfile(output.parent / "ava" / "91-0.tsv", output)
    else:
        reference(source, output)


def check_table(table, path, column):
    items = iter(table)
    for line in path.read_text(encoding="utf-8").splitlines():
        kind, prefix, *values = line.split("\t")
        categories = prefix.split(".") if prefix else []
        if kind == "item":
            row = next(items)
            item, index, amount = values
            assert (row.categories, row.item, row.index) == (
                categories,
                item,
                index or None,
            )
            assert len(row.offers) == 2
            assert row.offers[column].contribution == Decimal(amount)
        else:
            assert kind == "sum"
            assert gaeb.bid_subtotal(table, column, categories) == Decimal(values[0]), (
                path,
                prefix,
            )
    assert next(items, None) is None


def check_statistics(root):
    cases = (root / "bid-statistics.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 20
    for case in cases:
        source, path, *offers = case.split("\t")
        request = gaeb.Document(Path(source).read_bytes())
        bids = [gaeb.Document(Path(p).read_bytes()) for p in offers]
        assert all(not request.check_bid(bid) for bid in bids)
        expected = Path(path).read_text(encoding="utf-8").splitlines()
        assert expected
        for row, line in zip(request.compare_bids(bids), expected, strict=True):
            actual = row.statistics()
            if line == "-":
                assert actual is None
                continue
            count, *prices = line.split("\t")
            assert isinstance(actual, gaeb.BidStatistics)
            assert type(actual.count) is int and actual.count == int(count)
            amounts = actual.minimum, actual.maximum, actual.mean
            assert all(isinstance(v, Decimal) for v in amounts)
            assert amounts == tuple(map(Decimal, prices)), (case, line)
    print(len(cases), "bid comparisons checked against decimal statistics")


def check(root):
    pairs = (root / "pairs.tsv").read_text(encoding="utf-8").splitlines()
    assert pairs
    for index, line in enumerate(pairs):
        source, reply, second, expected = line.split("\t")
        request = gaeb.Document(Path(source).read_bytes())
        response = gaeb.Document(Path(reply).read_bytes())
        issues = request.check_bid(response)
        assert ([d.code for d in issues] or ["-"]) == expected.split(","), (
            reply,
            issues,
        )
        assert all(d.line > 0 and d.column > 0 and "§" in d.message for d in issues)
        if not issues:
            table = request.compare_bids(
                [response, gaeb.Document(Path(second).read_bytes())]
            )
            for column in range(2):
                check_table(table, root / f"bid-{index}-{column}.tsv", column)
    print(len(pairs), "X83/X84 pairs checked")
    check_statistics(root)
