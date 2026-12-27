"""Brise, a ventilation company: leads the consortium with Kern, and does the service later."""

from decimal import Decimal

import bimrails_gaeb as gaeb
from shared import display
from shared.approaches import Approach, enter_approaches
from shared.bills import change, complete_bid
from shared.contacts import BRISE, CONSORTIUM, KERN, MAX
from shared.folders import Folder
from shared.invoicing import complete_invoice
from shared.measuring import enter_measurements, row

VENTILATION = Folder(BRISE, "ventilation")
SERVICE = Folder(BRISE, "service")


def ask_partner() -> None:
    """Brise cannot drill holes through walls. So it bids together with Kern as a consortium
    (Bietergemeinschaft), and gives Kern a copy of the tender.
    """
    tender = VENTILATION.last("tender")
    VENTILATION.send(tender, KERN, "2027-05-24", "Tender for partner Kern")


def bid() -> None:
    """Brise calculates the other items with the cost types and markups of Kern. The bid contains
    only the unit prices, so Max does not see the costs.
    """
    tender = VENTILATION.last("tender")
    drilling = VENTILATION.last("calculation")
    draft, _ = VENTILATION.package().create_calculation(tender)
    units = enter_approaches(draft, APPROACHES, drilling.bill_of_quantities.cost_types)
    display.calculation("Calculated by Brise", units)

    prices = _unit_prices(drilling) | _unit_prices(units)
    draft, _ = VENTILATION.package().create_bid(tender)
    offer = complete_bid(
        draft, CONSORTIUM, prices, product="Brise Duo, heat recovery 82 %"
    )
    VENTILATION.send(offer, MAX, "2027-06-14", "Bid ventilation")


def measure_work() -> None:
    """After the windows, Kern drills the holes and Brise installs the units."""
    order = VENTILATION.last("order")
    draft, _ = VENTILATION.package().create_quantity_determination(order)
    measured = enter_measurements(draft, DONE, CONSORTIUM, ("2027-09-13", "2027-09-24"))
    VENTILATION.send(measured, MAX, "2027-09-27", "Measurement ventilation")


def send_invoice() -> None:
    """The consortium sends one invoice for the work of both."""
    order = VENTILATION.last("order")
    measured = VENTILATION.last("quantity determination")
    draft, _ = VENTILATION.package().create_invoice(order, [measured])
    invoice = complete_invoice(
        draft, CONSORTIUM, [measured], "Brise-2027-1", "2027-09-27"
    )
    VENTILATION.send(invoice, MAX, "2027-09-27", "Invoice ventilation")


def bid_for_service() -> None:
    """Brise wants 4 % less than the prices of the tender, and names its hourly rate."""
    tender = SERVICE.last("time contract tender")
    draft, _ = SERVICE.package().create_bid(tender)

    def enter_markup(title: gaeb.Category) -> gaeb.Category:
        return title.__replace__(markup="-4" if title.number == "08" else "0")

    def enter_rate(item: gaeb.Item) -> gaeb.Item:
        if item.full_number == HOURLY_WORK:
            return item.__replace__(price=gaeb.Price(unit="58.00"))
        return item.__replace__(markup="0")

    offer = gaeb.edit(draft, gaeb.Category, enter_markup)
    offer = gaeb.edit(offer, gaeb.Item, enter_rate)
    offer = change(offer, gaeb.AwardInfo, bid_date="2028-01-28")
    offer = offer.__replace__(contractor=BRISE.as_partner())
    SERVICE.send(offer, MAX, "2028-01-28", "Bid service")


def measure_service() -> None:
    """Brise replaces the filters and cleans the units."""
    call = SERVICE.last("call order")
    draft, _ = SERVICE.package().create_quantity_determination(call)
    measured = enter_measurements(
        draft, SERVICE_DONE, BRISE, ("2028-10-12", "2028-10-12")
    )
    SERVICE.send(measured, MAX, "2028-10-13", "Measurement service")


def send_service_invoice() -> None:
    """The prices of the invoice come from the time contract."""
    contract = SERVICE.last("time contract")
    call = SERVICE.last("call order")
    measured = SERVICE.last("quantity determination")
    draft, _ = SERVICE.package().create_invoice(call, [measured])
    draft = _with_titles_of(contract, draft)
    invoice = complete_invoice(draft, BRISE, [measured], "Brise-2028-1", "2028-10-16")
    SERVICE.send(invoice, MAX, "2028-10-16", "Invoice service")
    display.invoice(invoice)


def _unit_prices(calculation: gaeb.Document) -> dict[str, str]:
    """The price of each item: the sum of its costs with their markups."""
    markups = {
        it.key: 1 + Decimal(it.markup) / 100
        for it in calculation.bill_of_quantities.cost_types
    }
    return {
        item.full_number: f"{sum(Decimal(it.value) * markups[it.cost_type] for it in item.cost_approaches):.2f}"
        for item in gaeb.find_all(calculation, gaeb.Item)
    }


def _with_titles_of(contract: gaeb.Document, invoice: gaeb.Document) -> gaeb.Document:
    """Adds the names of the titles, which a call order does not contain."""
    names = {it.number: it.title for it in gaeb.find_all(contract, gaeb.Category)}
    invoice = change(invoice, gaeb.BillOfQuantities, text_completeness="AllTxt")
    return gaeb.edit(
        invoice, gaeb.Category, lambda it: it.__replace__(title=names[it.number])
    )


# The material of Kern contains the sleeves in the wall, so they are not in here.
APPROACHES = {
    "08.0020": (Approach("W", "2.5", "52.00"), Approach("M", "1", "452.00")),
    "08.0030": (Approach("W", "1.5", "52.00"), Approach("M", "1", "132.00")),
    "08.0040": (Approach("W", "10", "52.00"), Approach("M", "1", "260.00")),
    "08.0050": (Approach("W", "5", "52.00"),),
}
DONE = {
    "08.0010": row(1, "8"),
    "08.0020": row(2, "6"),
    "08.0030": row(3, "2"),
    "08.0040": row(4, "1"),
    "08.0050": row(5, "1"),
}
HOURLY_WORK = "09.0010"
SERVICE_DONE = {
    "08.0060": row(1, "6+2"),
    "08.0070": row(2, "6"),
    "09.0010": row(3, "1.5", "Unit in the bedroom was noisy"),
}
