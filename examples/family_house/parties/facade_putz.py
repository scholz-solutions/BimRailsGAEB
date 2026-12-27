"""Putz, a plasterer: insulates the facade, with an idea of its own."""

import bimrails_gaeb as gaeb
from shared.bills import complete_bid
from shared.contacts import MAX, PUTZ
from shared.folders import Folder
from shared.invoicing import complete_invoice
from shared.measuring import enter_measurements, row
from shared.texts import describe

FACADE = Folder(PUTZ, "facade")


def bid() -> None:
    """Putz offers other boards, which also reach the required U-value and cost less.
    Usually such an alternative bid (Nebenangebot) comes in addition to a normal one.
    """
    tender = FACADE.last("tender")
    draft, _ = FACADE.package().create_alternative_bid(tender)
    offer = gaeb.edit(complete_bid(draft, PUTZ, PRICES), gaeb.Item, _offer_other_boards)
    FACADE.send(offer, MAX, "2027-06-14", "Alternative bid facade")


def measure_work() -> None:
    """Putz insulates around the windows and the ventilation, and measures its work."""
    order = FACADE.last("order")
    draft, _ = FACADE.package().create_quantity_determination(order)
    measured = enter_measurements(draft, DONE, PUTZ, ("2027-09-20", "2027-10-15"))
    FACADE.send(measured, MAX, "2027-10-18", "Measurement facade")


def send_invoice() -> None:
    """Putz sends one invoice for all its work."""
    order = FACADE.last("order")
    measured = FACADE.last("quantity determination")
    draft, _ = FACADE.package().create_invoice(order, [measured])
    invoice = complete_invoice(draft, PUTZ, [measured], "Putz-2027-1", "2027-10-18")
    FACADE.send(invoice, MAX, "2027-10-18", "Invoice facade")


def _offer_other_boards(item: gaeb.Item) -> gaeb.Item:
    """Says for each item whether it is the same as in the tender."""
    if item.full_number != INSULATION:
        return item.__replace__(alternative_bid_status="Identical")
    boards = describe(
        "Insulation of EPS, 160 mm",
        "Boards of EPS, 0.032 W/(mK), glued and dowelled, so that the U-value of the "
        "wall is at most 0.20 W/(m2K).",
    )
    return item.__replace__(alternative_bid_status="Modified", description=boards)


INSULATION = "07.0030"
PRICES = {
    "07.0010": "4.90",
    "07.0020": "36.00",
    "07.0030": "58.00",
    "07.0040": "22.50",
    "07.0050": "84.00",
    "07.0060": "30.00",
    "07.0070": "28.00",
}
WALLS = "36.2*4.9+8.9*3.6-12*1.3*1.4-2.0*2.15"
DONE = {
    "07.0010": row(1, WALLS, "Walls and gables less windows"),
    "07.0020": row(2, "8.9*2.0", "West side"),
    "07.0030": row(3, "0001A0"),
    "07.0040": row(4, "12*(2*1.4+1.3)+2*2.15+2.0"),
    "07.0050": row(5, "36.2*0.5"),
    "07.0060": row(6, "0001A0"),
    "07.0070": row(7, "0001A0"),
}
