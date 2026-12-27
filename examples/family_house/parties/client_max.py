"""Max, the client: asks for bids, decides, signs the contracts and orders the service."""

from typing import NamedTuple

import bimrails_gaeb as gaeb
from shared.bills import change, enter_quantities, only_titles
from shared.contacts import (
    BRISE,
    CONSORTIUM,
    HOLZER,
    KESSLER,
    KLAR,
    LINDEN,
    MAX,
    PUTZ,
    SPAN,
    Party,
)
from shared.costs import EURO
from shared.folders import Folder, copy_new_files
from shared.texts import text

HOUSE = Folder(MAX, "house")
ROOF = Folder(MAX, "roof")
SERVICE = Folder(MAX, "service")


def give_copies() -> None:
    """Linden gets a copy of each new file."""
    copy_new_files(MAX, LINDEN)


def ask_for_bids() -> None:
    """Max sends each trade its part of the priced bill. The library leaves out the prices, which
    the bidders must not see.
    """
    estimate = HOUSE.last("cost estimate")
    for name, trade in TRADES.items():
        part = only_titles(estimate, trade.titles)
        draft, _ = HOUSE.package().create_tender(part)
        tender = change(draft, gaeb.BillOfQuantities, name=name, title=f"House: {name}")
        tender = tender.__replace__(
            client=MAX.as_partner(name), award=TENDER_TERMS, sites=SITES
        )
        for bidder in trade.bidders:
            Folder(MAX, name).send(tender, bidder, "2027-05-20", f"Tender {name}")


def give_orders() -> None:
    """Max accepts the lowest bids, also the alternative one of Putz. He chooses the gutters of
    copper, so the roof costs more than in the bid.
    """
    for name, trade in TRADES.items():
        folder = Folder(MAX, name)
        draft, _ = folder.package().create_order(_bid_of(trade.winner, folder))
        order = change(
            gaeb.edit(draft, gaeb.Alternative, _choose_copper),
            gaeb.AwardInfo,
            contract_number=f"M-{name}",
            contract_date="2027-07-01",
            construction_start=trade.start,
            construction_end=trade.end,
            warranty_duration="5",
            warranty_unit="Years",
        )
        order = order.__replace__(client=MAX.as_partner(name))
        folder.send(order, trade.winner, "2027-07-01", f"Order {name}")


def ask_for_change() -> None:
    """Max wants the rafters repaired and asks Holzer for a price (§ 650b BGB)."""
    specification = ROOF.last("specification")
    order = ROOF.last("order")
    draft, _ = ROOF.package().create_tender(specification)
    tender = draft.__replace__(
        client=order.client,
        award=gaeb.AwardInfo(currency=EURO, change_orders=(REPAIR,)),
    )
    ROOF.send(tender, HOLZER, "2027-08-16", "Tender change")


def order_change() -> None:
    """Max accepts the price. The cash discount of the main order also applies to the change."""
    order = ROOF.last("order")
    offer = ROOF.last("bid")
    draft, _ = ROOF.package().create_order(offer)
    mark = gaeb.ChangeOrderMark(number=REPAIR.number, status="Approved")
    approved = REPAIR.__replace__(
        phase="SupplAgree", status="Approved", date="2027-08-18"
    )
    change_order = change(draft, gaeb.Item, change_order=mark).__replace__(
        client=order.client,
        award=order.award.__replace__(change_orders=(approved,)),
    )
    ROOF.send(change_order, HOLZER, "2027-08-18", "Order change")


def return_checked_invoice() -> None:
    """Max agrees with Linden and sends the checked invoice to Holzer."""
    checked = ROOF.last("invoice")
    ROOF.send(checked, HOLZER, "2027-11-12", "Checked invoice roof 2")


def ask_for_service() -> None:
    """Max agrees with the draft of Linden and sends it to Brise, the only bidder."""
    tender = SERVICE.last("time contract tender")
    SERVICE.send(tender, BRISE, "2028-01-14", "Tender service")


def agree_on_service() -> None:
    """Max accepts. The prices are fixed for four years, but nothing is ordered yet."""
    offer = SERVICE.last("time contract bid")
    draft, _ = SERVICE.package().create_order(offer)
    contract = change(draft, gaeb.MasterAgreement, date="2028-02-14")
    SERVICE.send(contract, BRISE, "2028-02-14", "Time contract")


def call_service() -> None:
    """Max orders the first service. A call order only says what is needed and how much of it,
    because the time contract contains the prices.
    """
    contract = enter_quantities(SERVICE.last("time contract"), FIRST_SERVICE)
    draft, _ = SERVICE.package().create_call_order(contract)
    call = change(draft, gaeb.BillOfQuantities, date="2028-10-02")
    call = change(
        call,
        gaeb.AwardInfo,
        contract_number="M-service/1",
        contract_date="2028-10-02",
    )
    call = call.__replace__(sites=SITES, call_order=gaeb.CallOrder())
    SERVICE.send(call, BRISE, "2028-10-02", "Call order service")


def _bid_of(bidder: Party, folder: Folder) -> gaeb.Document:
    """The bid of one company, which can be an alternative bid."""
    bids = [*folder.documents("bid"), *folder.documents("alternative bid")]
    return next(it for it in bids if it.contractor.address.name == bidder.address.name)


def _choose_copper(alternative: gaeb.Alternative) -> gaeb.Alternative:
    """The basic item (0) is zinc, and its alternative is copper."""
    awarded = "BasReject" if alternative.number == "0" else "AltAccept"
    return alternative.__replace__(awarded=awarded)


class Trade(NamedTuple):
    """The titles for one contract, who is asked, who gets the order, and when to build."""

    titles: list[str]
    bidders: list[Party]
    winner: Party
    start: str
    end: str


TRADES = {
    # The last months are for the scaffold, which all trades use.
    "roof": Trade(
        ["01", "02", "03", "04", "05", "09"],
        [HOLZER, KESSLER],
        HOLZER,
        "2027-08-02",
        "2027-10-29",
    ),
    "windows": Trade(["06"], [KLAR, SPAN], KLAR, "2027-09-06", "2027-09-10"),
    "ventilation": Trade(["08"], [BRISE], CONSORTIUM, "2027-09-13", "2027-09-24"),
    "facade": Trade(["07"], [PUTZ], PUTZ, "2027-09-20", "2027-10-15"),
}
TENDER_TERMS = gaeb.AwardInfo(
    procedure="NegCont",
    currency=EURO,
    opening_date="2027-06-15",
    opening_time="10:00:00",
    award_period_end="2027-07-15",
    submission_place="Musterweg 5, Musterstadt",
)
SITES = (gaeb.Site(construction=gaeb.NamedAddress(address=MAX.address)),)
REPAIR = gaeb.ChangeOrder(
    number="1",
    phase="CallChangOrder",
    status="Filed",
    initiator="Owner",
    reasons=text("Rotten rafter ends, found after the tiles were removed"),
)
# 8 filters, 6 units, and up to 2 hours for repairs.
FIRST_SERVICE = {"08.0060": "8", "08.0070": "6", "09.0010": "2"}
