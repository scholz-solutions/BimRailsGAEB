"""Chapter 1: what will it cost? The architect estimates and then calculates."""

from collections.abc import Iterable
from typing import Any

import bimrails_gaeb as gaeb
import costs
import display
from bills import BREAKDOWN, text
from costs import BUDGET, Costs
from project import ARCHITECT, EURO, INSTITUTE, TOWN, Exchange

# Usual prices of building elements: unit, lowest, average, highest.
USUAL_PRICES = {
    "330": ("St", "1200", "1500", "1900"),
    "360": ("m2", "190", "235", "290"),
    "390": ("m2", "12", "16", "21"),
}
FIRST_SKETCH = {"330": "36", "360": "440", "390": "660"}
BUILT = {"330": "36", "360": "455", "390": "660"}

# The final design by the third level of DIN 276: unit, quantity, price.
FINAL_DESIGN = {
    "330": {"334": ("St", "36", "1530")},
    "360": {
        "361": ("m", "320", "20"),
        "362": ("St", "4", "1000"),
        "363": ("m2", "455", "180"),
    },
    "390": {
        "391": ("psch", "1", "4500"),
        "392": ("m2", "660", "11"),
        "394": ("m2", "455", "21"),
        "396": ("t", "25", "95"),
    },
}
ROOF_AREA = gaeb.Property(
    id="roof-area", name="Roof area, two sides", formula="2*25.0*9.1", unit="m2"
)


def section(number: str, entries: Iterable[gaeb.CostEntry]) -> gaeb.CostEntry:
    """A cost group with what is in it."""
    return gaeb.CostEntry.Section(
        gaeb.CostSection(
            id=f"group-{number}",
            full_number=number,
            title=text(costs.GROUPS[number]),
            content=tuple(entries),
        )
    )


def element(number: str, unit: str, **fields: Any) -> gaeb.CostEntry:
    """A cost group with a price."""
    return gaeb.CostEntry.Element(
        gaeb.CostElement(
            id=f"group-{number}",
            full_number=number,
            title=text(costs.GROUPS[number]),
            unit=unit,
            **fields,
        )
    )


def fee() -> gaeb.CostEntry:
    """The fee of the architect."""
    ((group, amount),) = costs.FEE.items()
    price = gaeb.Price(unit=str(amount))
    return section("700", [element(group, "psch", quantity="1", price=price)])


def cost_document(
    kind: str, title: str, date: str, content: Iterable[gaeb.CostEntry]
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
        breakdown=BREAKDOWN,
        totals=gaeb.Totals(vat_percent=costs.VAT),
        content=tuple(content),
    )
    return gaeb.Document(version="3.4", kind=kind, cost_determination=determination)


def plan(exchange: Exchange) -> dict[str, Costs]:
    """Returns the cost determinations of the architect by their stage."""
    display.chapter("1  Planning (LPH 2 and 3): what will it cost?")
    display.say(
        f"The town wants to know if {display.euro(BUDGET)} are enough. The architect "
        "looks up what roofs and windows usually cost."
    )
    usual = cost_document(
        "cost catalogue",
        "Usual costs of old buildings",
        "2027-01-04",
        [
            section(
                "300",
                (
                    element(
                        number,
                        unit,
                        price_range=gaeb.PriceRange(
                            lowest=lowest, average=average, highest=highest
                        ),
                    )
                    for number, (unit, lowest, average, highest) in USUAL_PRICES.items()
                ),
            )
        ],
    )
    usual = exchange.send(
        usual, INSTITUTE, ARCHITECT, "2027-01-11", "Usual building costs"
    )

    display.say("With the areas of the first sketch, this is a rough estimate.")
    estimate, _ = gaeb.WorkPackage().create_cost_determination(usual)

    def multiply(it: gaeb.CostElement) -> gaeb.CostElement:
        return it.__replace__(
            quantity=FIRST_SKETCH[it.full_number],
            price=gaeb.Price(unit=it.price_range.average),
            price_range=None,
        )

    estimate = gaeb.edit(estimate, gaeb.CostElement, multiply)
    determination = estimate.cost_determination
    determination = determination.__replace__(
        title="Rough estimate (Kostenschätzung)",
        kind="cost estimation",
        content=(*determination.content, fee()),
    )
    estimate = estimate.__replace__(cost_determination=determination)
    estimate = exchange.send(estimate, ARCHITECT, TOWN, "2027-01-25", "Rough estimate")

    display.say(
        "The final design is ready. The architect calculates again, in more detail and "
        "with the exact area of the roof."
    )
    groups = (
        section(
            group,
            (
                element(
                    number,
                    unit,
                    quantity=quantity,
                    price=gaeb.Price(unit=price),
                    properties=(ROOF_AREA,) if number == "363" else (),
                )
                for number, (unit, quantity, price) in elements.items()
            ),
        )
        for group, elements in FINAL_DESIGN.items()
    )
    calculation = cost_document(
        "cost determination",
        "Cost calculation (Kostenberechnung)",
        "2027-03-15",
        [section("300", groups), fee()],
    )
    calculation = exchange.send(
        calculation, ARCHITECT, TOWN, "2027-03-15", "Cost calculation"
    )
    area = gaeb.find_all(calculation, gaeb.Property)[0]
    display.say(f"{area.name}: {area.formula} = {area.value} {area.unit}")

    stages = {
        "Rough estimate": costs.of_elements(estimate),
        "Cost calculation": costs.of_elements(calculation),
    }
    display.costs(stages, BUDGET)
    return stages
