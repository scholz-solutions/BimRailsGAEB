"""Linden, the architect: plans, describes the work, compares the bids, checks the bills."""

from collections import defaultdict
from collections.abc import Collection, Mapping
from decimal import Decimal
from math import ceil
from typing import Any, TypeAlias

import bimrails_gaeb as gaeb
from shared import bills, costs, display
from shared.contacts import ARCHITECT, INSTITUTE, MAX
from shared.measuring import calculation, measure, with_shares
from shared.office import Office
from shared.texts import describe, text

OFFICE = Office(ARCHITECT)

# Net costs by cost group.
Costs: TypeAlias = dict[str, Decimal]


def estimate_costs() -> None:
    """Max wants to know if his money is enough. With the areas of a first sketch, the usual
    costs become a rough estimate.
    """
    catalogue = OFFICE.last("house", "cost catalogue")
    estimate, _ = OFFICE.package("house").create_cost_determination(catalogue)

    def multiply(it: gaeb.CostElement) -> gaeb.CostElement:
        return it.__replace__(
            quantity=SIZES[it.full_number],
            price=gaeb.Price(unit=it.price_range.average),
            price_range=None,
        )

    estimate = gaeb.edit(estimate, gaeb.CostElement, multiply)
    determination = estimate.cost_determination
    determination = determination.__replace__(
        title=_title("Rough estimate"),
        kind="cost estimation",
        content=(*determination.content, *costs.tree(_lump_sums(FEE))),
    )
    estimate = estimate.__replace__(cost_determination=determination)
    OFFICE.send(estimate, MAX, "house", "2027-01-25", "Rough estimate")


