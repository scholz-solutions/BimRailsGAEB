"""GAEB §2.1.2, 3.1 §§2.7.4.2, 2.8.2.1/8, 3.2 §§4.4.2, 4.6.4/10, 3.3–3.4 §§4.4.2, 4.6.5/11.
X83/84/86 tgSubDescr and official BVBS 91, 71, 52 lead item 002.003.0010.
"""

from copy import deepcopy
from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from awards import rows
from bvbs_offer import vat
from complement_keys import PRICES, derive, templates
from lxml import etree as ET
from remark_answers import diagnostics, marks
from tender import DATE, PROGRAM, name, xml

PARTS = ("500.000", "350.000", "400.000", "0.000")


def parts(tree):
    return tree.findall(".//{*}SubDescr")


def element(node, tag, text):
    child = ET.Element(f"{{{ET.QName(node).namespace}}}{tag}")
    child.text = text
    return child


def labels(root, key, tree):
    info = tree.find(".//{*}BoQInfo")
    if info.find("{*}NoUPComps") is not None:
        return
    published = xml((root / f"components/{key}.X83").read_bytes())
    tail = info.findall("{*}BoQBkdn")[-1]
    for node in published.find(".//{*}BoQInfo"):
        if name(node) == "NoUPComps" or name(node).startswith("LblUPComp"):
            child = element(info, name(node), node.text)
            child.attrib.update(node.attrib)
            tail.addnext(child)
            tail = tail.getnext()


def setup(root, key, free, docs):
    source, bid, order = (tree for _, tree in docs)
    if key == "22":
        # BVBS 71 has leading zeros on numeric levels (GAEB 3.2 §4.2.1).
        for _, tree in docs:
            for n in tree.xpath("//*[@RNoPart]"):
                n.set("RNoPart", str(int(n.get("RNoPart"))))
    for tree in (source, order):
        labels(root, key, tree)
        first, second = parts(tree)
        first.find("{*}UPSpec").addnext(element(first, "UPBkdn", "Yes"))
        second.find("{*}UPSpec").addnext(element(second, "UPBkdn", "No"))
    for tree in (bid, order):
        first = parts(tree)[0]
        for i, value in enumerate(PARTS, 1):
            first.append(element(first, f"UPComp{i}", value))
    # In 3.1 QtyTBD would force a predefined Qty, contrary to §2.8.2.8.
    if free:
        for tree in (source, order):
            first = parts(tree)[0]
            first.find("{*}QtySpec").addnext(element(first, "QtyTBD", "Yes"))
            first.remove(first.find("{*}QU"))
        first = parts(source)[0]
        first.remove(first.find("{*}Qty"))
        entry = parts(bid)[0]
        entry.find("{*}UP").addprevious(element(entry, "Qty", "2.000"))


def controls(source, bid, order, free):
    yield "request", "83", source, None, None
    yield "reference", "84", bid, None, None
    yield "reference", "86", order, None, None
    denied = deepcopy(source)
    parts(denied)[1].find("{*}UPSpec").text = "No"
    yield "denied", "83", denied, None, None
    wrong = deepcopy(bid)
    second = parts(wrong)[1]
    second.find("{*}UP").addprevious(element(second, "Qty", "3.001"))
    yield "fixed", "84", wrong, "bid.quantity", second
    for phase, base, code in (
        ("84", bid, "bid.unexpected"),
        ("86", order, "award.position"),
    ):
        wrong = deepcopy(base)
        lead = parts(wrong)[0].getparent()
        extra = deepcopy(parts(wrong)[1])
        extra.find("{*}SubDNo").text = "03"
        lead.append(extra)
        yield "extra", phase, wrong, code, extra
    lead.remove(extra)
    lead.remove(parts(wrong)[1])
    yield "absent", "86", wrong, "award.position", lead
    for tag, code in (("UPComp4", "components"), ("Qty", "quantity")):
        if tag == "Qty" and not free:
            continue
        tree = deepcopy(order)
        field = parts(tree)[0].find("{*}" + tag)
        field.text = "0.001"
        yield code, "86", tree, "award." + code, field


