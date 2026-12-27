"""Kessler, a roofer: bids for the roof, but does not get the order."""

import bimrails_gaeb as gaeb
from shared.bills import change, complete_bid
from shared.contacts import KESSLER, MAX
from shared.folders import Folder

ROOF = Folder(KESSLER, "roof")


def bid() -> None:
    """Kessler enters its prices. Its program can only read version 3.2, so Max has sent the
    tender in this version.
    """
    tender = ROOF.last("tender")
    draft, _ = ROOF.package().create_bid(tender)
    offer = complete_bid(draft, KESSLER, PRICES, product="Red clay tile, own stock")
    offer = change(offer, gaeb.MarkupItem, markup="1.5")
    ROOF.send(offer, MAX, "2027-06-14", "Bid roof Kessler")


PRICES = {
    "01.0010": "1950",
    "01.0020": "9.40",
    "01.0030": "0.38",
    "02.0010": "18.20",
    "02.0020": "102.00",
    "03.0010": "21.50",
    "03.0020": "37.80",
    "03.0030": "10.90",
    "03.0040": "56.40",
    "03.0050": "66.00",
    "04.0010": "14.60",
    "04.0020": "54.50",
    "04.0030": "71.00",
    "04.0040": "1190.00",
    "05.0010": "44.50",
    "05.0020": "85.00",
    "05.0030": "39.00",
    "09.0010": "64.00",
}
