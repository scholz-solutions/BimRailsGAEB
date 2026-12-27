"""Linden, the architect: plans, describes the work, compares the bids, checks the invoices."""

from collections import defaultdict
from collections.abc import Collection, Mapping
from decimal import Decimal
from math import ceil
from typing import Any, TypeAlias

import bimrails_gaeb as gaeb
from shared import costs, display
from shared.bills import (
    change,
    enter_quantities,
    find_item,
    new_title,
    only_items,
    only_titles,
)
from shared.contacts import INSTITUTE, LINDEN, MAX
from shared.folders import Folder, folders_with
from shared.invoicing import enter_shares
from shared.measuring import enter_measurements, row
from shared.texts import describe, text

HOUSE = Folder(LINDEN, "house")
ROOF = Folder(LINDEN, "roof")
SERVICE = Folder(LINDEN, "service")

# Net costs by cost group, e.g. {"363": Decimal("17708.07")}.
Costs: TypeAlias = dict[str, Decimal]


def estimate_costs() -> None:
    """Max wants to know if his money is enough. Linden multiplies the size of the house by the
    usual costs (Kostenschätzung).
    """
    catalogue = HOUSE.last("cost catalogue")
    draft, _ = HOUSE.package().create_cost_determination(catalogue)

    def enter_size(element: gaeb.CostElement) -> gaeb.CostElement:
        return element.__replace__(
            quantity=SIZES[element.full_number],
            price=gaeb.Price(unit=element.price_range.average),
            price_range=None,
        )

    estimate = gaeb.edit(draft, gaeb.CostElement, enter_size)
    content = estimate.cost_determination.content
    estimate = change(
        estimate,
        gaeb.CostDetermination,
        title=_title("Rough estimate"),
        date="2027-01-25",
        content=(*content, *costs.nest_groups(_lump_sums(FEE))),
    )
    HOUSE.send(estimate, MAX, "2027-01-25", "Rough estimate")


def calculate_costs() -> None:
    """The final design is ready. Linden calculates the costs again, in more detail and with the
    exact area of the roof (Kostenberechnung).
    """
    elements: dict[str, Mapping[str, Any]] = {
        group: {
            "unit": unit,
            "quantity": quantity,
            "price": gaeb.Price(unit=price),
            "properties": (ROOF_AREA,) if group == "363" else (),
        }
        for group, (unit, quantity, price) in FINAL_DESIGN.items()
    }
    calculation = costs.cost_document(
        "cost determination",
        _title("Cost calculation"),
        "2027-03-15",
        elements | _lump_sums(FEE),
    )
    HOUSE.send(calculation, MAX, "2027-03-15", "Cost calculation")
    (area,) = gaeb.find_all(calculation, gaeb.Property)
    display.say(f"{area.name}: {area.formula} = {area.value} {area.unit}")
    display.costs(costs_at_each_stage(), BUDGET)


def plan_quantities() -> None:
    """Linden draws every detail and chooses the standard items that the house needs. A formula
    shows how each quantity follows from the drawings (Mengenermittlung).
    """
    rows = {
        number: row(address, formula)
        for address, (number, formula) in enumerate(HOUSE_QUANTITIES.items(), start=1)
    }
    draft, _ = HOUSE.package().create_quantity_determination(_items_of_house())
    planned = enter_measurements(draft, rows, LINDEN)
    HOUSE.send(planned, MAX, "2027-05-03", "Planned quantities")
    display.quantities("Planned by Linden", planned)


def describe_work() -> None:
    """The specification contains the text of each item and the planned quantity, rounded up."""
    planned = HOUSE.last("quantity determination")
    quantities = {
        it.full_number: str(ceil(Decimal(it.quantity_determination.quantity)))
        for it in gaeb.find_all(planned, gaeb.Item)
    }
    specification = enter_quantities(_items_of_house(), quantities)
    HOUSE.send(specification, MAX, "2027-05-03", "Specification")


def enter_usual_prices() -> None:
    """Linden enters the usual price of every item (Kostenvoranschlag). This is the most exact
    estimate before there are bids.
    """
    specification = HOUSE.last("specification")
    draft, _ = HOUSE.package().create_cost_estimate(specification)
    estimate = change(
        gaeb.edit(draft, gaeb.Item, _enter_usual_price),
        gaeb.BillOfQuantities,
        title=_title("Priced bill"),
    )
    HOUSE.send(estimate, MAX, "2027-05-10", "Priced bill")
    display.costs(costs_at_each_stage(), BUDGET)


