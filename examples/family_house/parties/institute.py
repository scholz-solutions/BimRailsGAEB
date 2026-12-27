"""The institute: publishes usual costs and standard texts."""

import csv
from collections.abc import Mapping
from itertools import groupby
from pathlib import Path

import bimrails_gaeb as gaeb
from shared import costs
from shared.bills import new_title
from shared.contacts import INSTITUTE, LINDEN
from shared.folders import Folder
from shared.texts import describe

HOUSE = Folder(INSTITUTE, "house")


def send_usual_costs() -> None:
    """Linden gets a catalogue with the usual costs of a roof, a wall, a scaffold and
    a ventilation.
    """
    elements = {
        group: {
            "unit": unit,
            "price_range": gaeb.PriceRange(
                lowest=lowest, average=average, highest=highest
            ),
        }
        for group, (unit, lowest, average, highest) in USUAL_COSTS.items()
    }
    catalogue = costs.cost_document(
        "cost catalogue", "Usual costs of old houses", "2027-01-04", elements
    )
    HOUSE.send(catalogue, LINDEN, "2027-01-11", "Usual costs")


def send_standard_items() -> None:
    """Linden also gets a library with standard texts for bills of quantities."""
    bill = gaeb.BillOfQuantities(
        id="library",
        name="Standard",
        title="Standard items for old houses",
        date="2027-04-01",
        text_completeness="AllTxt",
        breakdown=(
            gaeb.Breakdown(name="Title", kind="BoQLevel", length="2", numeric="Yes"),
            gaeb.Breakdown(name="Item", kind="Item", length="4", numeric="Yes"),
        ),
        catalogues=(costs.CATALOGUE,),
        totals=gaeb.Totals(vat_percent=costs.VAT),
        content=gaeb.Content.Categories(()),
    )
    library = gaeb.Document(version="3.4", kind="catalogue", bill_of_quantities=bill)
    with ITEMS.open(encoding="utf-8", newline="") as file:
        titles = groupby(
            csv.DictReader(file), lambda it: (it["number"][:2], it["title"])
        )
        for (number, name), rows in titles:
            library = library.insert_entry(new_title(number, name, *map(_item, rows)))
    HOUSE.send(library, LINDEN, "2027-04-01", "Standard items")


def _item(row: Mapping[str, str]) -> gaeb.Entry:
    # A service is no building cost, so DIN 276 has no group for it.
    groups = costs.cost_group(row["cost_group"]) if row["cost_group"] else ()
    return gaeb.Entry.Item(
        gaeb.Item(
            number=row["number"][3:],
            unit=row["unit"],
            flags=gaeb.ItemFlags(
                lump_sum="Yes" if row["unit"] == "psch" else None,
                hourly="Yes" if row["unit"] == "h" else None,
            ),
            description=describe(row["outline"], row["detail"], row["question"]),
            price_range=gaeb.PriceRange(
                lowest=row["lowest"], average=row["average"], highest=row["highest"]
            ),
            catalogue_assignments=groups,
        )
    )


# By cost group: unit, lowest, average and highest price.
USUAL_COSTS = {
    "330": ("m2", "170", "210", "270"),
    "360": ("m2", "190", "245", "310"),
    "390": ("m2", "19", "25", "34"),
    "430": ("St", "700", "900", "1300"),
}
ITEMS = Path(__file__).with_name("institute_items.csv")
