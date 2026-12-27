"""The institute: publishes usual costs and standard texts."""

from typing import NamedTuple

import bimrails_gaeb as gaeb
from shared import costs
from shared.bills import category
from shared.contacts import ARCHITECT, INSTITUTE
from shared.office import Office
from shared.texts import describe

OFFICE = Office(INSTITUTE)

# Usual prices of building elements: unit, lowest, average, highest.
USUAL_PRICES = {
    "330": ("m2", "170", "210", "270"),
    "360": ("m2", "190", "245", "310"),
    "390": ("m2", "19", "25", "34"),
    "430": ("St", "700", "900", "1300"),
}


class Entry(NamedTuple):
    """A standard item with the lowest, the usual and the highest price."""

    outline: str
    detail: str
    unit: str
    group: str
    prices: tuple[str, str, str]
    # What the bidder has to name, e.g. the product.
    question: str = ""


LIBRARY = {
    "01": (
        "Site and scaffolding",
        {
            "0010": Entry(
                "Site setup",
                "Set up the site, keep it ready and clear it at the end.",
                "psch",
                "391",
                ("1400", "1800", "2600"),
            ),
            "0020": Entry(
                "Scaffold with roof protection",
                "Facade scaffold with a roof protection wall, 4 weeks of use included.",
                "m2",
                "392",
                ("8.20", "9.80", "12.50"),
            ),
            "0030": Entry(
                "Scaffold, further week",
                "Use of the scaffold for one more week, per square metre.",
                "m2Wo",
                "392",
                ("0.25", "0.35", "0.50"),
            ),
        },
    ),
    "02": (
        "Demolition",
        {
            "0010": Entry(
                "Remove roof tiles and battens",
                "Remove roof tiles, battens and the old insulation.",
                "m2",
                "394",
                ("13.00", "17.00", "23.00"),
            ),
            "0020": Entry(
                "Dispose of rubble",
                "Load, transport and dispose of rubble without harmful substances.",
                "t",
                "396",
                ("80.00", "110.00", "150.00"),
            ),
        },
    ),
    "03": (
        "Carpentry and roof insulation",
        {
            "0010": Entry(
                "Strengthen rafters",
                "Strengthen rafters with planks of spruce, class C24, to 200 mm height.",
                "m",
                "361",
                ("15.00", "19.80", "26.00"),
            ),
            "0020": Entry(
                "Insulation between rafters",
                "Mineral wool between the rafters, 200 mm thick, 0.035 W/(mK).",
                "m2",
                "363",
                ("29.00", "36.00", "46.00"),
            ),
            "0030": Entry(
                "Vapour control layer",
                "Vapour control layer, all joints airtight.",
                "m2",
                "363",
                ("8.50", "11.50", "15.00"),
            ),
            "0040": Entry(
                "Wood fibre boards on rafters",
                "Wood fibre boards as insulation and rainproof layer, 120 mm thick.",
                "m2",
                "363",
                ("44.00", "54.00", "68.00"),
            ),
            "0050": Entry(
                "Extend the eaves",
                "Extend the roof at the eaves, because the insulated wall is thicker.",
                "m",
                "361",
                ("48.00", "62.00", "80.00"),
            ),
            "0060": Entry(
                "Repair rafter end",
                "Cut off the rotten end of a rafter and replace it with new wood.",
                "St",
                "395",
                ("220.00", "280.00", "360.00"),
            ),
        },
    ),
    "04": (
        "Roof covering",
        {
            "0010": Entry(
                "Battens and counter battens",
                "Battens 30/50 mm and counter battens 40/60 mm.",
                "m2",
                "363",
                ("11.00", "13.90", "17.00"),
            ),
            "0020": Entry(
                "Roof tiles",
                "Cover the roof with natural red roof tiles of clay.",
                "m2",
                "363",
                ("42.00", "52.00", "66.00"),
                "Tile offered: ",
            ),
            "0030": Entry(
                "Ridge tiles",
                "Ridge tiles, fixed dry with clamps.",
                "m",
                "363",
                ("55.00", "68.00", "85.00"),
            ),
            "0040": Entry(
                "Roof window",
                "Roof window with triple glazing, 78 x 118 cm, with flashing.",
                "St",
                "362",
                ("950.00", "1150.00", "1450.00"),
            ),
        },
    ),
    "05": (
        "Gutters",
        {
            "0010": Entry(
                "Gutter of titanium zinc",
                "Half-round gutter of titanium zinc, size 333, with brackets.",
                "m",
                "363",
                ("38.00", "46.00", "58.00"),
            ),
            "0020": Entry(
                "Gutter of copper",
                "Half-round gutter of copper, size 333, with brackets.",
                "m",
                "363",
                ("68.00", "82.00", "99.00"),
            ),
            "0030": Entry(
                "Downpipe",
                "Round downpipe, size 100, with clamps for the insulated wall.",
                "m",
                "363",
                ("31.00", "38.00", "49.00"),
            ),
        },
    ),
    "06": (
        "Windows",
        {
            "0010": Entry(
                "Remove window",
                "Remove an old window with its sills and dispose of it.",
                "St",
                "394",
                ("55.00", "75.00", "110.00"),
            ),
            "0020": Entry(
                "Window 130 x 140 cm",
                "Window with triple glazing, Uw at most 0.95 W/(m2K), flush with the "
                "insulation, airtight inside and rainproof outside.",
                "St",
                "334",
                ("690.00", "820.00", "1050.00"),
                "Window offered: ",
            ),
            "0030": Entry(
                "Patio door 200 x 215 cm",
                "Patio door with triple glazing, Uw at most 0.95 W/(m2K).",
                "St",
                "334",
                ("1600.00", "1950.00", "2600.00"),
            ),
            "0040": Entry(
                "Outer window sill",
                "Window sill of aluminium, deep enough for the insulated wall.",
                "St",
                "334",
                ("70.00", "92.00", "120.00"),
            ),
        },
    ),
    "07": (
        "Facade insulation",
        {
            "0010": Entry(
                "Clean the old plaster",
                "Clean the old plaster with high pressure and check if it holds.",
                "m2",
                "335",
                ("3.80", "5.20", "7.50"),
            ),
            "0020": Entry(
                "Replace loose plaster",
                "Remove loose plaster and level the wall, where the architect says so.",
                "m2",
                "395",
                ("29.00", "38.00", "52.00"),
            ),
            "0030": Entry(
                "Insulation of mineral wool, 180 mm",
                "Boards of mineral wool, 0.035 W/(mK), glued and dowelled, so that the "
                "U-value of the wall is at most 0.20 W/(m2K).",
                "m2",
                "335",
                ("62.00", "74.00", "92.00"),
            ),
            "0040": Entry(
                "Insulation of the window reveals",
                "Insulate the reveals beside and above the windows, 30 mm thick.",
                "m",
                "335",
                ("18.00", "24.00", "32.00"),
            ),
            "0050": Entry(
                "Insulation of the base",
                "Boards for the base of the wall that tolerate water, 140 mm thick.",
                "m2",
                "335",
                ("70.00", "88.00", "115.00"),
            ),
            "0060": Entry(
                "Reinforcement layer",
                "Mortar with a mesh of glass fibre.",
                "m2",
                "335",
                ("25.00", "31.00", "40.00"),
            ),
            "0070": Entry(
                "Top coat",
                "Mineral plaster, 3 mm grain, with a coat of paint.",
                "m2",
                "335",
                ("22.00", "29.00", "38.00"),
            ),
        },
    ),
    "08": (
        "Ventilation",
        {
            "0010": Entry(
                "Core drilling through the outer wall",
                "Hole for a ventilation unit with a sleeve as long as the insulated wall "
                "is thick.",
                "St",
                "431",
                ("110.00", "145.00", "190.00"),
            ),
            "0020": Entry(
                "Ventilation unit with heat recovery",
                "Unit for one room that works in a pair: one blows in while the other "
                "blows out. Heat recovery of at least 80 %.",
                "St",
                "431",
                ("560.00", "690.00", "890.00"),
                "Unit offered: ",
            ),
            "0030": Entry(
                "Exhaust fan",
                "Fan for the bathroom or kitchen, controlled by the humidity.",
                "St",
                "431",
                ("200.00", "260.00", "340.00"),
            ),
            "0040": Entry(
                "Control and connection",
                "Control for all units, with the electrical connection.",
                "psch",
                "431",
                ("750.00", "980.00", "1300.00"),
            ),
            "0050": Entry(
                "Set up the ventilation",
                "Set the air flows of the ventilation concept, measure them and explain "
                "the system to the owner.",
                "psch",
                "431",
                ("250.00", "350.00", "480.00"),
            ),
            "0060": Entry(
                "Replace filter",
                "Replace the filter of a unit or fan, the filter included.",
                "St",
                "431",
                ("9.00", "12.50", "18.00"),
            ),
            "0070": Entry(
                "Clean ventilation unit",
                "Clean the heat exchanger and the fan of a unit and test it.",
                "St",
                "431",
                ("20.00", "28.00", "40.00"),
            ),
        },
    ),
    "09": (
        "Hourly work",
        {
            "0010": Entry(
                "Skilled worker, by the hour",
                "Work by the hour, only where the client has ordered it.",
                "h",
                "395",
                ("55.00", "62.00", "72.00"),
            ),
        },
    ),
}


