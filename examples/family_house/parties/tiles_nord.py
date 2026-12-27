"""Nord, the supplier of Holzer: sells the roof tiles."""

import bimrails_gaeb as gaeb
from shared.contacts import HOLZER, NORD
from shared.office import Office

OFFICE = Office(NORD)


def quote() -> None:
    """Nord adds its prices to the inquiry."""
    inquiry = OFFICE.last("roof", "price inquiry")
    quotation, _ = OFFICE.package("roof").create_quotation(inquiry)

    def offer(item: gaeb.OrderItem) -> gaeb.OrderItem:
        return item.__replace__(
            article_number="ZR-2846",
            list_price="160.00",
            net_price="135.00",
            price_basis="100",
        )

    quotation = gaeb.edit(quotation, gaeb.OrderItem, offer)
    order = quotation.order.__replace__(
        quotation_number="Q-5521", quotation_due=gaeb.DueDate(date="2027-09-30")
    )
    quotation = quotation.__replace__(order=order)
    OFFICE.send(quotation, HOLZER, "roof", "2027-05-31", "Quotation tiles")


def confirm() -> None:
    """Nord confirms the purchase order."""
    purchase = OFFICE.last("roof", "purchase order")
    confirmation, _ = OFFICE.package("roof").create_purchase_order_confirmation(
        purchase
    )
    order = confirmation.order.__replace__(confirmation_number="C-9034")
    confirmation = confirmation.__replace__(order=order)
    OFFICE.send(confirmation, HOLZER, "roof", "2027-07-14", "Confirmation of tiles")
