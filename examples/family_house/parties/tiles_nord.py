"""Nord, a supplier: sells the roof tiles to Holzer."""

import bimrails_gaeb as gaeb
from shared.bills import change
from shared.contacts import HOLZER, NORD
from shared.folders import Folder

ROOF = Folder(NORD, "roof")


def quote() -> None:
    """Nord enters its price for 100 tiles."""
    inquiry = ROOF.last("price inquiry")
    draft, _ = ROOF.package().create_quotation(inquiry)
    quotation = change(
        draft,
        gaeb.OrderItem,
        article_number="ZR-2846",
        list_price="160.00",
        net_price="135.00",
        price_basis="100",
    )
    quotation = change(
        quotation,
        gaeb.Order,
        quotation_number="Q-5521",
        quotation_due=gaeb.DueDate(date="2027-09-30"),
    )
    ROOF.send(quotation, HOLZER, "2027-05-31", "Quotation tiles")


def confirm() -> None:
    """Nord confirms the order, and will deliver on the date that Holzer wants."""
    purchase = ROOF.last("purchase order")
    draft, _ = ROOF.package().create_purchase_order_confirmation(purchase)
    confirmation = change(draft, gaeb.Order, confirmation_number="C-9034")
    ROOF.send(confirmation, HOLZER, "2027-07-14", "Confirmation of tiles")