def _item(number: str, entry: Entry) -> gaeb.Entry:
    lowest, average, highest = entry.prices
    flags = gaeb.ItemFlags(
        lump_sum="Yes" if entry.unit == "psch" else None,
        hourly="Yes" if entry.unit == "h" else None,
    )
    item = gaeb.Item(
        number=number,
        unit=entry.unit,
        flags=flags,
        description=describe(entry.outline, entry.detail, entry.question),
        price_range=gaeb.PriceRange(lowest=lowest, average=average, highest=highest),
        catalogue_assignments=costs.assign(entry.group),
    )
    return gaeb.Entry.Item(item)


def send_usual_costs() -> None:
    """The institute sells a catalogue to architects: what a roof, an insulated wall with new
    windows and a ventilation usually cost.
    """
    usual = {
        group: {
            "unit": unit,
            "price_range": gaeb.PriceRange(
                lowest=lowest, average=average, highest=highest
            ),
        }
        for group, (unit, lowest, average, highest) in USUAL_PRICES.items()
    }
    catalogue = costs.cost_document(
        "cost catalogue", "Usual costs of old houses", "2027-01-04", usual
    )
    OFFICE.send(catalogue, ARCHITECT, "house", "2027-01-11", "Usual costs")


def send_standard_items() -> None:
    """The institute also has a library with standard texts for bills of quantities."""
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
    document = gaeb.Document(version="3.4", kind="catalogue", bill_of_quantities=bill)
    for number, (title, entries) in LIBRARY.items():
        items = (_item(*row) for row in entries.items())
        document = document.insert_entry(category(number, title, *items))
    OFFICE.send(document, ARCHITECT, "house", "2027-04-01", "Standard items")
