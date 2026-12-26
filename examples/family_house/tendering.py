"""Chapter 2: what exactly is to be done? The architect writes the bill of quantities."""

from decimal import Decimal
from math import ceil

import bills
import bimrails_gaeb as gaeb
import costs
import display
from measuring import calculation, measure
from project import ARCHITECT, EURO, INSTITUTE, MAX, Exchange

PROJECT = gaeb.Project(
    name="House Mustermann",
    title="Renovation of a family house",
    currency=EURO,
    alternative_bids_allowed="Yes",
)


def _open_questions(document: gaeb.Document) -> gaeb.Document:
    """Marks what is not decided yet, and adds a markup for the work at the chimney."""
    alternatives = {
        "05.0010": gaeb.Alternative(group="1", number="0"),
        "05.0020": gaeb.Alternative(group="1", number="1"),
    }
    provisional = {"07.0020": "WithoutTotal", "09.0010": "WithTotal"}

    def mark(item: gaeb.Item) -> gaeb.Item:
        number = item.full_number
        flags = item.flags.__replace__(provisional=provisional.get(number))
        return item.__replace__(flags=flags, alternative=alternatives.get(number))

    document = gaeb.edit(document, gaeb.Item, mark)
    chimney = gaeb.MarkupItem(
        number="0050",
        kind="AllInCat",
        markup="2",
        description=bills.describe(
            "Markup for the chimney",
            "For all items of this title, because the tiles around it have to be cut.",
        ),
        catalogue_assignments=costs.assign("363"),
    )
    (covering,) = (
        it for it in gaeb.find_all(document, gaeb.Category) if it.number == "04"
    )
    return document.insert_entry(gaeb.Entry.MarkupItem(chimney), into=covering.id)


def prepare(
    exchange: Exchange, stages: dict[str, costs.Costs]
) -> tuple[gaeb.Document, dict[str, gaeb.WorkPackage]]:
    """Returns the item library, and for each trade a package with its priced bill."""
    display.chapter(
        "2  Preparing the tenders (LPH 5 and 6): what exactly is to be done?"
    )
    display.say(
        "The architect draws every detail, such as how the windows sit in the insulation "
        "(Ausführungsplanung, LPH 5). The texts of the bill of quantities come from a library "
        "of standard items."
    )
    library = exchange.send(
        bills.library("2027-04-01"),
        INSTITUTE,
        ARCHITECT,
        "2027-04-01",
        "Standard items",
    )
    specification, _ = gaeb.WorkPackage().create_specification(library)
    specification = _open_questions(
        bills.select(specification, "house", PROJECT.title, bills.HOUSE)
    )
    specification = specification.__replace__(project=PROJECT)

    display.say(
        "The quantities come from the drawings. The architect writes down every calculation "
        "(Mengenermittlung, 31), so that everybody can check them later. The bill gets the "
        "results, rounded up."
    )
    rows = {
        number: (calculation(expression, f"{row:04}A0"),)
        for row, (number, expression) in enumerate(bills.HOUSE.items(), start=1)
    }
    package = gaeb.WorkPackage([specification])
    planned = measure(package, specification, rows, ARCHITECT)
    planned = exchange.send(planned, ARCHITECT, MAX, "2027-05-03", "Planned quantities")
    display.quantities("Planned by the architect", planned)
    quantities = {
        it.full_number: str(ceil(Decimal(it.quantity_determination.quantity)))
        for it in gaeb.find_all(planned, gaeb.Item)
    }
    specification = bills.with_quantities(specification, quantities)
    specification = exchange.send(
        specification, ARCHITECT, MAX, "2027-05-03", "Specification"
    )

    display.say(
        "Now the architect enters the usual price of every item. Without bids, the costs "
        "cannot be known more exactly. The sum is compared with the cost calculation."
    )
    estimate, _ = gaeb.WorkPackage().create_cost_estimate(specification)
    estimate = gaeb.edit(estimate, gaeb.Item, bills.enter_usual_price)
    bill = estimate.bill_of_quantities.__replace__(title=costs.title("Priced bill"))
    estimate = estimate.__replace__(bill_of_quantities=bill)
    estimate = exchange.send(estimate, ARCHITECT, MAX, "2027-05-10", "Priced bill")
    stages["Priced bill"] = costs.add(costs.FEE, costs.of_bill(estimate))
    display.costs(stages, costs.BUDGET)
    packages = {
        trade: gaeb.WorkPackage([bills.only_titles(estimate, titles)])
        for trade, titles in bills.TRADES.items()
    }
    return library, packages
