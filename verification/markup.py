"""GAEB 3.1 §2.8.2.11, 3.2–3.4 §4.5.4, MarkupItem 1–4."""

import subprocess
from copy import deepcopy
from decimal import Decimal
from functools import cache
from itertools import product
from pathlib import Path

import bids
import bimrails_gaeb as gaeb
from award_pairs import locations
from lxml import etree as ET
from tender import DATE, KEY, PROGRAM, name, xml

# X83/X84 schema archives, then the original GAEB or BVBS AVA documents.
SOURCES = (
    ("39", "40", "42", "42", "42"),
    ("32", "33", "34", "34", "34"),
    ("22", "22", "66", "67", "68"),
    ("12", "12", "47", "48", "49"),
    ("2", "2", "47", "48", "49"),
)
PHASES = ("83", "84", "86")


def keep(node, names):
    node[:] = [c for c in node if name(c) in names.split()]


def select_items(doc, grouped):
    prefix = "1.30.20." if grouped else "1.30.30."
    for items in doc.findall(".//{*}Itemlist"):
        keep(items, "Item MarkupItem")
        for i in list(items):
            path = ".".join([*bids.category(i), i.get("RNoPart")])
            if not path.startswith(prefix) and (grouped or path != "1.10.30.20"):
                items.remove(i)
            elif name(i) == "Item":
                keep(i, "Qty QU UP IT Description")


def template(header, sample, phase):
    target = xml(header.read_bytes())
    doc = ET.parse(
        sample,
        ET.XMLParser(no_network=True, resolve_entities=False, remove_blank_text=True),
    ).getroot()
    ns = ET.QName(doc).namespace
    keep(doc, "GAEBInfo PrjInfo Award")
    info = doc.find("{*}GAEBInfo")
    keep(info, "Version VersDate Date")
    for tag in ("Version", "VersDate"):
        info.find("{*}" + tag).text = target.findtext("{*}GAEBInfo/{*}" + tag)
    award = doc.find("{*}Award")
    keep(award, "DP AwardInfo OWN CTR BoQ" if phase == "86" else "DP AwardInfo CTR BoQ")
    award.find("{*}DP").text = phase
    details = award.find("{*}AwardInfo")
    keep(details, "Cur")
    if phase != "86" and info.findtext("{*}Version") != "3.1":
        k = ET.Element(f"{{{ns}}}BoQID")
        k.text = KEY
        details.insert(0, k)
    if (ctr := award.find("{*}CTR")) is not None:
        keep(ctr, "Address")
        keep(ctr.find("{*}Address"), "Name1 Street PCode City")
    keep(award.find("{*}BoQ/{*}BoQInfo"), "Name LblBoQ OutlCompl BoQBkdn Totals")
    for group in doc.findall(".//{*}BoQBody"):
        keep(group, "BoQCtgy Itemlist")
    for group in doc.findall(".//{*}BoQCtgy"):
        keep(group, "LblTx BoQBody Totals")
    for total in doc.findall(".//{*}Totals"):
        keep(total, "Total")
    return xml(
        ET.tostring(doc).replace(ns.encode(), ET.QName(target).namespace.encode(), 1)
    )


def listed(tree, case, phase):
    first, second = tree.findall(".//{*}MarkupItem")
    remote, local, _ = tree.findall(".//{*}Item")
    if case != "cross":
        remote.getparent().remove(remote)
        second.getparent().remove(second)
    if phase != "84" and case in {"partial", "multiple"}:
        ref = first.find("{*}MarkupSubQty")
        if case == "multiple":
            extra = deepcopy(ref)
            extra.find("{*}RefItem").set("IDRef", local.get("ID"))
            ref.addnext(extra)
            ref = extra
        sub = ET.SubElement(ref, f"{{{ET.QName(ref).namespace}}}SubQty")
        sub.text = "5.000" if case == "partial" else "4.005"


def variant(doc, case, phase):
    tree = deepcopy(doc)
    grouped = case in {"all", "marked"}
    select_items(tree, grouped)
    if not grouped:
        listed(tree, case, phase)
    elif case == "marked" and phase != "84":
        for node in tree.findall(".//{*}MarkupType"):
            node.text = "IdentAsMark"
        for item in tree.findall(".//{*}Item"):
            if item.get("RNoPart") != "20":
                marked = ET.Element(f"{{{ET.QName(item).namespace}}}MarkupIt")
                marked.text = "Yes"
                item.insert(0, marked)
    for group in reversed(tree.findall(".//{*}BoQCtgy")):
        if group.find(".//{*}Item") is None:
            group.getparent().remove(group)
    return ET.tostring(tree, encoding="utf-8")


