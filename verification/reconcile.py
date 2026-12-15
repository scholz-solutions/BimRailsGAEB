from decimal import Decimal
from itertools import chain, permutations, product
from pathlib import Path

import bimrails_gaeb as gaeb
from costs import add_wages
from lxml import etree as ET
from valuation import amounts

MISSING = {"missing-project", "wrong-project"}
CASES = MISSING | {"native", "project"}


def parse(path):
    return ET.parse(path, ET.XMLParser(no_network=True, resolve_entities=False))


def add(parent, name, value=None, **attributes):
    ns = ET.QName(parent).namespace
    node = ET.SubElement(parent, f"{{{ns}}}{name}", **attributes)
    node.text = value
    return node


def embedded(header, phase, source, prefix):
    tree = parse(header)
    ns = ET.QName(tree.getroot()).namespace

    award = parse(source).find("{*}Award")
    bill = award.find("{*}BoQ")
    old = ET.QName(bill).namespace
    bill = ET.fromstring(ET.tostring(bill).replace(old.encode(), ns.encode(), 1))
    costs = tree.find("{*}ElementalCosting")
    costs.find("{*}DP").addnext(bill)
    currency = award.findtext("{*}AwardInfo/{*}Cur")
    assert currency == "EUR"
    add(costs.find("{*}ECInfo"), "Cur", currency)

    # GAEB 3.3/3.4 §§10.1–2, Lib5x tgBoQItemRef: local IDs, explicit full portions.
    body = costs.find("{*}ECBody")
    for i, item in enumerate(bill.findall(".//{*}Itemlist/{*}Item"), 1):
        key = f"{prefix}_{i}"
        item.set("ID", key)
        element = add(body, "CostElement", ID=f"cost_{key}")
        if phase.endswith(".1"):
            element.set("ElePart", str(i))
        else:
            add(element, "EleNo", str(i))
        add(add(element, "Descr"), "span", item.findtext(".//{*}span"))
        add(element, "QU", item.findtext("{*}QU"))
        ref = add(add(element, "RefGroup"), "BoQItemRef", IDRef=key, Type="base")
        add(ref, "Portion", "100")
    return tree


def add_cost(parent, phase, item, group, i):
    part = item.attrib["RNoPart"]
    element = add(parent, "CostElement", ID=f"part_{i}")
    if phase.endswith(".1"):
        element.set("ElePart", part)
    else:
        add(element, "EleNo", f"{group}.{part}")
    add(add(element, "Descr"), "span", item.findtext(".//{*}span"))
    fields = ("Qty", "QU", "UP") if i % 2 == 0 else ("QU", "IT")
    for field in fields:
        value = item.findtext("{*}" + field)
        assert value is not None
        add(element, field, value)
    return element


# GAEB 3.3 p. 75 and 3.4 p. 76, §§10.1–2: ElePart is relative, EleNo complete.
def native(header, phase, source, kind):
    tree = parse(header)
    costs = tree.find("{*}ElementalCosting")
    bill = parse(source).find("{*}Award/{*}BoQ")
    name = bill.findtext("{*}BoQInfo/{*}Name")
    (section,) = bill.findall("{*}BoQBody/{*}BoQCtgy")
    level = section.attrib["RNoPart"]
    group = "314" if kind == "project" else level
    add(costs.find("{*}ECInfo"), "Cur", "EUR")
    root = costs.find("{*}ECBody")
    container = "ECCtgy" if phase.startswith("50") else "CostElement"
    parent = add(root, container, ID="group")
    if phase.endswith(".1"):
        parent.set("ElePart", group)
    else:
        add(parent, "EleNo", "300")
    add(add(parent, "Descr"), "span", section.findtext("{*}LblTx/{*}p/{*}span"))
    if container == "ECCtgy":
        parent = add(parent, "ECBody")
    else:
        add(parent, "QU", "St")
    for i, item in enumerate(section.findall("{*}BoQBody/{*}Itemlist/{*}Item")):
        part = item.attrib["RNoPart"]
        element = add_cost(parent, phase, item, group, i)
        if phase.startswith("51") and not (i == 0 and kind == "missing-project"):
            # Lib5x tgProjectBoQItemRef identifies a position in a named external bill.
            ref = add(add(element, "RefGroup"), "ProjectBoQItemRef")
            add(ref, "BoQName", "Other" if i == 0 and kind == "wrong-project" else name)
            add(ref, "BoQItemRNo", f"{level}.{part}")
    return tree


