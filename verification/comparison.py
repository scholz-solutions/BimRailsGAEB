"""Expected price tables for several bids on one published request.

Each bid is the publisher's offer or a copy of it with redrawn unit prices.
Expectations come from the publisher's item totals and bill totals, from the
pricing rule of the Fachdokumentation for redrawn items, and from Python's
decimal arithmetic for the statistics; never from the library.
"""

from collections.abc import Iterator
from copy import deepcopy
from decimal import ROUND_HALF_UP, Decimal, localcontext
from typing import NamedTuple

import prices
from generate import Draw
from hypothesis import strategies as st
from lxml import etree as ET

CENT = Decimal("0.01")
TAGS = ("{*}Item", "{*}MarkupItem")


class Bid(NamedTuple):
    """A bid and what each row and its bill must show for it."""

    tree: ET._ElementTree
    contributions: list[Decimal | None]
    total: Decimal | None


def amount(quantity: Decimal, unit_price: Decimal) -> Decimal:
    # GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 points 1, 2: IT = Qty x UP, rounded
    # commercially to cents.
    return (quantity * unit_price).quantize(CENT, rounding=ROUND_HALF_UP)


def published_total(answer: ET._ElementTree) -> Decimal | None:
    totals = answer.find("{*}Award/{*}BoQ/{*}BoQInfo/{*}Totals")
    if totals is None or totals.find("{*}TotalLSUM") is not None:
        return None
    text = totals.findtext("{*}TotAfterDisc") or totals.findtext("{*}Total")
    return None if text is None else Decimal(text)


def additive(item: ET._Element) -> bool:
    """Whether an item total enters the bill total unchanged: no discount or
    lump sum on any enclosing level (GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17
    points 3 to 7)."""
    levels = [*item.iterancestors("{*}BoQCtgy"), *item.iterancestors("{*}BoQ")]
    return not any(
        level.find(f"{prefix}{{*}}{name}") is not None
        for level in levels
        for prefix in ("{*}Totals/", "{*}BoQInfo/{*}Totals/")
        for name in ("DiscountPcnt", "DiscountAmt", "TotalLSUM")
    )


def rows(
    source: ET._ElementTree, answer: ET._ElementTree
) -> Iterator[tuple[ET._Element, ET._Element]]:
    yield from zip(source.iter(*TAGS), answer.iter(*TAGS), strict=True)


def quantity(item: ET._Element, quoted: ET._Element) -> Decimal | None:
    # GAEB 3.2 to 3.4 §4.5.5: the bidder's quantity replaces a free quantity.
    text = quoted.findtext("{*}Qty") or item.findtext("{*}Qty")
    return None if text is None else Decimal(text)


def markup_bases(source: ET._ElementTree) -> set[ET._Element]:
    """Items a markup item may take as its base (GAEB 3.2 to 3.4 §4.5.4,
    tgMarkupItem/MarkupType): marked items, every item of the markup's
    category, or the items its list refers to."""
    items = list(source.iter("{*}Item"))
    found = {i for i in items if i.findtext("{*}MarkupIt") == "Yes"}
    for markup in source.iter("{*}MarkupItem"):
        kind = markup.findtext("{*}MarkupType")
        if kind == "AllInCat":
            scope = next(markup.iterancestors("{*}BoQCtgy", "{*}BoQ"))
            found.update(scope.iter("{*}Item"))
        elif kind != "IdentAsMark":
            text = ET.tostring(markup)
            found.update(i for i in items if str(i.get("ID")).encode() in text)
    return found


def repriceable(
    item: ET._Element, quoted: ET._Element, bases: set[ET._Element]
) -> bool:
    """A plain active item outside any markup base whose published total
    follows Qty x UP."""
    if ET.QName(item).localname != "Item" or not prices.active(item) or item in bases:
        return False
    if (
        quoted.find("{*}DiscountPcnt") is not None
        or quoted.find("{*}UPComp") is not None
    ):
        return False
    count, price, total = (
        quantity(item, quoted),
        quoted.findtext("{*}UP"),
        quoted.findtext("{*}IT"),
    )
    if count is None or price is None or total is None:
        return False
    return amount(count, Decimal(price)) == Decimal(total)


def published(source: ET._ElementTree, answer: ET._ElementTree) -> Bid:
    contributions: list[Decimal | None] = []
    for item, quoted in rows(source, answer):
        total = quoted.findtext("{*}IT")
        if total is None:
            contributions.append(None)
        else:
            # Excluded items contribute nothing (GAEB 3.2 to 3.4 §§4.5.2 to 4.5.3).
            contributions.append(Decimal(total) if prices.active(item) else Decimal(0))
    return Bid(answer, contributions, published_total(answer))


def repriced(source: ET._ElementTree, base: Bid, draw: Draw) -> Bid:
    """A copy of the publisher's offer with some unit prices redrawn."""
    tree = deepcopy(base.tree)
    contributions = list(base.contributions)
    total = base.total
    unit = st.decimals(
        min_value=Decimal("0.001"), max_value=Decimal("99999.999"), places=3
    )
    bases = markup_bases(source)
    for index, (item, quoted) in enumerate(rows(source, tree)):
        if not repriceable(item, quoted, bases) or not draw(st.booleans()):
            continue
        count = quantity(item, quoted)
        price = quoted.find("{*}UP")
        old = contributions[index]
        assert count is not None
        assert price is not None
        assert old is not None
        new = draw(unit)
        price.text = f"{new:.3f}"
        contributions[index] = amount(count, new)
        change = contributions[index] - old  # type: ignore[operator]
        total = total + change if total is not None and additive(quoted) else None
    return Bid(tree, contributions, total)


def statistics(
    values: list[Decimal | None],
) -> tuple[int, Decimal, Decimal, Decimal] | None:
    """Count, minimum, maximum and mean rounded half away from zero to cents."""
    known = [v for v in values if v is not None]
    if not known:
        return None
    with localcontext() as context:
        context.prec = 100
        mean = (sum(known, Decimal(0)) / len(known)).quantize(
            CENT, rounding=ROUND_HALF_UP
        )
    return len(known), min(known), max(known), mean