def compare_bids() -> None:
    """Linden compares the price of each item with the other bids and with the estimate
    (Preisspiegel).
    """
    estimate = HOUSE.last("cost estimate")
    for name, folder in folders_with(LINDEN, "tender").items():
        titles = gaeb.find_all(folder.last("tender"), gaeb.Category)
        part = only_titles(estimate, {it.number for it in titles})
        package = gaeb.WorkPackage([part, *folder.package().documents])
        display.comparison(package.compare_bids(), f"Bids: {name}")


def compare_contracts() -> None:
    """The agreed prices replace the estimates (Kostenanschlag)."""
    display.costs(costs_at_each_stage(), BUDGET)


def describe_change() -> None:
    """Below the old tiles, the ends of six rafters are rotten. Linden describes the repair for a
    change order (Nachtrag).
    """
    library = HOUSE.last("catalogue")
    draft, _ = HOUSE.package().create_specification(library)
    repair = find_item(draft, "03.0060").__replace__(
        id=None,
        number="0010",
        quantity="6",
        change_order=gaeb.ChangeOrderMark(number="1", status="Filed"),
    )
    title = new_title("10", "Change orders", gaeb.Entry.Item(repair))
    specification = change(
        only_titles(draft, []).insert_entry(title),
        gaeb.BillOfQuantities,
        id="change",
        name="change",
        title="House: repair of the rafters",
        date="2027-08-13",
    ).__replace__(project=PROJECT)
    ROOF.send(specification, MAX, "2027-08-13", "Specification change")


def check_invoice() -> None:
    """Linden checks all invoices for Max. Only the last one of Holzer has a mistake: 18 hours,
    but the signed time sheets show 16.
    """
    invoice = ROOF.last("invoice")

    def correct(item: gaeb.Item) -> gaeb.Item:
        if not item.flags.hourly:
            return item
        note = gaeb.AuditNote(
            status="partially approved",
            date="2027-11-12",
            text="16 of 18 hours are signed",
        )
        return item.__replace__(billed_quantity="16", audit_notes=(note,))

    (paid,) = (it for it in invoice.invoice.shares if it.counterclaim == "Yes")
    checked = enter_shares(gaeb.edit(invoice, gaeb.Item, correct), paid)
    checked = change(checked, gaeb.Invoice, kind="reviewed invoice")
    ROOF.send(checked, MAX, "2027-11-12", "Checked invoice roof 2")
    display.shares(checked.invoice)


def determine_final_costs() -> None:
    """Linden adds up the last invoice of each trade (Kostenfeststellung)."""
    invoices = [
        folder.last("invoice") for folder in folders_with(LINDEN, "order").values()
    ]
    final = costs.cost_document(
        "cost determination",
        _title("Final costs"),
        "2027-11-19",
        _lump_sums(_add(FEE, *map(_costs_of_bill, invoices))),
    )
    HOUSE.send(final, MAX, "2027-11-19", "Final costs")
    display.costs(costs_at_each_stage(), BUDGET)


def share_costs() -> None:
    """Linden divides the final costs by the size of the house. The institute gets the result for
    its next catalogue.
    """
    final = HOUSE.last("cost determination")
    usual = HOUSE.last("cost catalogue")
    totals = _by_second_level(_costs_of_elements(final))
    elements = {
        it.full_number: {
            "unit": it.unit,
            "price_range": gaeb.PriceRange(
                average=f"{totals[it.full_number] / int(SIZES[it.full_number]):.2f}"
            ),
        }
        for it in gaeb.find_all(usual, gaeb.CostElement)
    }
    draft, _ = HOUSE.package().create_cost_catalogue(final)
    catalogue = change(
        draft,
        gaeb.CostDetermination,
        title="Costs of a renovated house, per unit",
        date="2028-01-10",
        content=costs.nest_groups(elements),
    )
    HOUSE.send(catalogue, INSTITUTE, "2028-01-10", "Costs per unit")


def prepare_service() -> None:
    """The ventilation needs new filters and a cleaning every year. Linden prepares a tender for a
    time contract (Zeitvertrag). It contains the prices, and a bidder says how many percent more
    or less it wants (Auf- und Abgebotsverfahren). Only the hourly rate is open.
    """
    library = HOUSE.last("catalogue")
    source = _select(library, "service", "Service of the ventilation", SERVICE_ITEMS)
    source = gaeb.edit(source, gaeb.Item, _enter_usual_price)
    draft, _ = SERVICE.package().create_time_contract_tender(source)
    tender = change(draft, gaeb.Item, markup_requested="No")
    tender = gaeb.edit(tender, gaeb.Category, _ask_for_markup).__replace__(
        client=MAX.as_partner("service"), award=SERVICE_TERMS
    )
    SERVICE.send(tender, MAX, "2028-01-12", "Draft tender service")