def options(root, label):
    values = list(rows(root / f"bvbs-offer/{label[4:6]}.tsv"))
    return {
        "bidder": gaeb.Bidder(*values[0][1:]),
        "vat": vat(map(tuple, values)),
        "prices": {r[1]: Decimal(r[2]) for r in values if r[0] == "UP"},
        "markups": {r[1]: Decimal(r[2]) for r in values if r[0] == "Markup"},
        "complements": {(r[1], r[2]): r[3] for r in values if r[0] == "text"},
    }


def answers(item, free, mode):
    if mode == "empty":
        return {}
    qty = Decimal("2.000") if free and mode != "quantity" else None
    split = () if mode == "components" else tuple(map(Decimal, PARTS))
    offered = {}
    if mode != "second":
        offered[item, 1] = gaeb.SubBid(Decimal(PRICES[0]), qty, split)
    if mode != "price":
        offered[item, 2] = gaeb.SubBid(price=Decimal(PRICES[1]))
    return offered


def prepare(request, params, item, mode):
    bids = answers(item, request.version != "3.1", mode)
    return request.prepare_bid(DATE, PROGRAM, **params, subitems=bids)


def rejected(request, denied, params, item):
    price = gaeb.SubBid(price=Decimal(1))
    bad = Decimal("0.0001")
    zeros = (Decimal(0),) * 4
    invalid = [
        (request, ("unknown", 1), price, "id"),
        (request, (item, 3), price, "id"),
        (denied, (item, 2), price, "input"),
        (request, (item, 2), gaeb.SubBid(quantity=Decimal(33)), "input"),
        (request, (item, 2), gaeb.SubBid(price=bad), "input"),
        (request, (item, 2), gaeb.SubBid(price=Decimal(10**10)), "input"),
        (request, (item, 1), gaeb.SubBid(components=zeros), "components"),
    ]
    for count in (5, 7):
        split = gaeb.SubBid(price=Decimal(0), components=(Decimal(0),) * count)
        invalid.append((request, (item, 1), split, "components"))
    if request.version != "3.1":
        wrong = gaeb.SubBid(price=Decimal(1), components=zeros)
        invalid.append((request, (item, 1), wrong, "components"))
        for qty in (bad, Decimal(10**8)):
            invalid.append((request, (item, 1), gaeb.SubBid(quantity=qty), "input"))
    for doc, key, answer, code in invalid:
        try:
            doc.prepare_bid(DATE, PROGRAM, **params, subitems={key: answer})
        except ValueError as exc:
            assert f"phase.{code}" in str(exc), (key, exc)
        else:
            raise AssertionError((key, code))


def missing(source, bid, item, free, mode):
    wanted = [(2, "price", "offer-missing"), (1, "components", "components")]
    if free:
        wanted.append((1, "quantity", "quantity-missing"))
    if mode in ("empty", "second"):
        wanted.append((1, "price", "offer-missing"))
    if mode == "second":
        wanted = wanted[1:]
    request, reply = xml(source), xml(bid)
    lead = reply.find(f".//{{*}}Item[@ID='{item}']")
    by_number = {int(n.findtext("{*}SubDNo")): n for n in parts(reply)}
    pending, errors = [], []
    for i, phase, code in wanted:
        if mode in (phase, "empty", "second"):
            pending.append(("phase." + phase, parts(request)[i - 1]))
            errors.append(("bid." + code, by_number.get(i, lead)))
    return marks(source, request, *pending), marks(bid, reply, *errors)


def inspect(raw, mode, free, order=False):
    indices = {"empty": (), "price": (0,), "second": (1,)}.get(mode, (0, 1))
    for i, node in zip(indices, parts(xml(raw)), strict=True):
        assert int(node.findtext("{*}SubDNo")) == i + 1
        assert node.findtext("{*}UP") == PRICES[i]
        qty = (
            ("2.000", "3.000")[i]
            if order or (free and not i and mode != "quantity")
            else None
        )
        assert node.findtext("{*}Qty") == qty
        values = tuple(n.text for n in node if name(n).startswith("UPComp"))
        assert values == (PARTS if not i and mode != "components" else ())


