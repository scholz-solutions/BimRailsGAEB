"""Kessler, a roofer: bids for the roof, but does not win."""

import bimrails_gaeb as gaeb
from shared.bills import fill_in, sign
from shared.contacts import KESSLER, MAX
from shared.office import Office

OFFICE = Office(KESSLER)


def bid() -> None:
    """The program of Kessler can only read version 3.2, so the tender came in this version."""
    offer, _ = OFFICE.package("roof").create_bid(OFFICE.last("roof", "tender"))
    offer = gaeb.edit(offer, gaeb.MarkupItem, lambda it: it.__replace__(markup="1.5"))
    offer = sign(fill_in(offer, PRICES), KESSLER, "Red clay tile, own stock")
    OFFICE.send(offer, MAX, "roof", "2027-06-14", "Bid roof Kessler")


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