def compare_service() -> None:
    """There is only one bid. The table shows the prices of the tender and the markups of Brise."""
    display.comparison(SERVICE.package().compare_bids(), "Bid for the service")


def costs_at_each_stage() -> dict[str, Costs]:
    """The costs at each stage of DIN 276 that already has a file, by its second level."""
    stages = {
        it.cost_determination.title: _costs_of_elements(it)
        for it in HOUSE.documents("cost determination")
    }
    for estimate in HOUSE.documents("cost estimate"):
        stages[_title("Priced bill")] = _add(FEE, _costs_of_bill(estimate))
    # The first order of a trade is its contract. A later one is only for a change.
    contracts = [
        folder.documents("order")[0]
        for folder in folders_with(LINDEN, "order").values()
    ]
    if contracts:
        stages[_title("Contracts")] = _add(FEE, *map(_costs_of_bill, contracts))
    return {
        it: _by_second_level(stages[_title(it)])
        for it in costs.STAGES
        if _title(it) in stages
    }


def _items_of_house() -> gaeb.Document:
    """The standard items that the house needs, without quantities."""
    library = HOUSE.last("catalogue")
    draft, _ = HOUSE.package().create_specification(library)
    document = _select(draft, "house", PROJECT.title, HOUSE_QUANTITIES)

    def mark(item: gaeb.Item) -> gaeb.Item:
        return item.__replace__(
            alternative=ALTERNATIVES.get(item.full_number),
            flags=item.flags.__replace__(provisional=PROVISIONAL.get(item.full_number)),
        )

    document = gaeb.edit(document, gaeb.Item, mark)
    (covering,) = (
        it for it in gaeb.find_all(document, gaeb.Category) if it.number == "04"
    )
    document = document.insert_entry(gaeb.Entry.MarkupItem(CHIMNEY), into=covering.id)
    document = change(document, gaeb.BillOfQuantities, date="2027-05-03")
    return document.__replace__(project=PROJECT)


def _select(
    document: gaeb.Document, name: str, title: str, numbers: Collection[str]
) -> gaeb.Document:
    """A new bill with some items of the library."""
    document = only_items(document, numbers)
    document = only_titles(document, {number[:2] for number in numbers})
    return change(document, gaeb.BillOfQuantities, id=name, name=name, title=title)


def _enter_usual_price(item: gaeb.Item) -> gaeb.Item:
    price = gaeb.Price(unit=item.price_range.average)
    return item.__replace__(price=price, price_range=None)


def _ask_for_markup(title: gaeb.Category) -> gaeb.Category:
    """Asks for one markup on the whole title, or for the rates of the hourly work."""
    if title.number != "09":
        return title.__replace__(markup_requested="Yes")
    hours = tuple(
        gaeb.Entry.Hourly(
            it.value.__replace__(
                price=None, markup_requested=None, predicted_quantity="8"
            )
        )
        for it in title.content.value
    )
    return title.__replace__(content=gaeb.Content.Items(hours), markup_requested="No")


def _title(stage: str) -> str:
    return f"{stage} ({costs.STAGES[stage]})"


def _add(*parts: Costs) -> Costs:
    """The sum of several costs, group by group."""
    result: Costs = defaultdict(Decimal)
    for part in parts:
        for group, amount in part.items():
            result[group] += amount
    return dict(result)


def _by_second_level(parts: Costs) -> Costs:
    """Adds up the third level of DIN 276, such as 361 and 363 to 360."""
    return _add(*({f"{group[:2]}0": amount} for group, amount in parts.items()))


def _costs_of_elements(document: gaeb.Document) -> Costs:
    elements = gaeb.find_all(document, gaeb.CostElement)
    return {it.full_number: Decimal(it.total) for it in elements}


def _costs_of_bill(document: gaeb.Document) -> Costs:
    """The costs of a bill. Each group gets its share of a discount on the whole bill."""
    items = gaeb.find_all(document, gaeb.Item)
    markups = gaeb.find_all(document, gaeb.MarkupItem)
    result = _add(
        *(
            {it.catalogue_assignments[0].code: it.total}
            for it in (*items, *markups)
            if it.total
        )
    )
    totals = document.bill_of_quantities.totals
    factor = totals.total_net / totals.total
    result = {group: round(amount * factor, 2) for group, amount in result.items()}
    # The largest group gets the cents that are left over from rounding.
    largest = max(result, key=lambda group: result[group])
    result[largest] += totals.total_net - sum(result.values())
    return result