def calculate_costs() -> None:
    """The final design is ready. The walls and the roof meet the values for a grant of the
    state. With such a tight house, moist air no longer gets out by itself, so the
    ventilation concept (DIN 1946-6) asks for fans. The architect calculates again, in more
    detail and with the exact area of the roof.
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
    document = costs.cost_document(
        "cost determination",
        _title("Cost calculation"),
        "2027-03-15",
        elements | _lump_sums(FEE),
    )
    OFFICE.send(document, MAX, "house", "2027-03-15", "Cost calculation")
    area = gaeb.find_all(document, gaeb.Property)[0]
    display.say(f"{area.name}: {area.formula} = {area.value} {area.unit}")
    display.costs(costs_at_each_stage(), BUDGET)


def plan_quantities() -> None:
    """The architect draws every detail, such as how the windows sit in the insulation
    (Ausführungsplanung, LPH 5), and chooses the standard items that the house needs. The
    quantities come from the drawings. Every calculation goes into a file of its own
    (Mengenermittlung, 31), so that everybody can check it later.
    """
    rows = {
        number: (calculation(expression, f"{row:04}A0"),)
        for row, (number, expression) in enumerate(HOUSE.items(), start=1)
    }
    planned = measure(OFFICE.package("house"), _items_of_house(), rows, ARCHITECT)
    OFFICE.send(planned, MAX, "house", "2027-05-03", "Planned quantities")
    display.quantities("Planned by the architect", planned)


def describe_work() -> None:
    """The specification has the text of each item, and the planned quantities, rounded up."""
    planned = OFFICE.last("house", "quantity determination")
    quantities = {
        it.full_number: str(ceil(Decimal(it.quantity_determination.quantity)))
        for it in gaeb.find_all(planned, gaeb.Item)
    }
    specification = bills.with_quantities(_items_of_house(), quantities)
    OFFICE.send(specification, MAX, "house", "2027-05-03", "Specification")


def enter_usual_prices() -> None:
    """The architect enters the usual price of every item. Without bids, the costs cannot be
    known more exactly. The sum is compared with the cost calculation.
    """
    specification = OFFICE.last("house", "specification")
    estimate, _ = OFFICE.package("house").create_cost_estimate(specification)
    estimate = gaeb.edit(estimate, gaeb.Item, _enter_usual_price)
    bill = estimate.bill_of_quantities.__replace__(title=_title("Priced bill"))
    estimate = estimate.__replace__(bill_of_quantities=bill)
    OFFICE.send(estimate, MAX, "house", "2027-05-10", "Priced bill")
    display.costs(costs_at_each_stage(), BUDGET)


def compare_bids() -> None:
    """The architect compares the bids item by item with each other and with the usual prices
    (Preisspiegel). The old program of Span multiplies wrong: 12 windows for 805 € are not
    9,060 €. The comparison uses the calculated amount.
    """
    estimate = OFFICE.last("house", "cost estimate")
    for trade in OFFICE.works("tender"):
        copies = OFFICE.package(trade).documents
        titles = {
            it.number
            for it in gaeb.find_all(OFFICE.last(trade, "tender"), gaeb.Category)
        }
        package = gaeb.WorkPackage([bills.only_titles(estimate, titles), *copies])
        display.comparison(package.compare_bids(), f"Bids: {trade}")


def compare_contracts() -> None:
    """The prices are agreed now. The contracts replace the estimated prices."""
    display.costs(costs_at_each_stage(), BUDGET)


def describe_change() -> None:
    """Below the old tiles, the ends of 6 rafters are rotten. Nobody could see that before.
    The architect describes the repair, again with a standard item.
    """
    library = OFFICE.last("house", "catalogue")
    specification, _ = OFFICE.package("house").create_specification(library)
    repair = bills.find_item(specification, "03.0060").__replace__(
        id=None, number="0010", quantity="6"
    )
    title = bills.category("10", "Change orders", gaeb.Entry.Item(repair))
    specification = bills.only_titles(specification, ()).insert_entry(title)
    bill = specification.bill_of_quantities.__replace__(
        id="change", name="change", title="House: repair of the rafters"
    )
    specification = specification.__replace__(project=PROJECT, bill_of_quantities=bill)
    OFFICE.send(specification, MAX, "roof", "2027-08-13", "Specification change")


def check_invoice() -> None:
    """The architect checks the last invoice of Holzer for Max. There are signed time sheets
    for 16 hours only, not for 18.
    """
    invoice = OFFICE.last("roof", "invoice")

    def check(item: gaeb.Item) -> gaeb.Item:
        if not item.flags.hourly:
            return item
        note = gaeb.AuditNote(
            status="partially approved",
            date="2027-11-12",
            text="16 of 18 hours are signed",
        )
        return item.__replace__(billed_quantity="16", audit_notes=(note,))

    checked = gaeb.edit(invoice, gaeb.Item, check)
    paid = (it for it in invoice.invoice.shares if it.counterclaim == "Yes")
    checked = with_shares(checked, "reviewed invoice", *paid)
    OFFICE.send(checked, MAX, "roof", "2027-11-12", "Checked invoice roof 2")
    display.shares(checked.invoice)


def determine_final_costs() -> None:
    """Now it is clear what the renovation has really cost. The architect adds up the last
    invoice of each trade.
    """
    invoices = [OFFICE.last(trade, "invoice") for trade in OFFICE.works("order")]
    actual = _add(FEE, *map(_of_bill, invoices))
    final = costs.cost_document(
        "cost determination",
        _title("Final costs"),
        "2027-11-19",
        _lump_sums(actual),
    )
    OFFICE.send(final, MAX, "house", "2027-11-19", "Final costs")
    display.costs(costs_at_each_stage(), BUDGET)


def share_costs() -> None:
    """The next client of the architect profits from what this house has cost: the final costs
    become costs per unit.
    """
    final = OFFICE.last("house", "cost determination")
    actual = _add(
        *({f"{group[:2]}0": amount} for group, amount in _of_elements(final).items())
    )
    usual = OFFICE.last("house", "cost catalogue")
    elements = {
        it.full_number: {
            "unit": it.unit,
            "price_range": gaeb.PriceRange(
                average=f"{actual[it.full_number] / int(SIZES[it.full_number]):.2f}"
            ),
        }
        for it in gaeb.find_all(usual, gaeb.CostElement)
    }
    catalogue, _ = OFFICE.package("house").create_cost_catalogue(final)
    determination = catalogue.cost_determination.__replace__(
        title="Costs of house Mustermann", content=costs.tree(elements)
    )
    catalogue = catalogue.__replace__(cost_determination=determination)
    OFFICE.send(catalogue, INSTITUTE, "house", "2028-01-10", "Costs per unit")


def prepare_service() -> None:
    """Every year, the filters have to be replaced and the units cleaned. Max wants one
    contract for four years. The prices come from the standard items, and the bidder only
    says how many percent more or less it wants (Auf- und Abgebotsverfahren).
    """
    library = OFFICE.last("house", "catalogue")
    source = _select(library, "service", "Service of the ventilation", SERVICE)
    source = gaeb.edit(source, gaeb.Item, _enter_usual_price)
    tender, _ = OFFICE.package("service").create_time_contract_tender(source)

    def ask(category: gaeb.Category) -> gaeb.Category:
        """Asks for one markup on a whole title, or for hourly rates."""
        if category.number != "09":
            return category.__replace__(markup_requested="Yes")
        hours = tuple(
            gaeb.Entry.Hourly(
                it.value.__replace__(
                    price=None, markup_requested=None, predicted_quantity="8"
                )
            )
            for it in category.content.value
        )
        return category.__replace__(
            content=gaeb.Content.Items(hours), markup_requested="No"
        )

    tender = gaeb.edit(
        tender, gaeb.Item, lambda it: it.__replace__(markup_requested="No")
    )
    tender = gaeb.edit(tender, gaeb.Category, ask).__replace__(
        client=MAX.as_partner("service"),
        award=gaeb.AwardInfo(
            procedure="NegCont",
            currency=gaeb.Currency(code=costs.EURO.code),
            master_agreement=gaeb.MasterAgreement(
                name=text("Service of the ventilation"),
                description=text("One service per year, and small repairs"),
                bidding_up_down="Yes",
                start="2028-03-01",
                end="2032-02-29",
                minimum_value="100.00",
                minimum_markup="10",
            ),
            opening_date="2028-01-31",
            opening_time="10:00:00",
        ),
    )
    OFFICE.send(tender, MAX, "service", "2028-01-12", "Draft tender service")


def compare_service() -> None:
    """There is only one bid for the service. The table shows what it means for each item."""
    comparison = OFFICE.package("service").compare_bids()
    display.comparison(comparison, "Bid for the service")


def costs_at_each_stage() -> dict[str, Costs]:
    """The costs that follow from the files so far, by the stages of DIN 276."""
    stages = {
        it.cost_determination.title: _of_elements(it)
        for it in OFFICE.documents("house", "cost determination")
    }
    for estimate in OFFICE.documents("house", "cost estimate"):
        stages[_title("Priced bill")] = _add(FEE, _of_bill(estimate))
    # The first order of each trade is the contract, and later ones are changes.
    orders = [OFFICE.documents(it, "order")[0] for it in OFFICE.works("order")]
    if orders:
        parts = map(_of_bill, orders)
        stages[_title("Contracts")] = _add(FEE, *parts)
    return {it: stages[_title(it)] for it in costs.STAGES if _title(it) in stages}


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
        description=describe(
            "Markup for the chimney",
            "For all items of this title, because the tiles around it have to be cut.",
        ),
        catalogue_assignments=costs.assign("363"),
    )
    (covering,) = (
        it for it in gaeb.find_all(document, gaeb.Category) if it.number == "04"
    )
    return document.insert_entry(gaeb.Entry.MarkupItem(chimney), into=covering.id)


def _items_of_house() -> gaeb.Document:
    """The specification with the standard items that the house needs, without quantities."""
    library = OFFICE.last("house", "catalogue")
    specification, _ = OFFICE.package("house").create_specification(library)
    specification = _select(specification, "house", PROJECT.title, HOUSE)
    return _open_questions(specification).__replace__(project=PROJECT)


def _title(stage: str) -> str:
    """The title of a document with the costs at a stage."""
    return f"{stage} ({costs.STAGES[stage]})"


def _add(*parts: Costs) -> Costs:
    """The sum of several costs, group by group."""
    result: Costs = defaultdict(Decimal)
    for part in parts:
        for group, amount in part.items():
            result[group] += amount
    return dict(result)


def _of_elements(document: gaeb.Document) -> Costs:
    """The costs of the elements of a cost determination."""
    elements = gaeb.find_all(document, gaeb.CostElement)
    return {it.full_number: Decimal(it.total) for it in elements}


def _of_bill(document: gaeb.Document) -> Costs:
    """The costs of a bill. Each group bears its share of a discount on the whole bill."""
    entries = (
        *gaeb.find_all(document, gaeb.Item),
        *gaeb.find_all(document, gaeb.MarkupItem),
    )
    result = _add(
        *({it.catalogue_assignments[0].code: it.total} for it in entries if it.total)
    )
    totals = document.bill_of_quantities.totals
    factor = totals.total_net / totals.total
    result = {group: round(amount * factor, 2) for group, amount in result.items()}
    # What rounding leaves over goes to the largest group.
    largest = max(result, key=lambda group: result[group])
    result[largest] += totals.total_net - sum(result.values())
    return result


def _lump_sums(amounts: Costs) -> dict[str, Mapping[str, Any]]:
    """An element for each amount."""
    return {
        group: {
            "unit": "psch",
            "quantity": "1",
            "price": gaeb.Price(unit=str(amount)),
        }
        for group, amount in sorted(amounts.items())
    }


def _select(
    document: gaeb.Document, name: str, title: str, numbers: Collection[str]
) -> gaeb.Document:
    """A new bill with some items of the library."""
    for item in gaeb.find_all(document, gaeb.Item):
        if item.full_number not in numbers:
            document = document.remove_entry(item.id)
    document = bills.only_titles(document, {number[:2] for number in numbers})
    bill = document.bill_of_quantities.__replace__(id=name, name=name, title=title)
    return document.__replace__(bill_of_quantities=bill)


def _enter_usual_price(item: gaeb.Item) -> gaeb.Item:
    """The item with the average price of the library."""
    price = gaeb.Price(unit=item.price_range.average)
    return item.__replace__(price=price, price_range=None)


# What Max can spend, including VAT. He told the architect at the first meeting.
BUDGET = Decimal(125_000)
# The architect gets a fixed fee. It is in no bill of quantities.
FEE: Costs = {"730": Decimal(11_000)}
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
PROJECT = gaeb.Project(
    name="House Mustermann",
    title="Renovation of a family house",
    currency=costs.EURO,
    alternative_bids_allowed="Yes",
)
# What the house needs: the number of the standard item, and the quantity as a calculation
# with the measures from the drawings.
HOUSE = {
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
# What the service of the ventilation needs.
SERVICE = ("08.0060", "08.0070", "09.0010")