def generate(out, rows):
    sources = {
        (p.parent.name, dp): p
        for _, p, _, dp, _, kind, _ in rows
        if kind == "foreign"
        and (p.parent.name not in {"34", "42"} or "-001." in p.name)
    }
    headers = {
        (x.parent.name, dp): (x, p, v)
        for x, p, v, dp, _, kind, _ in rows
        if kind == "valid"
    }
    for a, b, request, reply, order in SOURCES:
        targets = [headers[key, dp] for key, dp in zip((a, b, a), PHASES, strict=True)]
        originals = (
            sources[request, "83" if request in {"42", "34"} else "81"],
            sources[reply, "84"],
            sources[order, "86"],
        )
        templates = [
            template(t[1], s, dp)
            for t, s, dp in zip(targets, originals, PHASES, strict=True)
        ]
        for case in ("listed", "partial", "multiple", "cross", "all", "marked"):
            key = f"{a}-{case}"
            for dp, doc in zip(PHASES, templates, strict=True):
                (out / f"{key}.X{dp}").write_bytes(variant(doc, case, dp))
            yield key, targets[0][2], *(t[0] for t in targets)


def terms(base):
    sums, *lines = base.with_suffix(".terms").read_text(encoding="utf-8").splitlines()
    return sums.split("\t"), [row.split("\t") for row in lines]


def assign(base, phase):
    path = base.with_suffix(".X" + phase)
    doc = xml(path.read_bytes())
    sums, lines = terms(base)
    scopes = [doc.find(".//{*}BoQInfo"), *doc.findall(".//{*}BoQCtgy")]
    for node, value in zip(scopes, sums, strict=True):
        total = node.find("{*}Totals/{*}Total")
        if base.name.endswith("-all") and node is scopes[-1]:
            assert total.text == value == "1790.00"
        total.text = value
    for item, (_, tag, rate, basis, amount) in zip(
        doc.findall(".//{*}Itemlist/*"), lines, strict=True
    ):
        assert Decimal(item.findtext("{*}" + tag)) == Decimal(rate)
        if tag == "Markup":
            if base.name.endswith(("listed", "cross", "-all")):
                assert (item.findtext("{*}ITMarkup"), item.findtext("{*}IT")) == (
                    basis,
                    amount,
                )
            item.find("{*}ITMarkup").text = basis
        item.find("{*}IT").text = amount
    path.write_bytes(ET.tostring(doc, encoding="utf-8"))


def prepare(base, doc):
    _, lines = terms(base)

    def values(field):
        return {key: Decimal(value) for key, tag, value, *_ in lines if tag == field}

    bid = doc.prepare_bid(
        DATE,
        PROGRAM,
        bidder=gaeb.Bidder("Test", "Weg 1", "01234", "Ort"),
        prices=values("UP"),
        markups=values("Markup"),
    )
    assert not bid.open, (base, [d.code for d in bid.open])
    return bid.document


def wrong_amounts(base):
    # GAEB 3.1 §2.1.2, 3.2 §4.6.16, 3.3/3.4 §4.6.17. Mutate the
    # gaebboss-core amounts only after they have been assigned to the X84.
    tree = xml(base.with_suffix(".X84").read_bytes())
    markups = tree.findall(".//{*}Itemlist/{*}MarkupItem")
    markup = markups[-1] if base.name.endswith(("-all", "-marked")) else markups[0]
    fields = [
        ("amount", tree.find(".//{*}Itemlist/{*}Item/{*}IT")),
        ("basis", markup.find("{*}ITMarkup")),
        ("amount", markup.find("{*}IT")),
    ]
    for _, node in fields:
        node.text = str(Decimal(node.text) + Decimal("0.01"))
    raw = ET.tostring(tree, encoding="utf-8")
    base.with_suffix(".wrong.X84").write_bytes(raw)
    points = locations(raw, tree)
    base.with_suffix(".issues").write_text(
        "\n".join(f"bid.{code}@{points[node]}" for code, node in fields),
        encoding="utf-8",
    )


def tax_cases(base):
    # GAEB 3.1 §2.8.2.11, 3.2 §4.6.13, 3.3/3.4 §4.6.14.
    data = base.with_suffix(".X86").read_bytes()
    kinds = ("ListInSubQty", "AllInCat", "IdentAsMark")
    for kind, rate in product(kinds, ("19.00", "7")):
        tree = xml(data)
        ns = f"{{{ET.QName(tree).namespace}}}"
        left, right = tree.findall(".//{*}Itemlist/{*}Item")
        markup = tree.find(".//{*}Itemlist/{*}MarkupItem")
        for item, value in [(left, "19"), (right, rate)]:
            tax = ET.Element(ns + "VAT")
            tax.text = value
            item.find("{*}IT").addnext(tax)
            if kind == "IdentAsMark":
                mark = ET.Element(ns + "MarkupIt")
                mark.text = "Yes"
                item.insert(0, mark)
        if kind != "ListInSubQty":
            markup.find("{*}MarkupType").text = kind
            for ref in markup.findall("{*}MarkupSubQty"):
                markup.remove(ref)
        raw = ET.tostring(tree, encoding="utf-8")
        path = base.with_suffix(f".{kind}-{rate}.X86")
        path.write_bytes(raw)
        yield path, locations(raw, tree)[markup] if rate == "7" else "-"