def _lump_sums(amounts: Costs) -> dict[str, Mapping[str, Any]]:
    return {
        group: {"unit": "psch", "quantity": "1", "price": gaeb.Price(unit=str(amount))}
        for group, amount in amounts.items()
    }


# What Max can spend, including VAT.
BUDGET = Decimal(125_000)
# The fixed fee of Linden, which is in no bill of quantities.
FEE: Costs = {"730": Decimal(11_000)}
# The size of the outer walls, the roof, the scaffold, and the number of ventilation units and fans.
SIZES = {"330": "205", "360": "124", "390": "236", "430": "8"}
# By cost group: unit, quantity, price.
FINAL_DESIGN = {
    "334": ("St", "13", "1080"),
    "335": ("m2", "185", "150"),
    "361": ("m2", "123.48", "64"),
    "362": ("St", "2", "1150"),
    "363": ("m2", "123.48", "138"),
    "391": ("psch", "1", "1800"),
    "392": ("m2", "236", "13"),
    "394": ("m2", "124", "24"),
    "396": ("t", "7", "110"),
    "431": ("St", "8", "900"),
}
ROOF_AREA = gaeb.Property(
    id="roof-area", name="Roof area, two sides", formula="2*9.8*6.3", unit="m2"
)
PROJECT = gaeb.Project(
    name="House Mustermann",
    title="Renovation of a family house",
    currency=costs.EURO,
    alternative_bids_allowed="Yes",
)
# The number of each standard item, and its quantity from the measures in the drawings.
HOUSE_QUANTITIES = {
    "01.0010": "1",
    "01.0020": "2*(11+9)*5.9",
    "01.0030": "2*(11+9)*5.9*8",
    "02.0010": "2*9.8*6.3",
    "02.0020": "2*9.8*6.3*0.055",
    "03.0010": "2*12*6.3",
    "03.0020": "2*8.9*5.7",
    "03.0030": "2*8.9*5.7",
    "03.0040": "2*9.8*6.3",
    "03.0050": "2*9.8",
    "04.0010": "2*9.8*6.3",
    "04.0020": "2*9.8*6.3",
    "04.0030": "9.8",
    "04.0040": "2",
    "05.0010": "2*9.8",
    "05.0020": "2*9.8",
    "05.0030": "4*4.9",
    "06.0010": "13",
    "06.0020": "12",
    "06.0030": "1",
    "06.0040": "12",
    "07.0010": "36.2*4.9+8.9*3.6-26.1",
    "07.0020": "15",
    "07.0030": "36.2*4.9+8.9*3.6-26.1",
    "07.0040": "12*4.1+6.3",
    "07.0050": "36.2*0.5",
    "07.0060": "36.2*4.9+8.9*3.6-26.1",
    "07.0070": "36.2*4.9+8.9*3.6-26.1",
    "08.0010": "8",
    "08.0020": "6",
    "08.0030": "2",
    "08.0040": "1",
    "08.0050": "1",
    "09.0010": "20",
}
# Max still has to choose between gutters of zinc and of copper.
ALTERNATIVES = {
    "05.0010": gaeb.Alternative(group="1", number="0"),
    "05.0020": gaeb.Alternative(group="1", number="1"),
}
# Nobody knows yet how much plaster is loose, and how many hours are needed.
PROVISIONAL = {"07.0020": "WithoutTotal", "09.0010": "WithTotal"}
CHIMNEY = gaeb.MarkupItem(
    number="0050",
    kind="AllInCat",
    markup="2",
    description=describe(
        "Markup for the chimney",
        "For all items of this title, because the tiles around it have to be cut.",
    ),
    catalogue_assignments=costs.cost_group("363"),
)
SERVICE_ITEMS = ["08.0060", "08.0070", "09.0010"]
SERVICE_TERMS = gaeb.AwardInfo(
    procedure="NegCont",
    # A time contract has no place for the name of the currency.
    currency=gaeb.Currency(code=costs.EURO.code),
    master_agreement=gaeb.MasterAgreement(
        name=text("Service of the ventilation"),
        description=text("One service per year, and small repairs"),
        bidding_up_down="Yes",
        start="2028-03-01",
        end="2032-02-29",
        # An order below 100 € costs 25 € more.
        minimum_value="100.00",
        minimum_markup="25.00",
    ),
    opening_date="2028-01-31",
    opening_time="10:00:00",
)
