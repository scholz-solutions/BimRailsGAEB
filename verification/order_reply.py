"""GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo, tgRefItems and tgOrderItem."""

from decimal import Decimal
from pathlib import Path

import bimrails_gaeb as gaeb
from orders import PAIRS
from tender import DATE, PROGRAM, name, xml

NUMBER = {"94": "OfferNo", "97": "OrderConfNo"}
PRICES = ("NetPrice", "PriceBasis", "OfferPrice")
SKIP = {*PRICES, *NUMBER.values(), "DP", "DeliveryChara"}


def fields(tree):
    for child in tree:
        if name(child) == "GAEBInfo":
            continue
        for e in child.iter():
            if name(e) not in SKIP:
                yield (
                    name(e),
                    dict(e.attrib),
                    (e.text or "").strip(),
                    (e.tail or "").strip(),
                )


def values(doc):
    return {
        item.attrib["ID"]: tuple(item.findtext("{*}" + key) for key in PRICES)
        for item in doc.findall(".//{*}OrderItem")
    }


def examples(root):
    prices = values(xml((root / "files/sortsys/sortsys.x94").read_bytes()))
    assert len(prices) == 11
    first, second, third, fourth, *rest = prices
    mixed = prices.copy()
    del mixed[first]
    mixed[second] = (None, None, "0.00")
    mixed[third] = (*prices[third][:2], prices[third][0])
    mixed[fourth] = (prices[fourth][0], None, None)
    revise = {
        first: (prices[second][0], None, None),
        second: (None, prices[second][1], None),
        third: (None, None, None),
        fourth: (None, None, prices[fourth][0]),
    }
    return {
        "revise": (revise, []),
        "quote": (prices, []),
        "mixed": (mixed, [first]),
        "partial": ({k: prices[k] for k in rest}, []),
    }


def revised(prices):
    first, second, _, fourth, *_ = prices
    result = prices.copy()
    result[first] = (prices[second][0], *prices[first][1:])
    result[fourth] = (*prices[fourth][:2], prices[fourth][0])
    return result


def price(values):
    net, basis, offer = (Decimal(s) if s else None for s in values)
    return gaeb.OrderPrice(net_price=net, price_basis=basis, offer_price=offer)


def apply(doc, phase, kind, number, data):
    if kind == "derive":
        return doc.derive(phase, DATE, PROGRAM)
    prices, unavailable = data.get(kind, ({}, []))
    return doc.prepare_order_reply(
        DATE,
        PROGRAM,
        number=number,
        prices={k: price(v) for k, v in prices.items()},
        unavailable=unavailable,
    )


def verify(original, issued, response, phase, number, kind, data):
    src, dst = xml(original), xml(issued)
    assert list(fields(src)) == list(fields(dst))
    assert dst.findtext("{*}Order/{*}DP") == phase
    assert dst.findtext("{*}GAEBInfo/{*}Date") == DATE
    assert dst.findtext("{*}GAEBInfo/{*}ProgSystem") == PROGRAM
    assert dst.findtext("{*}GAEBInfo/{*}VersDate") == src.findtext(
        "{*}GAEBInfo/{*}VersDate"
    )
    assert dst.findtext(".//{*}OrderInfo/{*}" + NUMBER[phase]) == number
    prices, unavailable = data.get(kind, ({}, []))
    expected = values(xml(response.read_bytes()))
    if phase == "94" and kind != "quote":
        expected = {k: prices.get(k, (None, None, None)) for k in expected}
    if kind == "revise":
        expected = revised(expected)
    assert values(dst) == expected
    assert [
        (e.getparent().attrib["ID"], e.text) for e in dst.findall(".//{*}DeliveryChara")
    ] == [(k, "no supply") for k in unavailable]


