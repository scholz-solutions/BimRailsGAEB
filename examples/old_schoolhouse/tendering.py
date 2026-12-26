"""Chapter 2: what exactly is to be done? The architect writes a bill for each trade."""

from typing import NamedTuple

import bills
import bimrails_gaeb as gaeb
import costs
import display
from project import ARCHITECT, EURO, TOWN, Exchange

PROJECT = gaeb.Project(
    name="Old schoolhouse",
    title="Renovation of the old schoolhouse",
    currency=EURO,
    alternative_bids_allowed="Yes",
)


class Tenders(NamedTuple):
    """The documents about each trade, each with a cost estimate and a tender."""

    library: gaeb.Document
    roof: gaeb.WorkPackage
    windows: gaeb.WorkPackage


def _open_questions(document: gaeb.Document) -> gaeb.Document:
    """Marks what the town has not decided yet, and adds a markup for the dormers."""
    zinc = gaeb.Alternative(group="1", number="0")
    copper = gaeb.Alternative(group="1", number="1")

    def mark(item: gaeb.Item) -> gaeb.Item:
        flags = item.flags
        match str(item.description.outline):
            case "Gutter of titanium zinc":
                return item.__replace__(alternative=zinc)
            case "Gutter of copper":
                return item.__replace__(alternative=copper)
            case "Replace roof boards":
                flags = flags.__replace__(provisional="WithoutTotal")
            case "Skilled worker, by the hour":
                flags = flags.__replace__(provisional="WithTotal")
        return item.__replace__(flags=flags)

    document = gaeb.edit(document, gaeb.Item, mark)
    covering = next(
        it
        for it in gaeb.find_all(document, gaeb.Category)
        if str(it.title) == "Roof covering"
    )
    dormers = gaeb.MarkupItem(
        number="0050",
        kind="AllInCat",
        markup="2",
        description=bills.describe(
            "Markup for the dormers",
            "For all items of this title, because the dormers need more time.",
        ),
        catalogue_assignments=costs.assign("363"),
    )
    return document.insert_entry(gaeb.Entry.MarkupItem(dormers), into=covering.id)


def prepare(exchange: Exchange, stages: dict[str, costs.Costs]) -> Tenders:
    """Returns the documents of the town about each trade, and adds a stage of the costs."""
    display.chapter("2  Preparing the tender (LPH 6): what exactly is to be done?")
    display.say(
        "The town has standard items for its buildings. The architect takes the items "
        "from there and the quantities from the drawings, one bill for each trade."
    )
    library = exchange.send(
        bills.library("3.4", "2027-04-01"),
        TOWN,
        ARCHITECT,
        "2027-04-01",
        "Standard items",
    )
    packages = {}
    for trade, wanted in {"roof": bills.ROOF, "windows": bills.WINDOWS}.items():
        specification, _ = gaeb.WorkPackage().create_specification(library)
        specification = bills.select(
            specification, trade, f"Old schoolhouse: {trade}", wanted
        )
        if trade == "roof":
            specification = _open_questions(specification)
        specification = specification.__replace__(project=PROJECT)
        specification = exchange.send(
            specification, ARCHITECT, TOWN, "2027-05-03", f"Specification {trade}"
        )
        packages[trade] = gaeb.WorkPackage([specification])

    display.say(
        "The town has read both. Now the architect enters the usual prices and compares "
        "the sum with the cost calculation."
    )
    priced = costs.FEE
    for trade, package in packages.items():
        estimate, _ = package.create_cost_estimate(package.documents[-1])
        estimate = gaeb.edit(estimate, gaeb.Item, bills.enter_usual_price)
        estimate = exchange.send(
            estimate, ARCHITECT, TOWN, "2027-05-10", f"Priced bill {trade}"
        )
        package.add(estimate)
        priced = costs.add(priced, costs.of_bill(estimate))
    stages["Priced bills"] = priced
    display.costs(stages, costs.BUDGET)
    return Tenders(library, **packages)
