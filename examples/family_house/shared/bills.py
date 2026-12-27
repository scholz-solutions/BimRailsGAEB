"""What everybody does with a bill of quantities: choose, count, enter prices, sign."""

from collections.abc import Collection, Mapping

import bimrails_gaeb as gaeb
from shared.contacts import Party
from shared.costs import VAT
from shared.texts import text


def category(number: str, title: str, *entries: gaeb.Entry) -> gaeb.Entry:
    """A title of a bill with its items."""
    content = gaeb.Content.Items(entries)
    return gaeb.Entry.Category(
        gaeb.Category(number=number, title=text(title), content=content)
    )


def only_titles(document: gaeb.Document, numbers: Collection[str]) -> gaeb.Document:
    """The document with these titles only."""
    for title in gaeb.find_all(document, gaeb.Category):
        if title.number not in numbers:
            document = document.remove_entry(title.id)
    return document


def select(
    document: gaeb.Document, name: str, title: str, numbers: Collection[str]
) -> gaeb.Document:
    """A new bill with some items of the library."""
    for item in gaeb.find_all(document, gaeb.Item):
        if item.full_number not in numbers:
            document = document.remove_entry(item.id)
    document = only_titles(document, {number[:2] for number in numbers})
    bill = document.bill_of_quantities.__replace__(id=name, name=name, title=title)
    return document.__replace__(bill_of_quantities=bill)


def with_quantities(
    document: gaeb.Document, quantities: Mapping[str, str]
) -> gaeb.Document:
    """The bill with a quantity for every item."""
    return gaeb.edit(
        document,
        gaeb.Item,
        lambda it: it.__replace__(quantity=quantities[it.full_number]),
    )


def enter_usual_price(item: gaeb.Item) -> gaeb.Item:
    """The item with the average price of the library."""
    price = gaeb.Price(unit=item.price_range.average)
    return item.__replace__(price=price, price_range=None)


def find_item(document: gaeb.Document, number: str) -> gaeb.Item:
    """The item with this number."""
    return next(
        it for it in gaeb.find_all(document, gaeb.Item) if it.full_number == number
    )


def fill_in(document: gaeb.Document, answers: Mapping[str, str]) -> gaeb.Document:
    """The bidder enters the unit prices."""

    def price(item: gaeb.Item) -> gaeb.Item:
        answer = answers.get(item.full_number)
        return item.__replace__(price=gaeb.Price(unit=answer)) if answer else item

    return gaeb.edit(document, gaeb.Item, price)


def sign(
    bid: gaeb.Document, bidder: Party, product: str = "", discount: str | None = None
) -> gaeb.Document:
    """The bidder names the product and itself, and adds the VAT and a discount."""

    def name(gap: gaeb.TextComplement) -> gaeb.TextComplement:
        return gap.__replace__(body=text(product), empty=None)

    bid = gaeb.edit(bid, gaeb.TextComplement, name)
    bill = bid.bill_of_quantities
    totals = bill.totals.__replace__(vat_percent=VAT, discount_percent=discount)
    return bid.__replace__(
        contractor=bidder.as_partner(),
        bill_of_quantities=bill.__replace__(totals=totals),
    )