def invalid(doc, key):
    good = gaeb.OrderPrice(offer_price=Decimal("1.00"))
    bad = gaeb.OrderPrice(offer_price=Decimal("0.001"))
    for prices, missing, code in (
        ({key: bad}, [], "phase.price"),
        ({"unknown": good}, [], "phase.id"),
        ({key: good}, [key], "phase.input"),
    ):
        try:
            doc.prepare_order_reply(DATE, PROGRAM, prices=prices, unavailable=missing)
        except ValueError as exc:
            assert code in str(exc), exc
        else:
            raise AssertionError(code)


def reply(source, response, version, phase, kind, data):
    original = source.read_bytes()
    doc = gaeb.Document(original)
    assert doc.version == version and PAIRS[doc.phase] == phase
    ref = xml(response.read_bytes())
    number = (
        None
        if kind == "derive"
        else ref.findtext(".//{*}OrderInfo/{*}" + NUMBER[phase])
    )
    if kind == "quote":
        invalid(doc, next(iter(values(ref))))
    result = apply(doc, phase, kind, number, data)
    pending = {"derive": 11, "partial": 4}.get(kind, 0) if phase == "94" else 0
    assert [d.code for d in result.open] == ["phase.price"] * pending
    target = result.document
    assert not target.diagnostics and (target.version, target.phase) == (version, phase)
    assert not doc.check_order(target)
    assert (
        target.to_bytes() == apply(doc, phase, kind, number, data).document.to_bytes()
    )
    assert doc.to_bytes() == original
    verify(original, target.to_bytes(), response, phase, number, kind, data)
    return target, number, pending


def write_prices(out, data):
    with (out / "prices.tsv").open("w", encoding="utf-8") as stream:
        for kind, (rates, unavailable) in data.items():
            for k, fields in rates.items():
                print(kind, k, *(s or "" for s in fields), sep="\t", file=stream)
            for k in unavailable:
                print(kind, k, "no supply", sep="\t", file=stream)


def run(root, rows, verdicts):
    out = root / "order-reply"
    out.mkdir(exist_ok=True)
    data = examples(root)
    write_prices(out, {**data, "expected": (revised(data["quote"][0]), [])})
    files = {
        (v, kind, h): (x, p)
        for x, p, v, h, f, kind, good in rows
        if good
        and f == "Order"
        and (kind == "order-keyed" or p.parent.name == "sortsys")
    }
    manifest = out / "probe.tsv"
    with (
        manifest.open("w", encoding="utf-8") as probe,
        (out / "cases.tsv").open("w", encoding="utf-8") as cases,
    ):
        count = 0
        for (v, group, h), (_, source) in files.items():
            if h not in PAIRS:
                continue
            phase = PAIRS[h]
            xsd, response = files[v, group, phase]
            kinds = (
                ("quote", "mixed", "partial")
                if phase == "94"
                else ("confirm", "revise")
            )
            for kind in ("derive", *kinds):
                doc, number, missing = reply(source, response, v, phase, kind, data)
                path = out / f"{count}.X{phase}"
                path.write_bytes(doc.to_bytes())
                print(xsd, path, v, phase, "Order", kind, sep="\t", file=probe)
                record = (
                    xsd,
                    source,
                    response,
                    path,
                    v,
                    phase,
                    kind,
                    number or "-",
                    missing,
                )
                print(*record, sep="\t", file=cases)
                count += 1
    answers = verdicts(root, manifest)
    assert answers == ["valid"] * 35, answers


def check(root):
    data = examples(root)
    cases = (root / "order-reply/cases.tsv").read_text(encoding="utf-8").splitlines()
    assert len(cases) == 35
    for row in cases:
        xsd, source, response, path, v, phase, kind, key, missing = row.split("\t")
        doc, number, count = reply(Path(source), Path(response), v, phase, kind, data)
        assert (number or "-", count) == (key, int(missing))
        assert doc.to_bytes() == Path(path).read_bytes()
        assert not gaeb.Schema(Path(xsd)).validate(doc)
    print(len(cases), "X94 and X97 replies checked against Sortsys and System.Xml")
