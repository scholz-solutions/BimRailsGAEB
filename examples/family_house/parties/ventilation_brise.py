"""Brise, the ventilation company: leads the consortium with Kern, and does the service."""

from decimal import Decimal

import bimrails_gaeb as gaeb
from shared import display
from shared.bills import fill_in, sign
from shared.calculating import Cost, calculate_costs
from shared.contacts import BRISE, CONSORTIUM, KERN, MAX
from shared.measuring import calculation, measure, remark, with_details, with_shares
from shared.office import Office

OFFICE = Office(BRISE)


def ask_partner() -> None:
    """Brise cannot drill the holes through the wall. So it bids together with Kern, as a
    consortium (Bietergemeinschaft) that Brise leads. Kern gets the tender.
    """
    tender = OFFICE.last("ventilation", "tender")
    subject = "Tender for partner Kern"
    OFFICE.send(tender, KERN, "ventilation", "2027-05-24", subject)


def bid() -> None:
    """Brise takes the costs of Kern into its own calculation. It uses the cost types and
    markups of this file, and nothing may be counted twice: Kern has the sleeves in its
    material, so Brise leaves them out. The unit price of an item is the sum of its last column. Only these prices
    go into the bid. Max and the architect never see the costs.
    """
    package = OFFICE.package("ventilation")
    tender = OFFICE.last("ventilation", "tender")
    drilling = OFFICE.last("ventilation", "calculation")
    cost_types = drilling.bill_of_quantities.cost_types
    units = calculate_costs(package, tender, COSTS, cost_types)
    display.calculation("Calculated by Brise", units)
    offer, _ = package.create_bid(tender)
    offer = fill_in(offer, _prices(drilling, units))
    offer = sign(offer, CONSORTIUM, "Brise Duo, heat recovery 82 %")
    OFFICE.send(offer, MAX, "ventilation", "2027-06-14", "Bid ventilation")


def measure_work() -> None:
    """After the windows, Kern drills the holes and Brise installs the units."""
    package = OFFICE.package("ventilation")
    order = OFFICE.last("ventilation", "order")
    measured = measure(package, order, DONE, CONSORTIUM)
    OFFICE.send(measured, MAX, "ventilation", "2027-09-27", "Measurement ventilation")


def bill_work() -> None:
    """The consortium sends one invoice for the work of both."""
    package = OFFICE.package("ventilation")
    order = OFFICE.last("ventilation", "order")
    measured = OFFICE.last("ventilation", "quantity determination")
    invoice, _ = package.create_invoice(order, [measured])
    invoice = with_shares(invoice, "final account")
    invoice = with_details(
        invoice, CONSORTIUM, [measured], "Brise-2027-1", "2027-09-27"
    )
    OFFICE.send(invoice, MAX, "ventilation", "2027-09-27", "Invoice ventilation")


def bid_for_service() -> None:
    """Brise wants 4 % less than the prices of the tender, and names its hourly rate."""
    tender = OFFICE.last("service", "time contract tender")
    offer, _ = OFFICE.package("service").create_bid(tender)

    def answer(item: gaeb.Item) -> gaeb.Item:
        if item.full_number == "09.0010":
            return item.__replace__(price=gaeb.Price(unit="58.00"))
        return item.__replace__(markup="0")

    offer = gaeb.edit(offer, gaeb.Item, answer)
    offer = gaeb.edit(
        offer,
        gaeb.Category,
        lambda it: it.__replace__(markup="-4" if it.number == "08" else "0"),
    )
    offer = offer.__replace__(
        contractor=BRISE.as_partner(),
        award=offer.award.__replace__(bid_date="2028-01-28"),
    )
    OFFICE.send(offer, MAX, "service", "2028-01-28", "Bid service")


def measure_service() -> None:
    """Brise replaces the filters and cleans the units."""
    package = OFFICE.package("service")
    call = OFFICE.last("service", "call order")
    period = ("2028-10-12", "2028-10-12")
    measured = measure(package, call, SERVICE_DONE, BRISE, period)
    OFFICE.send(measured, MAX, "service", "2028-10-13", "Measurement service")


def bill_service() -> None:
    """The prices of the invoice come from the time contract."""
    package = OFFICE.package("service")
    call = OFFICE.last("service", "call order")
    measured = OFFICE.last("service", "quantity determination")
    invoice, _ = package.create_invoice(call, [measured])
    invoice = _with_titles_of(OFFICE.last("service", "time contract"), invoice)
    invoice = with_shares(invoice, "final account")
    invoice = with_details(invoice, BRISE, [measured], "Brise-2028-1", "2028-10-16")
    OFFICE.send(invoice, MAX, "service", "2028-10-16", "Invoice service")
    display.invoice(invoice)


def _prices(*partners: gaeb.Document) -> dict[str, str]:
    """The unit prices that follow from the calculations of all partners."""
    result = {}
    for partner in partners:
        markups = {
            it.key: 1 + Decimal(it.markup) / 100
            for it in partner.bill_of_quantities.cost_types
        }
        for item in gaeb.find_all(partner, gaeb.Item):
            price = sum(
                Decimal(it.value) * markups[it.cost_type] for it in item.cost_approaches
            )
            result[item.full_number] = f"{price:.2f}"
    return result


def _with_titles_of(contract: gaeb.Document, invoice: gaeb.Document) -> gaeb.Document:
    """Adds the titles, for which the file of a call order has no place."""
    titles = {it.number: it.title for it in gaeb.find_all(contract, gaeb.Category)}
    bill = invoice.bill_of_quantities.__replace__(text_completeness="AllTxt")
    return gaeb.edit(
        invoice.__replace__(bill_of_quantities=bill),
        gaeb.Category,
        lambda category: category.__replace__(title=titles[category.number]),
    )


COSTS = {
    "08.0020": (Cost("W", "2.5", "52.00"), Cost("M", "1", "452.00")),
    "08.0030": (Cost("W", "1.5", "52.00"), Cost("M", "1", "132.00")),
    "08.0040": (Cost("W", "10", "52.00"), Cost("M", "1", "260.00")),
    "08.0050": (Cost("W", "5", "52.00"),),
}
DONE = {
    "08.0010": (calculation("8", "0001A0"),),
    "08.0020": (calculation("6", "0002A0"),),
    "08.0030": (calculation("2", "0003A0"),),
    "08.0040": (calculation("1", "0004A0"),),
    "08.0050": (calculation("1", "0005A0"),),
}
SERVICE_DONE = {
    "08.0060": (calculation("6+2", "0001A0"),),
    "08.0070": (calculation("6", "0002A0"),),
    "09.0010": (remark("Unit in the bedroom was noisy"), calculation("1.5", "0003A0")),
}
