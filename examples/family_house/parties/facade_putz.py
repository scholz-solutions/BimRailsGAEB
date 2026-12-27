"""Putz, the plasterer: insulates the facade, with an idea of its own."""

import bimrails_gaeb as gaeb
from shared.bills import fill_in, sign
from shared.contacts import MAX, PUTZ
from shared.measuring import calculation, measure, remark, with_details, with_shares
from shared.office import Office
from shared.texts import describe

OFFICE = Office(PUTZ)


def bid() -> None:
    """Putz has another idea: boards of EPS insulate as well with 160 mm as mineral wool with
    180 mm, and they are cheaper. This is an alternative bid (Nebenangebot).
    """
    tender = OFFICE.last("facade", "tender")
    offer, _ = OFFICE.package("facade").create_alternative_bid(tender)

    def change(item: gaeb.Item) -> gaeb.Item:
        if item.full_number != "07.0030":
            return item.__replace__(alternative_bid_status="Identical")
        boards = describe(
            "Insulation of EPS, 160 mm",
            "Boards of EPS, 0.032 W/(mK), glued and dowelled, so that the U-value of the "
            "wall is at most 0.20 W/(m2K).",
        )
        return item.__replace__(alternative_bid_status="Modified", description=boards)

    offer = gaeb.edit(fill_in(offer, PRICES), gaeb.Item, change)
    OFFICE.send(
        sign(offer, PUTZ), MAX, "facade", "2027-06-14", "Alternative bid facade"
    )


def measure_work() -> None:
    """Putz insulates around the windows and the ventilation, on the scaffold of Holzer, and
    measures the walls.
    """
    package = OFFICE.package("facade")
    order = OFFICE.last("facade", "order")
    measured = measure(package, order, DONE, PUTZ)
    OFFICE.send(measured, MAX, "facade", "2027-10-18", "Measurement facade")


def bill_work() -> None:
    """Putz sends one invoice for the measured work."""
    package = OFFICE.package("facade")
    order = OFFICE.last("facade", "order")
    measured = OFFICE.last("facade", "quantity determination")
    invoice, _ = package.create_invoice(order, [measured])
    invoice = with_shares(invoice, "final account")
    invoice = with_details(invoice, PUTZ, [measured], "Putz-2027-1", "2027-10-18")
    OFFICE.send(invoice, MAX, "facade", "2027-10-18", "Invoice facade")


PRICES = {
    "07.0010": "4.90",
    "07.0020": "36.00",
    # For boards of EPS, which are cheaper than the mineral wool of the tender.
    "07.0030": "58.00",
    "07.0040": "22.50",
    "07.0050": "84.00",
    "07.0060": "30.00",
    "07.0070": "28.00",
}
DONE = {
    "07.0010": (
        remark("Walls and gables less windows"),
        calculation("36.2*4.9+8.9*3.6-12*1.3*1.4-2.0*2.15", "0001A0"),
    ),
    "07.0020": (remark("West side"), calculation("8.9*2.0", "0002A0")),
    "07.0030": (calculation("0001A0", "0003A0"),),
    "07.0040": (calculation("12*(2*1.4+1.3)+2*2.15+2.0", "0004A0"),),
    "07.0050": (calculation("36.2*0.5", "0005A0"),),
    "07.0060": (calculation("0001A0", "0006A0"),),
    "07.0070": (calculation("0001A0", "0007A0"),),
}