def variants(cases, root):
    for xsd, path, version, phase, family, kind in cases:
        if kind != "valid" or phase not in {"50.1", "50.2", "51.1", "51.2"}:
            continue
        source = root / (
            "ava/reconcile.X86"
            if phase.startswith("51")
            else "files/sortsys/sortsys.x86"
        )
        target = root / "generated" / f"{version}-{phase}-embedded.xml"
        embedded(path, phase, source, f"lv{version}_{phase}").write(
            target, encoding="utf-8"
        )
        yield xsd, target, version, phase, family, "embedded"
        for case in sorted(CASES) if phase.startswith("51") else ("native",):
            target = root / "generated" / f"{version}-{phase}-{case}.xml"
            native(path, phase, source, case).write(target, encoding="utf-8")
            yield xsd, target, version, phase, family, case


def inputs(rows):
    for _, path, _, phase, _, kind, valid in rows:
        if kind not in CASES | {"reconcile", "embedded"} and not (
            path.parent.name == "sortsys" and phase in {"52", "86"}
        ):
            continue
        assert valid
        changed = kind == "reconcile" or phase.startswith("51")
        yield path, phase, int(changed), kind


def comparisons(rows):
    embedded, native, links, bills = [], [], [], []
    for entry in inputs(rows):
        _, phase, _, kind = entry
        if kind not in CASES:
            embedded.append(entry)
        if kind == "native":
            native.append(entry)
        if kind in CASES and phase.startswith("51"):
            links.append(entry)
        if phase in {"52", "86"}:
            bills.append(entry)
    assert (len(embedded), len(native), len(links), len(bills)) == (11, 8, 16, 3)
    return chain(
        permutations(embedded, 2),
        permutations(native, 2),
        product(links, bills),
        product(bills, links),
    )


# GAEB 3.3/3.4 §§4.5.4, 4.6.17 and Lib5x tgMarkupItem. AllInCat
# covers every preceding position in the sole section of the Sortsys bill.
def markup(tree, phase, operands, amount, total):
    bill = tree.find(".//{*}BoQ")
    if phase == "52":
        # Sortsys includes wage costs without declaring the cost type.
        add_wages(bill)
    for value in bill.findall(".//{*}Totals/{*}Total"):
        value.text = str(total)
    listing = bill.find(".//{*}Itemlist")
    line = add(listing, "MarkupItem", ID="extra", RNoPart="90")
    add(line, "MarkupType", "AllInCat")
    _, base, rate, discount = operands
    if phase != "52":
        add(line, "ITMarkup", base)
    add(line, "Markup", rate)
    add(line, "DiscountPcnt", discount)
    if phase in {"52", "86"}:
        add(line, "IT", str(amount))
    text = line
    for tag in ("Description", "CompleteText", "DetailTxt", "Text", "p"):
        text = add(text, tag)
    add(text, "span", "Zuschlag")


