"""Max, the client: asks for bids, decides, signs the contracts and calls the service."""

from typing import NamedTuple

import bimrails_gaeb as gaeb
from shared import bills
from shared.contacts import (
    ARCHITECT,
    BRISE,
    CONSORTIUM,
    HOLZER,
    KESSLER,
    KLAR,
    MAX,
    PUTZ,
    SPAN,
    Party,
)
from shared.costs import EURO
from shared.office import Office
from shared.texts import text

OFFICE = Office(MAX)


class Trade(NamedTuple):
    """The titles for one contract, who is asked for a bid, who gets the order, and when."""

    titles: tuple[str, ...]
    bidders: tuple[Party, ...]
    winner: Party
    start: str
    end: str


# The scaffold of the roof stays until all is ready.
TRADES = {
    "roof": Trade(
        ("01", "02", "03", "04", "05", "09"),
        (HOLZER, KESSLER),
        HOLZER,
        "2027-08-02",
        "2027-10-29",
    ),
    "windows": Trade(("06",), (KLAR, SPAN), KLAR, "2027-09-06", "2027-09-10"),
    "ventilation": Trade(("08",), (BRISE,), CONSORTIUM, "2027-09-13", "2027-09-24"),
    "facade": Trade(("07",), (PUTZ,), PUTZ, "2027-09-20", "2027-10-15"),
}
REPAIR = gaeb.ChangeOrder(
    number="1",
    phase="CallChangOrder",
    status="Filed",
    initiator="Owner",
    reasons=text("Rotten rafter ends, found after the tiles were removed"),
)

# How much of the service Max wants: 8 filters, 6 units, and up to 2 hours for repairs.
SERVICE = {"08.0060": "8", "08.0070": "6", "09.0010": "2"}


def give_copies() -> None:
    """Max gives the architect a copy of everything that is new."""
    OFFICE.copy_to(ARCHITECT)


def ask_for_bids() -> None:
    """Max is the client, so he sends the tenders and gets the bids. Each trade gets its part
    of the priced bill, but without the prices, because the bidders must not see them.
    """
    estimate = OFFICE.last("house", "cost estimate")
    for name, trade in TRADES.items():
        part = bills.only_titles(estimate, trade.titles)
        tender, _ = OFFICE.package("house").create_tender(part)
        bill = tender.bill_of_quantities.__replace__(name=name, title=f"House: {name}")
        tender = tender.__replace__(
            client=MAX.as_partner(name),
            bill_of_quantities=bill,
            award=gaeb.AwardInfo(
                procedure="NegCont",
                currency=EURO,
                opening_date="2027-06-15",
                opening_time="10:00:00",
                award_period_end="2027-07-15",
                submission_place="Max Mustermann",
            ),
            sites=(gaeb.Site(construction=gaeb.NamedAddress(address=MAX.address)),),
        )
        for bidder in trade.bidders:
            OFFICE.send(tender, bidder, name, "2027-05-20", f"Tender {name}")


def _bid_of(bidder: Party, trade: str) -> gaeb.Document:
    """The bid that a company has sent, which can be an alternative one."""
    bids = (
        *OFFICE.documents(trade, "bid"),
        *OFFICE.documents(trade, "alternative bid"),
    )
    return next(it for it in bids if it.contractor.address.name == bidder.address.name)


def give_orders() -> None:
    """Max decides. Holzer and Klar are cheaper than the others. For the facade, he accepts the
    idea of Putz, because the U-value stays the same. The gutters shall be of copper, which
    he likes better.
    """

    def decide(item: gaeb.Item) -> gaeb.Item:
        if item.alternative is None:
            return item
        awarded = "BasReject" if item.alternative.number == "0" else "AltAccept"
        alternative = item.alternative.__replace__(awarded=awarded)
        return item.__replace__(alternative=alternative)

    for name, trade in TRADES.items():
        bid = _bid_of(trade.winner, name)
        order, _ = OFFICE.package(name).create_order(bid)
        order = gaeb.edit(order, gaeb.Item, decide)
        order = order.__replace__(
            client=MAX.as_partner(name),
            award=(order.award or gaeb.AwardInfo()).__replace__(
                contract_number=f"M-{name}",
                contract_date="2027-07-01",
                construction_start=trade.start,
                construction_end=trade.end,
                warranty_duration="5",
                warranty_unit="Years",
            ),
        )
        OFFICE.send(order, trade.winner, name, "2027-07-01", f"Order {name}")