def cases(root, out, label, free, docs, save):
    source, reply, order = (tree for _, tree in docs)
    item = parts(source)[0].getparent().get("ID")
    for mode, phase, tree, code, node in controls(source, reply, order, free):
        raw = ET.tostring(tree, encoding="utf-8")
        save(mode, phase, raw)
        if code:
            q, t = (mode, "-") if phase == "84" else ("reference", mode)
            yield "-", "request", q, t, "-", marks(raw, tree, (code, node))
    raw = (out / "reference.X84").read_bytes()
    blocked = marks(raw, reply, ("bid.price", parts(reply)[1]))
    yield "-", "denied", "reference", "-", "-", blocked
    yield "-", "request", "reference", "reference", "-", "-"
    request = (out / "request.X83").read_bytes()
    params = options(root, label)
    for mode in [
        "full",
        "empty",
        "second",
        "price",
        "components-missing",
        *(["quantity-missing"] if free else []),
    ]:
        field = mode.split("-")[0]
        bid = prepare(gaeb.Document(request), params, item, field).document
        raw = bid.to_bytes()
        inspect(raw, field, free)
        save(mode, "84", raw)
        if mode == "full":
            contract = derive(gaeb.Document(request), bid, label)
            inspect(contract, field, free, True)
            save(mode, "86", contract)
        yield (
            field,
            "request",
            mode,
            mode if mode == "full" else "-",
            *missing(request, raw, item, free, field),
        )


def edition(root, out, entry, probes):
    key, v, label, owner, docs = entry
    free = v != "3.1"
    setup(root, key, free, docs)
    folder = out / key
    folder.mkdir(exist_ok=True)
    schemas = dict(zip(("83", "84", "86"), (x for x, _ in docs), strict=True))

    def save(mode, phase, raw):
        path = folder / f"{mode}.X{phase}"
        path.write_bytes(raw)
        probes.append((schemas[phase], path, v, phase, "Award", "bid"))

    with (folder / "pairs.tsv").open("w", encoding="utf-8") as file:
        for row in cases(root, folder, label, free, docs, save):
            print(*row, file=file, sep="\t")
    item = parts(docs[0][1])[0].getparent().get("ID")
    return key, v, label, owner, item


def run(root, verdicts):
    out = root / "sub_offers"
    out.mkdir(exist_ok=True)
    probes = []
    with (out / "cases.tsv").open("w", encoding="utf-8") as casefile:
        for entry in templates(root):
            print(*edition(root, out, entry, probes), file=casefile, sep="\t")
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as file:
        for row in sorted(probes):
            print(*row, file=file, sep="\t")
    for row, status in zip(rows(manifest), verdicts(root, manifest), strict=True):
        assert status == "valid", (row, status)


def check_edition(root, entry):
    key, v, label, _, item = entry
    folder = root / "sub_offers" / key
    params = options(root, label)

    def read(stem, phase):
        return gaeb.Document((folder / f"{stem}.X{phase}").read_bytes())

    rejected(read("request", 83), read("denied", 83), params, item)
    probes = list(rows(folder / "pairs.tsv"))
    assert len(probes) == (12 if v == "3.1" else 14)
    for mode, s, b, c, pending, expected in probes:
        source, bid = read(s, 83), read(b, 84)
        if mode != "-":
            trial = prepare(source, params, item, mode)
            assert diagnostics(trial.open) == pending, (key, mode, trial.open, pending)
            assert trial.document.to_bytes() == bid.to_bytes()
        errors = source.check_bid(bid)
        if c != "-":
            assert not errors, (key, mode, errors)
            order = read(c, 86)
            if mode == "full":
                assert derive(source, bid, label) == order.to_bytes()
            errors = source.check_award(bid, order)
        assert diagnostics(errors) == expected, (key, s, b, c, errors, expected)


def check(root):
    out = root / "sub_offers"
    schema = None
    previous = None
    for x, path, *_ in rows(out / "probe.tsv"):
        if previous != x:
            previous, schema = x, gaeb.Schema(Path(x))
        assert not schema.validate(gaeb.Document(Path(path).read_bytes())), path
    editions = list(rows(out / "cases.tsv"))
    assert len(editions) == 5
    for entry in editions:
        check_edition(root, entry)
