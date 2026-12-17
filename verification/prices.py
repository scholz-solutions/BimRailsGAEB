"""Use published AVA results as withheld values, including subtotals and bids."""

from collections import Counter
from collections.abc import Iterator
from copy import deepcopy
from decimal import Decimal
from string import digits

import bimrails_gaeb as gaeb
from generate import Draw
from hypothesis import strategies as st
from lxml import etree as ET
from paths import path

Request = tuple[str | None, str | None]
Requests = dict[Request, tuple[gaeb.Document, ET._ElementTree]]


def identity(tree: ET._ElementTree) -> Request:
    return tree.findtext("{*}GAEBInfo/{*}VersDate"), tree.findtext(
        "{*}Award/{*}BoQ/{*}BoQInfo/{*}Name"
    )


def masked(tree: ET._ElementTree, draw: Draw) -> bytes:
    table = str.maketrans(digits, draw(st.text(digits, min_size=10, max_size=10)))
    rotate = str.maketrans(digits, digits[1:] + digits[:1])
    other = deepcopy(tree)
    for result in other.iter(
        "{*}IT",
        "{*}ITMarkup",
        "{*}Total",
        "{*}TotAfterDisc",
        "{*}TotalGross",
        "{*}VATAmount",
    ):
        if result.text:
            value = result.text.translate(table)
            result.text = value if value != result.text else value.translate(rotate)
    return ET.tostring(other, encoding="utf-8")


def active(node: ET._Element) -> bool:
    # GAEB 3.1 §§2.7.5.2–3, 3.2–3.4 §§4.5.2–3. Nominal prices can be reported even for excluded items.
    for part in (node, *node.iterancestors("{*}BoQCtgy")):
        choice = part.findtext("{*}Accepted")
        serial = part.findtext("{*}ALNBSerNo") or part.findtext("{*}ALNSerNo")
        if (
            choice == "BasReject"
            or part.findtext("{*}NotApplBoQ") == "Yes"
            or (serial and int(serial) and choice != "AltAccept")
        ):
            return False
    return (
        node.findtext("{*}Provis") != "WithoutTotal"
        and node.findtext("{*}NotAppl") != "Yes"
    )


def inconsistent(item: ET._Element, value: str) -> bool:
    # GAEB 3.1 §§2.7.5.2–3, 3.2–3.4 §§4.5.2–3: excluded items may show zero.
    return Decimal(value) != 0 or active(item)


def price_rows(
    request: gaeb.Award,
    bid: gaeb.Document,
    source: ET._ElementTree,
    answer: ET._ElementTree,
) -> int:
    actual = request.compare_bids([bid])
    tags = "{*}Item", "{*}MarkupItem"
    for item, quoted, row in zip(
        source.iter(*tags), answer.iter(*tags), actual, strict=True
    ):
        assert row.item == item.get("RNoPart")
        total = quoted.findtext("{*}IT")
        if total is not None:
            assert row.offers[0].contribution == (Decimal(total) if active(item) else 0)
    return len(actual)


def labels(tree: ET._ElementTree) -> Counter[str | None]:
    return Counter(
        n.get("MarkLbl")
        for n in tree.iter("{*}TextComplement")
        if n.get("Kind") == "Bidder"
    )


def sections(
    source: ET._ElementTree,
    answer: ET._ElementTree,
    actual: dict[str, Decimal | None],
) -> int:
    count = 0
    tags = "{*}BoQ", "{*}BoQCtgy"
    for section, quoted in zip(source.iter(*tags), answer.iter(*tags), strict=True):
        total = quoted.find(
            "{*}BoQInfo/{*}Totals"
            if ET.QName(quoted).localname == "BoQ"
            else "{*}Totals"
        )
        if total is None or total.find("{*}TotalLSUM") is not None:
            continue
        key = str(section.get("ID"))
        amount = total.findtext("{*}TotAfterDisc") or total.findtext("{*}Total")
        if not active(section):
            assert key not in actual
        elif amount is not None:
            assert actual[key] == Decimal(amount), key
            count += 1
    return count


def lines(tree: ET._ElementTree | ET._Element) -> Iterator[tuple[str, ET._Element]]:
    for item in tree.iter("{*}Item"):
        total = item.find("{*}IT")
        if total is not None and item.findtext("{*}Qty") and item.findtext("{*}UP"):
            yield str(item.get("ID")), total


def award(doc: gaeb.Document) -> gaeb.Award:
    model = doc.model()
    assert isinstance(model, gaeb.Award), doc.family
    return model


def number(node: ET._Element, path: str | None = None) -> Decimal:
    text = node.text if path is None else node.findtext(path)
    assert text is not None, (node, path)
    return Decimal(text)


def items(original: gaeb.Document, doc: gaeb.Document, tree: ET._ElementTree) -> int:
    model = doc.model()
    assert isinstance(model, gaeb.Award | gaeb.ElementalCosting), doc.family
    actual = dict(model.item_amounts())
    expected = dict(lines(tree))
    for key, field in expected.items():
        assert isinstance(actual[key], Decimal)
        assert actual[key] == number(field)
        item = field.getparent()
        assert item is not None
        if percent := item.findtext("{*}DiscountPcnt"):
            amounts = gaeb.line_amounts(
                number(item, "{*}Qty"), number(item, "{*}UP"), Decimal(percent)
            )
            # GAEB 3.2 §4.6.16, 3.3–3.4 §4.6.17 (6): subtract the rounded totals.
            assert amounts.after_discount == number(field)
            assert amounts.discount == amounts.before_discount - number(field)
    if doc.phase in ("82", "86"):
        changed = ET.fromstring(doc.to_bytes())
        assert not any(e.code == "item.total" for e in original.check_rules())
        expected_paths = Counter(
            path(n)
            for _, n in lines(changed)
            if (item := n.getparent()) is not None and inconsistent(item, str(n.text))
        )
        found = Counter(e.path for e in doc.check_rules() if e.code == "item.total")
        assert found == expected_paths
    return len(expected)


def verify(
    original: gaeb.Document,
    doc: gaeb.Document,
    tree: ET._ElementTree,
    requests: Requests,
) -> Counter[str]:
    counts = Counter(item=items(original, doc, tree))
    if doc.phase == "86":
        contract = award(doc)
        actual = dict(contract.contract_amounts())
        for bill, line in zip(tree.iter("{*}BoQ"), contract.bill_totals(), strict=True):
            actual[line.id] = line.net
            gross = bill.findtext("{*}BoQInfo/{*}Totals/{*}TotalGross")
            if gross is not None:
                assert line.gross == Decimal(gross)
                counts["gross"] += 1
        counts["contract"] = sections(tree, tree, actual)
    if doc.phase == "84" and identity(tree) in requests:
        reference, source = requests[identity(tree)]
        request = award(reference)
        wanted, received = labels(source), labels(tree)
        errors = Counter(e.code for e in request.check_bid(original))
        assert errors == Counter(
            {
                "bid.complement-missing": (wanted - received).total(),
                "bid.complement": (received - wanted).total(),
            }
        )
        altered = Counter(e.code for e in request.check_bid(doc))
        tags = "{*}Item", "{*}MarkupItem"
        changed = ET.fromstring(doc.to_bytes())
        assert altered["bid.amount"] == sum(
            inconsistent(item, value)
            for item, quoted in zip(
                source.iter(*tags), changed.iter(*tags), strict=True
            )
            if (value := quoted.findtext("{*}IT")) is not None
        )
        if wanted == received:
            counts["quote"] = price_rows(request, doc, source, tree)
            counts["bid"] = sections(source, tree, dict(request.bid_totals(doc)))
    return counts
