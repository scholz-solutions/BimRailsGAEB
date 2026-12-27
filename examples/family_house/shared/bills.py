"""What every party does with a bill of quantities, such as entering its prices."""

from collections.abc import Collection, Mapping
from typing import Any

import bimrails_gaeb as gaeb
from shared.contacts import Party
from shared.costs import VAT
from shared.texts import text


def change(document: gaeb.Document, part: type, **values: Any) -> gaeb.Document:
    """Gives the same values to every part of one class, e.g. to every `gaeb.Item`."""
    return gaeb.edit(document, part, lambda it: it.__replace__(**values))


def find_item(document: gaeb.Document, number: str) -> gaeb.Item:
    """The item with this number."""
    return next(
        it for it in gaeb.find_all(document, gaeb.Item) if it.full_number == number
    )


def only_items(document: gaeb.Document, numbers: Collection[str]) -> gaeb.Document:
    """Removes all other items."""
    for item in gaeb.find_all(document, gaeb.Item):
        if item.full_number not in numbers:
            document = document.remove_entry(item.id)
    return document


def only_titles(document: gaeb.Document, numbers: Collection[str]) -> gaeb.Document:
    """Removes all other titles. A title is a `gaeb.Category`, such as 06 for the windows."""
    for title in gaeb.find_all(document, gaeb.Category):
        if title.number not in numbers:
            document = document.remove_entry(title.id)
    return document


def new_title(number: str, name: str, *entries: gaeb.Entry) -> gaeb.Entry:
    """A title with its items."""
    content = gaeb.Content.Items(entries)
    return gaeb.Entry.Category(
        gaeb.Category(number=number, title=text(name), content=content)
    )


def enter_quantities(
    document: gaeb.Document, quantities: Mapping[str, str]
) -> gaeb.Document:
    """Enters the quantity of every item."""
    return gaeb.edit(
        document,
        gaeb.Item,
        lambda it: it.__replace__(quantity=quantities[it.full_number]),
    )


def complete_bid(
    draft: gaeb.Document,
    bidder: Party,
    prices: Mapping[str, str],
    *,
    product: str = "",
    discount: str | None = None,
) -> gaeb.Document:
    """Enters what the draft of a bid leaves open: prices, product, VAT and bidder."""

    bid = gaeb.edit(
        draft,
        gaeb.Item,
        lambda it: it.__replace__(price=gaeb.Price(unit=prices[it.full_number])),
    )
    bid = change(bid, gaeb.TextComplement, body=text(product), empty=None)
    bill = bid.bill_of_quantities
    totals = bill.totals.__replace__(vat_percent=VAT, discount_percent=discount)
    return bid.__replace__(
        contractor=bidder.as_partner(),
        bill_of_quantities=bill.__replace__(totals=totals),
    )
