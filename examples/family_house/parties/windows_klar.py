"""Klar, a window maker: bids for the windows and gets the order."""

from shared import display
from shared.bills import complete_bid
from shared.contacts import KLAR, MAX
from shared.folders import Folder
from shared.invoicing import complete_invoice
from shared.measuring import enter_measurements, row

WINDOWS = Folder(KLAR, "windows")


def bid() -> None:
    """Klar enters its prices and names the window that it offers."""
    tender = WINDOWS.last("tender")
    draft, _ = WINDOWS.package().create_bid(tender)
    display.missing(draft)
    offer = complete_bid(draft, KLAR, PRICES, product="Klar Therm 3, Uw 0.85")
    WINDOWS.send(offer, MAX, "2027-06-14", "Bid windows Klar")


def measure_work() -> None:
    """Klar installs the windows first, because the insulation has to join them. Then it
    measures its work (Aufmaß).
    """
    order = WINDOWS.last("order")
    draft, _ = WINDOWS.package().create_quantity_determination(order)
    measured = enter_measurements(draft, DONE, KLAR, ("2027-09-06", "2027-09-10"))
    WINDOWS.send(measured, MAX, "2027-09-13", "Measurement windows")


def send_invoice() -> None:
    """The invoice takes the prices from the order, and the quantities from the measurement."""
    order = WINDOWS.last("order")
    measured = WINDOWS.last("quantity determination")
    draft, _ = WINDOWS.package().create_invoice(order, [measured])
    invoice = complete_invoice(draft, KLAR, [measured], "Klar-2027-1", "2027-09-13")
    WINDOWS.send(invoice, MAX, "2027-09-13", "Invoice windows")


PRICES = {
    "06.0010": "72.00",
    "06.0020": "795.00",
    "06.0030": "1880.00",
    "06.0040": "88.00",
}
DONE = {
    "06.0010": row(1, "13"),
    "06.0020": row(2, "12"),
    "06.0030": row(3, "1"),
    "06.0040": row(4, "12"),
}