# GAEB 3.3/3.4 Lib5x tgBoQItemRef/AddItem: move one operand of the
# independent AVA result to AddItem. The other remains on the original Item.
def overridden(source, phase, issue):
    tree = parse(source)
    index, field = (0, "UP") if phase.endswith(".1") else (1, "Qty")
    item = tree.findall(".//{*}Itemlist/{*}Item")[index]
    ref = tree.findall(".//{*}BoQItemRef")[index]
    assert ref.get("IDRef") == item.get("ID")
    value = item.find("{*}" + field)
    extra = add(ref, "AddItem", ID="replacement", RNoPart=item.get("RNoPart"))
    add(extra, field, value.text)
    value.text = "1.000"
    if (total := item.find("{*}IT")) is not None:
        item.remove(total)
    if issue == "bill.reference":
        ref.set("IDRef", tree.find(".//{*}BoQ").get("ID"))
    elif issue == "bill.ambiguous":
        other = add(ref.getparent(), "BoQItemRef", IDRef=item.get("ID"), Type="base")
        add(
            add(other, "AddItem", ID="conflict", RNoPart=item.get("RNoPart")),
            field,
            "2.000",
        )
    return tree


def override_pairs(root, rows, stream):
    bill = root / "files/sortsys/sortsys.x52"
    sources = {}
    for xsd, source, v, phase, family, kind, _ in rows:
        if kind != "embedded":
            continue
        i = int(phase.startswith("51"))
        issues = ("", "bill.reference", "bill.ambiguous") if phase == "51.1" else ("",)
        for issue in issues:
            path = root / "reconcile" / f"override-{v}-{issue or 'item'}.X{phase}"
            overridden(source, phase, issue).write(path, encoding="utf-8")
            print(xsd, path, v, phase, family, "override", file=stream, sep="\t")
            if issue:
                yield path, bill, issue
                yield bill, path, issue
            else:
                sources[v, phase] = path
                yield path, bill, root / "ava" / f"reconcile-{i}0.tsv"
                yield bill, path, root / "ava" / f"reconcile-0{i}.tsv"
    for (v, phase), path in sources.items():
        if phase.startswith("51"):
            catalog = sources[v, phase.replace("51", "50")]
            yield path, catalog, root / "ava/reconcile-10.tsv"
            yield catalog, path, root / "ava/reconcile-01.tsv"


def sample(root, stream, source, tree, label):
    xsd, _, version, phase, family, *_ = source
    path = root / "reconcile" / f"{version}-{label}.X{phase}"
    tree.write(path, encoding="utf-8")
    print(xsd, path, version, phase, family, label, file=stream, sep="\t")
    return path


# Lib5x tgCostElement, tgProjectBoQItemRef and XSD 1.0 §3.3.1.
# xs:normalizedString replaces each tab or line break with one space.
def named_pairs(root, rows, stream):
    bill = next(r for r in rows if r[1].parent.name == "sortsys" and r[3] == "86")
    tree = parse(bill[1])
    tree.find(".//{*}BoQInfo/{*}Name").text = "Muster\rAuftrag"
    project = sample(root, stream, bill, tree, "name")
    for row in rows:
        if row[5] != "project":
            continue
        tree = parse(row[1])
        for label, gap in (("name", "\n"), ("spaces", "  ")):
            for n in tree.findall(".//{*}ProjectBoQItemRef/{*}BoQName"):
                n.text = "Muster" + gap + "Auftrag"
            link = sample(root, stream, row, tree, label)
            if label == "name":
                yield project, link, root / "ava/reconcile-01.tsv"
                yield link, project, root / "ava/reconcile-10.tsv"
            else:
                yield project, link, "bill.reference"
                yield link, project, "bill.reference"
    yield from keyed_pairs(root, rows, stream)


def keyed_catalogs(root, rows, stream):
    for row in rows:
        _, path, version, phase, _, kind, _ = row
        if kind != "native":
            continue
        tree = parse(path)
        gap = "\t" if phase.startswith("50") else " "
        for n in tree.findall(".//*[@ElePart]"):
            label = "A" if n.get("ID") == "group" else "X"
            n.set("ElePart", label + gap + n.get("ElePart"))
        for n in tree.findall(".//{*}EleNo"):
            n.text = "A" + gap + n.text.replace(".", ".X" + gap)
        yield (version, phase), sample(root, stream, row, tree, "key")


