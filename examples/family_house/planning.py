"""Chapter 1: what will it cost? The architect estimates and then calculates."""

from collections import defaultdict
from collections.abc import Iterable, Mapping
from typing import Any

import bimrails_gaeb as gaeb
import costs
import display
from bills import text
from costs import BUDGET, Costs
from project import ARCHITECT, EURO, INSTITUTE, MAX, Exchange

# Usual prices of building elements: unit, lowest, average, highest.
USUAL_PRICES = {
    "330": ("m2", "170", "210", "270"),
    "360": ("m2", "190", "245", "310"),
    "390": ("m2", "19", "25", "34"),
    "430": ("St", "700", "900", "1300"),
}
# The size of the house: outer walls with windows, roof, scaffold, ventilation units.
SIZES = {"330": "205", "360": "124", "390": "236", "430": "8"}

# The final design by the third level of DIN 276: unit, quantity, price.
FINAL_DESIGN = {
    "334": ("St", "13", "1080"),
    "335": ("m2", "185", "150"),
    "361": ("m", "151", "28"),
    "362": ("St", "2", "1150"),
    "363": ("m2", "123.48", "168"),
    "391": ("psch", "1", "1800"),
    "392": ("m2", "236", "13"),
    "394": ("m2", "124", "24"),
    "396": ("t", "7", "110"),
    "431": ("St", "8", "900"),
}
ROOF_AREA = gaeb.Property(
    id="roof-area", name="Roof area, two sides", formula="2*9.8*6.3", unit="m2"
)


def _section(number: str, entries: Iterable[gaeb.CostEntry]) -> gaeb.CostEntry:
    """A cost group with what is in it."""
    return gaeb.CostEntry.Section(
        gaeb.CostSection(
            id=f"group-{number}",
            full_number=number,
            title=text(costs.GROUPS[number]),
            content=tuple(entries),
        )
    )


def _element(number: str, fields: Mapping[str, Any]) -> gaeb.CostEntry:
    """A cost group with a price."""
    title = text(costs.GROUPS[number])
    return gaeb.CostEntry.Element(
        gaeb.CostElement(
            id=f"group-{number}", full_number=number, title=title, **fields
        )
    )


def tree(elements: Mapping[str, Mapping[str, Any]]) -> tuple[gaeb.CostEntry, ...]:
    """The elements in the cost groups above them, such as 363 in 360 in 300."""
    entries = {number: _element(number, it) for number, it in elements.items()}
    for zeros in (1, 2):
        above = defaultdict(list)
        for number, entry in entries.items():
            above[number[:-zeros] + "0" * zeros].append((number, entry))
        entries = {
            # An element of this level has nothing below it.
            group: below[0][1]
            if below[0][0] == group
            else _section(group, (entry for _, entry in below))
            for group, below in above.items()
        }
    return tuple(entries.values())


def lump_sums(amounts: Costs) -> dict[str, Mapping[str, Any]]:
    """An element for each amount."""
    return {
        group: {
            "unit": "psch",
            "quantity": "1",
            "price": gaeb.Price(unit=str(amount)),
        }
        for group, amount in sorted(amounts.items())
    }


def cost_document(
    kind: str, title: str, date: str, elements: Mapping[str, Mapping[str, Any]]
) -> gaeb.Document:
    """A document with costs by DIN 276."""
    determination = gaeb.CostDetermination(
        id="costs",
        numbers="full",
        name="Costs",
        title=title,
        method="cost by elements",
        date=date,
        price_date=date,
        currency=EURO,
        totals=gaeb.Totals(vat_percent=costs.VAT),
        content=tree(elements),
    )
    return gaeb.Document(version="3.4", kind=kind, cost_determination=determination)


def plan(exchange: Exchange) -> dict[str, Costs]:
    """Returns the cost determinations of the architect by their stage."""
    display.chapter("1  Planning (LPH 2 and 3): what will it cost?")
    display.say(
        f"Max wants to know if {display.euro(BUDGET)} are enough. The architect looks up "
        "what a roof, an insulated wall with new windows and ventilation usually cost."
    )
    usual = {
        group: {
            "unit": unit,
            "price_range": gaeb.PriceRange(
                lowest=lowest, average=average, highest=highest
            ),
        }
        for group, (unit, lowest, average, highest) in USUAL_PRICES.items()
    }
    catalogue = cost_document(
        "cost catalogue", "Usual costs of old houses", "2027-01-04", usual
    )
    catalogue = exchange.send(
        catalogue, INSTITUTE, ARCHITECT, "house", "2027-01-11", "Usual costs"
    )

    display.say("With the areas of the first sketch, this is a rough estimate.")
    estimate, _ = exchange.package(ARCHITECT, "house").create_cost_determination(
        catalogue
    )

    def multiply(it: gaeb.CostElement) -> gaeb.CostElement:
        return it.__replace__(
            quantity=SIZES[it.full_number],
            price=gaeb.Price(unit=it.price_range.average),
            price_range=None,
        )

    estimate = gaeb.edit(estimate, gaeb.CostElement, multiply)
    determination = estimate.cost_determination
    determination = determination.__replace__(
        title=costs.title("Rough estimate"),
        kind="cost estimation",
        content=(*determination.content, *tree(lump_sums(costs.FEE))),
    )
    estimate = estimate.__replace__(cost_determination=determination)
    estimate = exchange.send(
        estimate, ARCHITECT, MAX, "house", "2027-01-25", "Rough estimate"
    )

    display.say(
        "The final design is ready. The walls and the roof meet the values for a grant of "
        "the state. With such a tight house, moist air no longer gets out by itself, so "
        "the ventilation concept (DIN 1946-6) asks for fans. The architect calculates "
        "again, in more detail and with the exact area of the roof."
    )
    elements: dict[str, Mapping[str, Any]] = {
        group: {
            "unit": unit,
            "quantity": quantity,
            "price": gaeb.Price(unit=price),
            "properties": (ROOF_AREA,) if group == "363" else (),
        }
        for group, (unit, quantity, price) in FINAL_DESIGN.items()
    }
    calculation = cost_document(
        "cost determination",
        costs.title("Cost calculation"),
        "2027-03-15",
        elements | lump_sums(costs.FEE),
    )
    calculation = exchange.send(
        calculation, ARCHITECT, MAX, "house", "2027-03-15", "Cost calculation"
    )
    area = gaeb.find_all(calculation, gaeb.Property)[0]
    display.say(f"{area.name}: {area.formula} = {area.value} {area.unit}")

    stages = {
        "Rough estimate": costs.of_elements(estimate),
        "Cost calculation": costs.of_elements(calculation),
    }
    display.costs(stages, BUDGET)
    return stages
