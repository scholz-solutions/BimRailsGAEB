"""X85 tgSubDescr, GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3/3.4 §4.6.15."""

from decimal import Decimal
from pathlib import Path
from unittest import TestCase

import bimrails_gaeb as gaeb
from alternatives import REFERENCE, item_fields
from awards import rows
from mapping_keys import IdentityKey
from profiles import entries
from sub_offers import PARTS, PRICES, answers, options, parts
from tender import DATE, PROGRAM, name, xml


def bindings(request, item):
    check = TestCase()
    value = answers(item, True, "full")[item, 1]
    expected = (PRICES[0], "2.000", *PARTS)
    actual = (value.price, value.quantity, *value.components)
    for amount, text in zip(actual, expected, strict=True):
        assert (
            isinstance(amount, Decimal)
            and amount.as_tuple() == Decimal(text).as_tuple()
        )
    blank = gaeb.SubBid()
    assert blank.price is blank.quantity is None and blank.components == ()
    assert gaeb.SubBid(components=[None]).components == (None,)
    duplicate = {(IdentityKey(item), 1): x for x in (value, blank)}
    assert len(duplicate) == 2
    for op in (request.prepare_bid, request.prepare_alternative):
        check.assertRaisesRegex(
            ValueError, "duplicate key", op, DATE, PROGRAM, subitems=duplicate
        )
        for key in (item, (item, True), (item, "1")):
            check.assertRaises(TypeError, op, DATE, PROGRAM, subitems={key: value})
        for n in (-1, 256):
            check.assertRaises(
                OverflowError, op, DATE, PROGRAM, subitems={(item, n): value}
            )


def inspect(source, raw, item, mode, old):
    before, after = xml(source), xml(raw)
    original = {n.get("ID"): n for n in before.findall(".//{*}Item")}
    lines = after.findall(".//{*}Item")
    ids = [item] if mode == "difference" else list(original)
    assert [n.get("ID") for n in lines] == ids
    for line in lines:
        changed = line.get("ID") == item and mode != "Identical"
        status = "Modified" if changed else "Identical"
        assert line.findtext("{*}AlterBidStatus", "Identical") == status
    lead = parts(after)[0].getparent()
    item_fields(
        original[item], lead, "Identical" if mode == "Identical" else "Modified", old
    )
    assert lead.findtext("{*}SumDescr") == "Yes"
    assert len(parts(after)) == 2
    for i, (src, dst) in enumerate(zip(parts(before), parts(after), strict=True)):
        assert dst.getparent() is lead
        for field in src:
            copied = dst.find("{*}" + name(field))
            assert copied is not None and list(copied.itertext()) == list(
                field.itertext()
            )
        assert dst.findtext("{*}Qty") == ("2.000", "3.000")[i]
        assert dst.findtext("{*}UP") == PRICES[i]
        split = {name(n): n.text for n in dst if name(n).startswith("UPComp")}
        assert split == {
            f"UPComp{j}": p for j, p in enumerate(PARTS if not i else (), 1)
        }


def prepare(root, key, v, label, item, mode):
    source = (root / "sub_offers" / key / "request.X83").read_bytes()
    request = gaeb.Document(source)
    params = options(root, label)
    if mode == "difference":
        params = {
            "bidder": params["bidder"],
            "prices": {item: params["prices"][item]},
            "reference_name": REFERENCE,
        }
    result = request.prepare_alternative(
        DATE,
        PROGRAM,
        permitted=True,
        statuses={} if mode == "Identical" else {item: "Modified"},
        subitems=answers(item, v != "3.1", "full"),
        **params,
    )
    assert not result.open and request.to_bytes() == source
    reply = result.document
    inspect(source, reply.to_bytes(), item, mode, v == "3.1")
    assert not request.check_alternative(reply)
    if mode == "difference":
        assert not request.check_difference_bid(reply, REFERENCE)
    if mode == "Identical":
        bindings(request, item)
    return reply


def run(root, verdicts):
    out = root / "sub_alternatives"
    out.mkdir(exist_ok=True)
    schemas = {
        x.parent.name: x for x, _, phase, *_ in entries(root / "files") if phase == "85"
    }
    manifest = out / "probe.tsv"
    with manifest.open("w", encoding="utf-8") as file:
        for key, v, label, _, item in rows(root / "sub_offers/cases.tsv"):
            modes = ("Identical", "Modified")
            if v in ("3.1", "3.2"):
                modes += ("difference",)
            for mode in modes:
                path = out / f"{key}-{mode}.X85"
                path.write_bytes(prepare(root, key, v, label, item, mode).to_bytes())
                print(
                    schemas[key],
                    path,
                    v,
                    "85",
                    "Award",
                    "alternative",
                    sep="\t",
                    file=file,
                )
    for row, status in zip(rows(manifest), verdicts(root, manifest), strict=True):
        assert status == "valid", (row, status)


def check(root):
    cases = {
        k: (v, label, item)
        for k, v, label, _, item in rows(root / "sub_offers/cases.tsv")
    }
    schemas = {}
    for xsd, path, *_ in rows(root / "sub_alternatives/probe.tsv"):
        key, mode = Path(path).stem.split("-")
        if key not in schemas:
            schemas[key] = gaeb.Schema(Path(xsd))
        doc = prepare(root, key, *cases[key], mode)
        assert not schemas[key].validate(doc)
        assert doc.to_bytes() == Path(path).read_bytes()
