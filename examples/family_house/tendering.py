"""Chapter 2: what exactly is to be done? The architect writes the bill of quantities."""

import bills
import bimrails_gaeb as gaeb
import costs
import display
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
    display.chapter("2  Preparing the tenders (LPH 6): what exactly is to be done?")
    display.say(
        "The architect takes the items from a library of standard texts and the quantities "
        "from the drawings. Max reads the result."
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
    specification = exchange.send(
        specification, ARCHITECT, MAX, "2027-05-03", "Specification"
    )

    display.say(
        "Now the architect enters the usual prices and compares the sum with the cost "
        "calculation."
    )
    estimate, _ = gaeb.WorkPackage().create_cost_estimate(specification)
    estimate = gaeb.edit(estimate, gaeb.Item, bills.enter_usual_price)
    estimate = exchange.send(estimate, ARCHITECT, MAX, "2027-05-10", "Priced bill")
    stages["Priced bill"] = costs.add(costs.FEE, costs.of_bill(estimate))
    display.costs(stages, costs.BUDGET)
    packages = {
        trade: gaeb.WorkPackage([bills.only_titles(estimate, titles)])
        for trade, titles in bills.TRADES.items()
    }
    return library, packages