def group_taxes(base):
    # BVBS AVA 1.30.20.70 has a separate VAT basis. Position .20 is
    # excluded from the marked variant, including its VAT rate.
    for rate in ("19", "7"):
        tree = xml(base.with_suffix(".X86").read_bytes())
        rates = ("19", "7" if base.name.endswith("-marked") else "19", rate, "7")
        for item, value in zip(tree.findall(".//{*}Item"), rates, strict=True):
            tax = ET.Element(f"{{{ET.QName(item).namespace}}}VAT")
            tax.text = value
            item.find("{*}IT").addnext(tax)
        raw = ET.tostring(tree, encoding="utf-8")
        path = base.with_suffix(f".vat-{rate}.X86")
        path.write_bytes(raw)
        first, second, _ = tree.findall(".//{*}MarkupItem")
        points = locations(raw, tree)
        yield path, f"{points[first]},{points[second]}" if rate == "7" else "-"


def taxes(out, cases):
    with (out / "tax.tsv").open("w", encoding="utf-8") as stream:
        for key, version, _, _, schema in cases:
            if key.endswith("-multiple"):
                variants = tax_cases(out / key)
            elif key.endswith(("-all", "-marked")):
                variants = group_taxes(out / key)
            else:
                continue
            for path, point in variants:
                print(schema, path, point, sep="\t", file=stream)
                yield schema, path, version, "86", "Award", "markup"


def check_taxes(out, schema):
    lines = (out / "tax.tsv").read_text(encoding="utf-8").splitlines()
    assert len(lines) == 50
    for line in lines:
        xsd, path, point = line.split("\t")
        doc = gaeb.Document(Path(path).read_bytes())
        assert not doc.diagnostics and not schema(Path(xsd)).validate(doc)
        expected = [f"markup.vat@{p}" for p in point.split(",") if p != "-"]
        assert [
            f"{d.code}@{d.line}:{d.column}" for d in doc.check_rules()
        ] == expected, path


def run(root, rows, verdicts):
    out = root / "markup"
    out.mkdir(exist_ok=True)
    cases = list(generate(out, rows))
    assert len(cases) == 30
    with (out / "cases.tsv").open("w", encoding="utf-8") as stream:
        for row in cases:
            print(*row, sep="\t", file=stream)
    cargo = Path(__file__).with_name("ava") / "Cargo.toml"
    cmd = ["cargo", "run", "--locked", "--manifest-path", cargo, "--", root, "markup"]
    subprocess.run(cmd, check=True)
    probes = []
    for key, v, x, y, z in cases:
        base = out / key
        for phase in ("84", "86"):
            assign(base, phase)
        bids.reference(base.with_suffix(".X84"), base.with_suffix(".tsv"))
        bid = prepare(base, gaeb.Document(base.with_suffix(".X83").read_bytes()))
        base.with_suffix(".bid.X84").write_bytes(bid.to_bytes())
        wrong_amounts(base)
        for schema, suffix in [
            (x, ".X83"),
            (y, ".X84"),
            (z, ".X86"),
            (y, ".bid.X84"),
            (y, ".wrong.X84"),
        ]:
            path = base.with_suffix(suffix)
            probes.append((schema, path, v, suffix[-2:], "Award", "markup"))
    probes.extend(taxes(out, cases))
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as stream:
        for probe in sorted(probes):
            print(*probe, sep="\t", file=stream)
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * 200, [a for a in answers if a != "valid"][:3]


def numbers(doc):
    return [
        (f.name, f.value)
        for f in doc.decimals
        if f.name in {"UP", "ITMarkup", "Markup", "IT", "Total"}
    ]


def check(root):
    schema = cache(gaeb.Schema)
    out = root / "markup"
    check_taxes(out, schema)
    cases = (out / "cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 30
    for row in cases:
        key, version, x, y, z = row.split("\t")
        base = out / key
        request, answer, order = [
            gaeb.Document(base.with_suffix(".X" + p).read_bytes()) for p in PHASES
        ]
        result = prepare(base, request)
        assert result.to_bytes() == base.with_suffix(".bid.X84").read_bytes()
        for path, doc, phase in zip(
            (x, y, z, y), (request, answer, order, result), (*PHASES, "84"), strict=True
        ):
            assert not doc.diagnostics and (doc.version, doc.phase) == (version, phase)
            assert not doc.check_rules() and not schema(Path(path)).validate(doc), key
        assert not request.check_bid(answer) and not request.check_bid(result)
        wrong = gaeb.Document(base.with_suffix(".wrong.X84").read_bytes())
        assert not schema(Path(y)).validate(wrong)
        expected = base.with_suffix(".issues").read_text(encoding="utf-8").splitlines()
        found = request.check_bid(wrong)
        assert [f"{d.code}@{d.line}:{d.column}" for d in found] == expected, key
        assert numbers(answer) == numbers(result), key
        rows = request.compare_bids([answer, result])
        for column in range(2):
            bids.check_table(rows, base.with_suffix(".tsv"), column)
        (bill,) = order.bill_totals()
        assert bill.net == Decimal(terms(base)[0][0])
    print(len(cases), "surcharge cases checked with System.Xml and gaebboss-core")