def _mark(document: gaeb.Document, status: str) -> gaeb.Document:
    """The document with items that belong to the change order."""
    mark = gaeb.ChangeOrderMark(number=REPAIR.number, status=status)
    return gaeb.edit(document, gaeb.Item, lambda it: it.__replace__(change_order=mark))


def ask_for_change() -> None:
    """Max wants the rafters repaired and asks Holzer for a price (change order, Nachtrag,
    § 650b BGB).
    """
    specification = OFFICE.last("roof", "specification")
    order = OFFICE.last("roof", "order")
    tender, _ = OFFICE.package("roof").create_tender(specification)
    tender = _mark(tender, "Filed").__replace__(
        client=order.client,
        award=gaeb.AwardInfo(currency=EURO, change_orders=(REPAIR,)),
    )
    OFFICE.send(tender, HOLZER, "roof", "2027-08-16", "Tender change")


def order_change() -> None:
    """Max agrees with the price. The change is now a part of the contract, so the cash discount
    of the first order also applies to it and is not repeated.
    """
    order = OFFICE.last("roof", "order")
    change, _ = OFFICE.package("roof").create_order(OFFICE.last("roof", "bid"))
    repair = REPAIR.__replace__(
        phase="SupplAgree", status="Approved", date="2027-08-18"
    )
    change = _mark(change, "Approved").__replace__(
        client=order.client,
        award=order.award.__replace__(change_orders=(repair,), cash_discounts=()),
    )
    OFFICE.send(change, HOLZER, "roof", "2027-08-18", "Order change")


def return_checked_invoice() -> None:
    """Max agrees with the architect, and Holzer gets the checked invoice back."""
    checked = OFFICE.last("roof", "invoice")
    OFFICE.send(checked, HOLZER, "roof", "2027-11-12", "Checked invoice roof 2")


def ask_for_service() -> None:
    """Max sends the tender that the architect has prepared."""
    tender = OFFICE.last("service", "time contract tender")
    OFFICE.send(tender, BRISE, "service", "2028-01-14", "Tender service")


def agree_on_service() -> None:
    """Max accepts. The prices are fixed for four years, but nothing is ordered yet."""
    bid = OFFICE.last("service", "time contract bid")
    contract, _ = OFFICE.package("service").create_order(bid)
    agreement = contract.award.master_agreement.__replace__(date="2028-02-14")
    award = contract.award.__replace__(master_agreement=agreement)
    contract = contract.__replace__(award=award)
    OFFICE.send(contract, BRISE, "service", "2028-02-14", "Time contract")


def call_service() -> None:
    """In October, before the windows stay closed, Max wants the first service. A call order is
    enough, because the prices are clear.
    """
    contract = OFFICE.last("service", "time contract")
    call, _ = OFFICE.package("service").create_call_order(
        bills.with_quantities(contract, SERVICE)
    )
    call = call.__replace__(
        bill_of_quantities=call.bill_of_quantities.__replace__(date="2028-10-02"),
        sites=(gaeb.Site(construction=gaeb.NamedAddress(address=MAX.address)),),
        award=call.award.__replace__(
            contract_number="M-service/1", contract_date="2028-10-02"
        ),
        call_order=gaeb.CallOrder(),
    )
    OFFICE.send(call, BRISE, "service", "2028-10-02", "Call order service")