def keyed_pairs(root, rows, stream):
    catalog = dict(keyed_catalogs(root, rows, stream))
    for i, j in ((0, 1), (1, 0)):
        base = root / "ava" / f"reconcile-{i}{j}.tsv"
        ref = root / "reconcile" / f"key-{i}{j}.tsv"
        with ref.open("w", encoding="utf-8") as file:
            for line in base.read_text(encoding="utf-8").splitlines():
                group, part, rest = line.split("\t", 2)
                print("A " + group, "X " + part, rest, sep="\t", file=file)
        for (version, phase), path in catalog.items():
            if phase.startswith(f"5{i}"):
                suffix = "1" if phase.endswith(".2") else "2"
                yield path, catalog[version, f"5{j}.{suffix}"], ref


def reported_pairs(root, rows, stream):
    # X52 and Lib5x tgItem/IT already include the discount, even without UP.
    bill = root / "files/sortsys/sortsys.x86"
    base = root / "ava/reconcile-00.tsv"
    first, rest = base.read_text(encoding="utf-8").split("\n", 1)
    original = first.split("\t")[3]
    changed = (
        (root / "ava/reconcile-01.tsv").read_text(encoding="utf-8").split("\n", 1)[0]
    )
    missing = root / "reconcile/missing.tsv"
    missing.write_text(f"01\t1\t\t{original}\t-\t-\n{rest}", encoding="utf-8")
    updated = root / "reconcile/updated.tsv"
    updated.write_text(changed + "\n" + rest, encoding="utf-8")
    for row in rows:
        _, path, _, phase, _, kind, _ = row
        if kind != "embedded" and not (path.parent.name == "sortsys" and phase == "52"):
            continue
        tree = parse(path)
        if phase == "52":
            add_wages(tree.find(".//{*}BoQ"))
        item = tree.find(".//{*}Itemlist/{*}Item")
        price = item.find("{*}UP")
        if item.find("{*}IT") is None:
            total = ET.Element(f"{{{ET.QName(item).namespace}}}IT")
            total.text = changed.split("\t")[4]
            price.addnext(total)
        item.remove(item.find("{*}Qty") if phase.endswith(".2") else price)
        source = sample(root, stream, row, tree, "reported")
        i = int(phase.startswith("51"))
        yield source, bill, root / "ava" / f"reconcile-{i}0.tsv"
        yield bill, source, root / "ava" / f"reconcile-0{i}.tsv"
        if phase == "50.1":
            ref = tree.find(".//{*}BoQItemRef")
            assert ref.get("IDRef") == item.get("ID")
            extra = add(ref, "AddItem", ID="replacement", RNoPart=item.get("RNoPart"))
            qty = add(extra, "Qty", "0" + item.findtext("{*}Qty"))
            yield bill, sample(root, stream, row, tree, "same"), base
            qty.text = "1.000"
            yield bill, sample(root, stream, row, tree, "stale"), missing
            add(extra, "IT", changed.split("\t")[4])
            yield bill, sample(root, stream, row, tree, "updated"), updated


def additional(root, rows, verdicts):
    out = root / "reconcile"
    out.mkdir(exist_ok=True)
    data = []
    for xsd, source, v, phase, family, kind, valid in rows:
        if kind != "embedded" and not (
            source.parent.name == "sortsys" and phase in {"52", "86"}
        ):
            continue
        assert valid
        tree = parse(source)
        base = tree.findtext(".//{*}BoQInfo/{*}Totals/{*}Total")
        rate = {"52": "1.75", "86": "3.25"}.get(
            phase, "2.225" if phase.endswith(".1") else "2.75"
        )
        data.append((xsd, v, phase, family, tree, ("MarkupItem", base, rate, "1.5")))
    prices = amounts([row[-1] for row in data])
    sums = amounts([("Sum", row[1], str(value), "0") for row, value in prices.items()])
    manifest = out / "probe.tsv"
    docs = []
    with manifest.open("w", encoding="utf-8") as probes:
        for xsd, v, phase, family, tree, row in data:
            value = str(prices[row])
            markup(tree, phase, row, value, sums["Sum", row[1], value, "0"])
            path = out / f"{v}.X{phase}"
            tree.write(path, encoding="utf-8")
            print(xsd, path, v, phase, family, "markup", sep="\t", file=probes)
            docs.append((path, int(phase.startswith("51")), value))
        overrides = list(override_pairs(root, rows, probes))
        overrides.extend(named_pairs(root, rows, probes))
        overrides.extend(reported_pairs(root, rows, probes))
    assert verdicts(root, manifest) == ["valid"] * 54
    return docs, overrides


