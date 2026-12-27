"""Span, a joiner with an old program: bids for the windows, but does not win."""

from shared.bills import fill_in, sign
from shared.contacts import MAX, SPAN
from shared.office import Office

OFFICE = Office(SPAN)


def bid() -> None:
    """Span enters its prices too. Its old program writes version 3.1, and a wrong amount."""
    offer, _ = OFFICE.package("windows").create_bid(OFFICE.last("windows", "tender"))
    offer = sign(fill_in(offer, PRICES), SPAN, "Span Wood, Uw 0.92")
    OFFICE.send(
        offer,
        MAX,
        "windows",
        "2027-06-14",
        "Bid windows Span",
        damage=lambda xml: xml.replace(b"9660.00", b"9060.00"),
    )


PRICES = {
    "06.0010": "78.00",
    "06.0020": "805.00",
    "06.0030": "1990.00",
    "06.0040": "95.00",
}
