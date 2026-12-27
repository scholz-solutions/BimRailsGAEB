"""Klar, a window maker: bids for the windows, wins and installs them."""

from shared.bills import fill_in, sign
from shared.contacts import KLAR, MAX
from shared.measuring import calculation, measure, with_details, with_shares
from shared.office import Office

OFFICE = Office(KLAR)


def bid() -> None:
    """Klar enters its prices and names the window that it offers."""
    offer, _ = OFFICE.package("windows").create_bid(OFFICE.last("windows", "tender"))
    offer = sign(fill_in(offer, PRICES), KLAR, "Klar Therm 3, Uw 0.85")
    OFFICE.send(offer, MAX, "windows", "2027-06-14", "Bid windows Klar")


def measure_work() -> None:
    """The windows come first, because the insulation has to join them. Klar measures its work."""
    package = OFFICE.package("windows")
    order = OFFICE.last("windows", "order")
    measured = measure(package, order, DONE, KLAR)
    OFFICE.send(measured, MAX, "windows", "2027-09-13", "Measurement windows")


def bill_work() -> None:
    """Klar sends one invoice for the measured work."""
    package = OFFICE.package("windows")
    order = OFFICE.last("windows", "order")
    measured = OFFICE.last("windows", "quantity determination")
    invoice, _ = package.create_invoice(order, [measured])
    invoice = with_shares(invoice, "final account")
    invoice = with_details(invoice, KLAR, [measured], "Klar-2027-1", "2027-09-13")
    OFFICE.send(invoice, MAX, "windows", "2027-09-13", "Invoice windows")


PRICES = {
    "06.0010": "72.00",
    "06.0020": "795.00",
    "06.0030": "1880.00",
    "06.0040": "88.00",
}
DONE = {
    "06.0010": (calculation("13", "0001A0"),),
    "06.0020": (calculation("12", "0002A0"),),
    "06.0030": (calculation("1", "0003A0"),),
    "06.0040": (calculation("12", "0004A0"),),
}