def extra_pairs(root, rows, verdicts):
    docs, overrides = additional(root, rows, verdicts)
    yield from overrides
    diffs = amounts(
        [("Difference", b, a, "0") for (_, _, a), (_, _, b) in permutations(docs, 2)]
    )
    for i, ((left, x, a), (right, y, b)) in enumerate(permutations(docs, 2)):
        base = root / "ava" / f"reconcile-{x}{y}.tsv"
        target = root / "reconcile" / f"{i}.tsv"
        delta = diffs["Difference", b, a, "0"]
        lines = base.read_text(encoding="utf-8").splitlines()
        # Positions unique to the right-hand bill follow all left-hand ones.
        first_right = next(
            (j for j, line in enumerate(lines) if line.split("\t")[3] == "-"),
            len(lines),
        )
        lines.insert(first_right, f"01\t90\t\t{a}\t{b}\t{delta}")
        target.write_text("\n".join(lines) + "\n", encoding="utf-8")
        yield left, right, target


def references(root, rows, verdicts):
    with (root / "reconcile.tsv").open("w", encoding="utf-8") as out:
        for (left, a, i, x), (right, b, j, y) in comparisons(rows):
            if a == b == "86":
                continue
            expected = (
                "bill.reference"
                if x in MISSING or y in MISSING
                else root / "ava" / f"reconcile-{i}{j}.tsv"
            )
            print(left, right, expected, sep="\t", file=out)
        for pair in extra_pairs(root, rows, verdicts):
            print(*pair, sep="\t", file=out)


def check_row(row, line, pair):
    path, item, index, *amounts = line.split("\t")
    assert (row.categories, row.item, row.index) == (
        path.split("."),
        item,
        index or None,
    )
    values = row.left, row.right, row.difference
    for actual, amount in zip(values, amounts, strict=True):
        if amount == "-":
            assert actual is None, (pair, line)
        else:
            assert isinstance(actual, Decimal) and actual == Decimal(amount), (
                pair,
                line,
            )


def check(root):
    pairs = (root / "reconcile.tsv").read_text(encoding="utf-8").splitlines()
    for row in (root / "reconcile/probe.tsv").read_text(encoding="utf-8").splitlines():
        xsd, source, *_ = row.split("\t")
        doc = gaeb.Document(Path(source).read_bytes())
        assert not gaeb.Schema(Path(xsd)).validate(doc) and not doc.check_rules(), (
            source
        )
    assert len(pairs) == 430
    rejected = 0
    for pair in pairs:
        source, target, table = pair.split("\t")
        left = gaeb.Document(Path(source).read_bytes())
        right = gaeb.Document(Path(target).read_bytes())
        if table in {"bill.reference", "bill.ambiguous"}:
            try:
                left.reconcile_items(right)
            except ValueError as error:
                assert str(error).startswith(f"{table} at "), pair
                rejected += 1
                continue
            raise AssertionError(pair)
        expected = Path(table).read_text(encoding="utf-8").splitlines()
        assert expected
        for row, line in zip(left.reconcile_items(right), expected, strict=True):
            check_row(row, line, pair)
    assert rejected == 64
    print(
        len(pairs) - rejected,
        "X50–X52 and X86 comparisons checked against gaebboss-core",
    )
    print(rejected, "invalid or ambiguous bill references rejected")
