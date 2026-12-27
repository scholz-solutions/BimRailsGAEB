"""Span, a joiner: bids for the windows, but does not get the order."""

from shared.bills import complete_bid
from shared.contacts import MAX, SPAN
from shared.folders import Folder

WINDOWS = Folder(SPAN, "windows")


def bid() -> None:
    """Span bids too. Its old program writes version 3.1, and multiplies wrong: 12 windows for
    805 € are 9,660 €, not 9,060 €.
    """
    tender = WINDOWS.last("tender")
    draft, _ = WINDOWS.package().create_bid(tender)
    offer = complete_bid(draft, SPAN, PRICES, product="Span Wood, Uw 0.92")
    WINDOWS.send(
        offer,
        MAX,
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
