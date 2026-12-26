"""The standard items of the town, and which of them each bill of quantities contains."""

from collections.abc import Iterable
from typing import NamedTuple

import bimrails_gaeb as gaeb
import costs


class Entry(NamedTuple):
    """A standard item with the lowest, the usual and the highest price."""

    outline: str
    detail: str
    unit: str
    group: str
    prices: tuple[str, str, str]
    flags: gaeb.ItemFlags = gaeb.ItemFlags()
    # What the bidder has to name, e.g. the product.
    question: str = ""


LIBRARY = {
    "10": (
        "Site and scaffolding",
        {
            "0010": Entry(
                "Site setup",
                "Set up the site, keep it ready and clear it at the end.",
                "psch",
                "391",
                ("3500", "4500", "6000"),
                gaeb.ItemFlags(lump_sum="Yes"),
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
    "20": (
        "Demolition",
        {
            "0010": Entry(
                "Remove roof tiles and battens",
                "Remove plain tiles in double lap and all battens.",
                "m2",
                "394",
                ("11.00", "14.50", "19.00"),
            ),
            "0020": Entry(
                "Dispose of rubble",
                "Load, transport and dispose of rubble without harmful substances.",
                "t",
                "396",
                ("70.00", "95.00", "130.00"),
            ),
            "0030": Entry(
                "Remove windows",
                "Remove wooden windows with their frames and dispose of them.",
                "St",
                "394",
                ("60.00", "85.00", "110.00"),
            ),
        },
    ),
    "30": (
        "Carpentry and insulation",
        {
            "0010": Entry(
                "Strengthen rafters",
                "Strengthen rafters with planks 8/20 cm of spruce, class C24.",
                "m",
                "361",
                ("15.00", "19.80", "26.00"),
            ),
            "0020": Entry(
                "Insulation between rafters",
                "Wood fibre insulation between the rafters, 200 mm thick.",
                "m2",
                "363",
                ("38.00", "46.00", "60.00"),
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
                "Wood fibre boards as a rainproof layer, 35 mm thick.",
                "m2",
                "363",
                ("22.00", "27.50", "34.00"),
            ),
            "0050": Entry(
                "Replace roof boards",
                "Replace damaged boards, 24 mm thick, where the architect says so.",
                "m2",
                "361",
                ("25.00", "31.00", "42.00"),
            ),
            "0060": Entry(
                "Repair rafter end",
                "Cut off the rotten end of a rafter and add a new one of oak.",
                "St",
                "395",
                ("220.00", "280.00", "360.00"),
            ),
        },
    ),
    "40": (
        "Roof covering",
        {
            "0010": Entry(
                "Battens and counter battens",
                "Battens 30/50 mm and counter battens 40/60 mm for plain tiles.",
                "m2",
                "363",
                ("11.00", "13.90", "17.00"),
            ),
            "0020": Entry(
                "Plain tiles in double lap",
                "Cover the roof with natural red plain tiles of clay in double lap.",
                "m2",
                "363",
                ("65.00", "78.00", "95.00"),
                question="Tile offered: ",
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
                ("820.00", "980.00", "1250.00"),
            ),
            "0050": Entry(
                "Replace single tiles",
                "Replace single broken plain tiles, scaffold not included.",
                "St",
                "363",
                ("11.00", "14.50", "19.00"),
            ),
        },
    ),
    "50": (
        "Sheet metal",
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
                "Round downpipe, size 100, with clamps, material as the gutter.",
                "m",
                "363",
                ("31.00", "38.00", "49.00"),
            ),
        },
    ),
    "60": (
        "Windows",
        {
            "0010": Entry(
                "Wooden window 120 x 180 cm",
                "Two sashes of larch, triple glazing, glazing bars as before.",
                "St",
                "334",
                ("950.00", "1150.00", "1450.00"),
                question="Glazing offered: ",
            ),
            "0020": Entry(
                "Staircase window 90 x 240 cm",
                "Arched window of oak with glazing bars, a copy of the old one.",
                "St",
                "334",
                ("1600.00", "1900.00", "2600.00"),
            ),
            "0030": Entry(
                "Inner window sill",
                "Window sill of oak, 20 cm deep, oiled.",
                "St",
                "334",
                ("75.00", "95.00", "130.00"),
            ),
            "0040": Entry(
                "Outer window sill",
                "Window sill of titanium zinc, 18 cm deep.",
                "St",
                "334",
                ("62.00", "78.00", "99.00"),
            ),
        },
    ),
    "90": (
        "Hourly work",
        {
            "0010": Entry(
                "Skilled worker, by the hour",
                "Work by the hour, only where the client has ordered it.",
                "h",
                "395",
                ("55.00", "62.00", "72.00"),
                gaeb.ItemFlags(hourly="Yes"),
            ),
        },
    ),
}

# The items of each bill: the number in the library and the quantity.
ROOF = {
    "Site and scaffolding": {"10.0010": "1", "10.0020": "660", "10.0030": "2640"},
    "Demolition": {"20.0010": "455", "20.0020": "25"},
    "Carpentry and insulation": {
        "30.0010": "320",
        "30.0020": "430",
        "30.0030": "430",
        "30.0040": "455",
        "30.0050": "30",
    },
    "Roof covering": {
        "40.0010": "455",
        "40.0020": "455",
        "40.0030": "25",
        "40.0040": "4",
    },
    "Sheet metal": {"50.0010": "50", "50.0020": "50", "50.0030": "36"},
    "Hourly work": {"90.0010": "40"},
}
WINDOWS = {
    "Windows": {
        "20.0030": "36",
        "60.0010": "30",
        "60.0020": "6",
        "60.0030": "36",
        "60.0040": "36",
    },
}
MAINTENANCE = {
    "Small roof repairs": {
        "40.0050": "400",
        "40.0030": "60",
        "50.0010": "40",
        "50.0030": "40",
    },
    "Hourly work": {"90.0010": "80"},
}

BREAKDOWN = (
    gaeb.Breakdown(name="Title", kind="BoQLevel", length="2", numeric="Yes"),
    gaeb.Breakdown(name="Item", kind="Item", length="4", numeric="Yes"),
)


SITE = gaeb.Address(
    name="Old schoolhouse",
    street="Schulplatz 1",
    postal_code="99999",
    city="Musterstadt",
)


def text(content: str) -> gaeb.Text:
    """A text without formatting."""
    return gaeb.Text.from_str(content)


def describe(outline: str, detail: str, question: str = "") -> gaeb.Description:
    """The short and the long text of an item, with a gap for an answer of the bidder."""
    short = gaeb.Text(content=(gaeb.TextNode.Text(text(outline)),))
    long: tuple[gaeb.TextNode, ...] = (gaeb.TextNode.Text(text(detail)),)
    if question:
        gap = gaeb.TextComplement(
            mark="1",
            completed_by="Bidder",
            empty="Yes",
            caption=text(question),
            body=text(""),
        )
        long += (gaeb.TextNode.Complement(gap),)
    return gaeb.Description(outline=short, detail=gaeb.Text(content=long))


def _item(number: str, entry: Entry) -> gaeb.Item:
    lowest, average, highest = entry.prices
    return gaeb.Item(
        number=number,
        unit=entry.unit,
        flags=entry.flags,
        description=describe(entry.outline, entry.detail, entry.question),
        price_range=gaeb.PriceRange(lowest=lowest, average=average, highest=highest),
        catalogue_assignments=costs.assign(entry.group),
    )


def category(
    title: str, entries: tuple[gaeb.Entry, ...], number: str | None = None
) -> gaeb.Entry:
    """A title of a bill with its items."""
    return gaeb.Entry.Category(
        gaeb.Category(
            number=number, title=text(title), content=gaeb.Content.Items(entries)
        )
    )


def with_titles(document: gaeb.Document, titles: Iterable[gaeb.Entry]) -> gaeb.Document:
    """The document with these titles in its bill instead of the old ones."""
    empty = document.bill_of_quantities.__replace__(content=gaeb.Content.Categories(()))
    document = document.__replace__(bill_of_quantities=empty)
    for title in titles:
        document = document.insert_entry(title)
    return document


def library(version: str, date: str) -> gaeb.Document:
    """All standard items of the town in one document."""
    bill = gaeb.BillOfQuantities(
        id="library",
        name="Standard",
        title="Standard items of the town",
        date=date,
        text_completeness="AllTxt",
        breakdown=BREAKDOWN,
        catalogues=(costs.CATALOGUE,),
        totals=gaeb.Totals(vat_percent=costs.VAT),
    )
    document = gaeb.Document(version=version, kind="catalogue", bill_of_quantities=bill)
    titles = (
        category(
            title,
            tuple(gaeb.Entry.Item(_item(*row)) for row in entries.items()),
            number,
        )
        for number, (title, entries) in LIBRARY.items()
    )
    return with_titles(document, titles)


def select(
    document: gaeb.Document, name: str, title: str, wanted: dict[str, dict[str, str]]
) -> gaeb.Document:
    """A new bill with the wanted items of the library in `document`."""
    items = {it.full_number: it for it in gaeb.find_all(document, gaeb.Item)}
    titles = (
        category(
            heading,
            tuple(
                gaeb.Entry.Item(items[number].__replace__(quantity=quantity))
                for number, quantity in quantities.items()
            ),
        )
        for heading, quantities in wanted.items()
    )
    bill = document.bill_of_quantities.__replace__(id=name, name=name, title=title)
    document = document.__replace__(bill_of_quantities=bill)
    return with_titles(document, titles).renumber(step=10)


def enter_usual_price(item: gaeb.Item) -> gaeb.Item:
    """The item with the average price of the library."""
    price = gaeb.Price(unit=item.price_range.average)
    return item.__replace__(price=price, price_range=None)
