"""Everything that the example prints."""

from collections import defaultdict
from collections.abc import Callable, Iterable, Mapping, Sequence
from decimal import Decimal
from inspect import getdoc
from pathlib import Path

import bimrails_gaeb as gaeb
from rich.console import Console
from rich.markup import escape
from rich.panel import Panel
from rich.table import Table
from shared.costs import GROUPS, STAGES, VAT

console = Console(width=110, highlight=False)

OLD_HOUSE = r"""
       ~  ~    ___     ~  ~
         ~   _/  .\_  ~
           _/ .    \_
        __/    [ ]  .\__
       /_________________\
     ~  | [ ]   .   [ ] | ~
    ~   |  .   ___    . |  ~
     ~  | [ ] |  .| [ ] | ~
"""
NEW_HOUSE = r"""
               ___
             _/###\_
           _/#######\_
        __/##_[=]_####\__
       /_#################_\
       || [=]  o   o [=] ||
       ||      ___       ||
       || [=] |  o|  [=] ||
"""


def euro(amount: Decimal | str | None) -> str:
    """An amount, or a dash."""
    return "–" if amount is None else f"{Decimal(amount):,.2f} €"


def say(text: str) -> None:
    """One line that explains a number."""
    console.print(f" {text}")


def cover(house: str, title: str, text: str, colour: str) -> None:
    """A picture of the house with a text below it."""
    console.print(
        Panel.fit(
            f"[{colour}]{escape(house)}[/]\n[bold]{title}[/]\n{text}", padding=(0, 4)
        )
    )


def chapter(title: str) -> None:
    """The heading of a chapter."""
    console.print()
    console.rule(f"[bold cyan]{title}", align="left")


def step(action: Callable[[], None]) -> None:
    """The name of a step, and its docstring as the story."""
    module = action.__module__.rsplit(".", 1)[-1]
    text = " ".join((getdoc(action) or "").split())
    console.print(f"\n[bold]{module}[/].{action.__name__}")
    console.print(escape(text))


def delivery(
    document: gaeb.Document, phase: str, sender: str, recipient: str, name: str
) -> None:
    """One line for a file that was sent, with its net total."""
    source = document.bill_of_quantities or document.cost_determination
    net = source.totals.total_net if source and source.totals else None
    console.print(
        f" [dim]{document.creation.date}[/] [black on cyan] {phase:<4} [/] "
        f"{sender:>9} → {recipient:<9} [green]{name:<43}[/]"
        f"[dim]{document.version:<8}[/] {euro(net) if net else '':>13}"
    )


def copies(names: Sequence[str], sender: str, recipient: str) -> None:
    """One line for the copies of several files."""
    numbers = ", ".join(name[:2] for name in names)
    console.print(f"   {sender} → {recipient}: copies of {numbers}")


def missing(draft: gaeb.Document) -> None:
    """What the library has left open in a draft."""
    console.print(" Still missing in the draft:")
    notices(draft.notices())


def notices(items: Iterable[gaeb.Notice]) -> None:
    """What the library reports about a document."""
    for item in items:
        console.print(f"   [yellow]! {escape(str(item))}")


def comparison(result: gaeb.PriceComparison, title: str) -> None:
    """The prices of all bids side by side. The lowest total of a bid is green."""

    def name(offer: gaeb.Offer) -> str:
        if offer.kind == "cost estimate":
            return "Estimate"
        suffix = " (alternative)" if offer.kind == "alternative bid" else ""
        return f"{offer.bidder}{suffix}"

    def price(offered: gaeb.OfferedPrice | None) -> str:
        """The unit price, a markup, or both in a time contract."""
        if offered is None:
            return "–"
        markup = f"{Decimal(offered.markup):+} %" if offered.markup else None
        return " ".join(filter(None, (offered.unit, markup)))

    table = _table(title, ["Item", "Text"], ["Quantity", *map(name, result.offers)])
    for item in result.items:
        quantity = f"{item.quantity or ''} {item.unit or ''}"
        table.add_row(
            item.full_number, item.outline, quantity, *map(price, item.prices)
        )
    bids = [it.total_net for it in result.offers if it.kind != "cost estimate"]
    if any(bids):  # the bids for a time contract have no quantities, so no totals
        lowest = min(filter(None, bids))
        totals = (
            f"[bold green]{euro(it.total_net)}[/]"
            if it.total_net == lowest
            else euro(it.total_net)
            for it in result.offers
        )
        table.add_section()
        table.add_row("", "[bold]Net total", "", *totals)
    console.print(table)


def costs(stages: Mapping[str, Mapping[str, Decimal]], budget: Decimal) -> None:
    """The net costs at each stage by cost group, and with VAT as bars next to the budget."""
    table = _table("Net costs by cost group", ["DIN 276"], stages)
    for group in sorted({group for it in stages.values() for group in it}):
        cells = (euro(it.get(group)) for it in stages.values())
        table.add_row(f"{group} {GROUPS[group]}", *cells)
    table.add_section()
    table.add_row("[bold]Total", *(euro(sum(it.values())) for it in stages.values()))
    console.print(table)

    factor = 1 + Decimal(VAT) / 100
    gross = {name: sum(it.values()) * factor for name, it in stages.items()}
    scale = 50 / max(*gross.values(), budget)
    bars = Table.grid(padding=(0, 2))
    for name, amount in (gross | {"Budget": budget}).items():
        colour = "blue" if name == "Budget" else "green" if amount <= budget else "red"
        bar = "█" * round(amount * scale)
        bars.add_row(name, STAGES.get(name), f"[{colour}]{bar}[/]", euro(amount))
    console.print(Panel.fit(bars, title="Costs with VAT", title_align="left"))


def calculation(title: str, document: gaeb.Document) -> None:
    """How each unit price comes about."""
    kinds = {it.key: it for it in document.bill_of_quantities.cost_types}
    table = _table(
        title,
        ["Item", "Text", "Cost type"],
        ["Quantity", "Per unit", "Output", "Costs", "Markup", "In the price"],
    )
    for item in gaeb.find_all(document, gaeb.Item):
        cells = (item.full_number, str(item.description.outline))
        for approach in item.cost_approaches:
            kind = kinds[approach.cost_type]
            table.add_row(
                *cells,
                str(kind.description),
                f"{Decimal(approach.quantity):f} {kind.unit or ''}",
                euro(approach.cost_per_unit),
                approach.output,
                euro(approach.value),
                f"{kind.markup} %",
                euro(Decimal(approach.value) * (1 + Decimal(kind.markup) / 100)),
            )
            cells = ("", "")
    console.print(table)


def quantities(title: str, document: gaeb.Document) -> None:
    """The planned or measured quantities, and how they were calculated."""
    table = _table(title, ["Item", "Formula"], ["Quantity"])
    for item in gaeb.find_all(document, gaeb.Item):
        determination = item.quantity_determination
        formulas = (_formula(line.takeoff) for line in determination.lines)
        table.add_row(item.full_number, "\n".join(formulas), determination.quantity)
    console.print(table)


def _formula(takeoff: str) -> str:
    """The remark or the formula of a row. `measuring.row` explains the columns."""
    if takeoff[12] == "*":
        return f"[dim]{takeoff[13:].strip()}[/]"
    return takeoff[31:69].rstrip(" =")


def invoice(document: gaeb.Document) -> None:
    """The billed items, and how the invoice comes to its total."""
    table = _table(
        "Billed",
        ["Item", "Text", "Change order"],
        ["Quantity", "Unit price", "Discount", "Total"],
    )
    for item in gaeb.find_all(document, gaeb.Item):
        if item.total:
            mark = item.change_order
            discount = item.price.discount_percent
            table.add_row(
                item.full_number,
                str(item.description.outline),
                f"No. {mark.number}: {mark.status}" if mark else "",
                f"{item.billed_quantity} {item.unit}",
                item.price.unit,
                f"{Decimal(discount):.2f} %" if discount else "",
                euro(item.total),
            )
    for item in gaeb.find_all(document, gaeb.MarkupItem):
        text = str(item.description.outline)
        markup = f"{item.markup} %"
        table.add_row(item.full_number, text, "", markup, "", "", euro(item.total))
    console.print(table)
    shares(document.invoice)


def shares(invoice: gaeb.Invoice) -> None:
    """How an invoice comes to its total."""
    table = _table(f"Invoice {invoice.number}", ["Share"], ["Amount"])
    for share in invoice.shares:
        sign = "-" if share.counterclaim == "Yes" else ""
        table.add_row(share.name, sign + euro(share.amount))
    table.add_section()
    table.add_row("[bold]To be paid", f"[bold]{euro(invoice.total_gross)}")
    for terms in invoice.cash_discounts:
        reduced = Decimal(invoice.total_gross) * (1 - Decimal(terms.percent) / 100)
        text = f"Within {terms.days} days, less {terms.percent} %"
        table.add_row(text, euro(reduced))
    console.print(table)


def folders(files: Iterable[Path]) -> None:
    """The kinds of documents that each party has, by the job."""
    phases = defaultdict(list)
    for file in sorted(files):
        *_, party, job, _ = file.parts
        phases[party, job].append(file.suffix[2:])
    table = _table("Each party has its own files", ["Party", "Job", "Files"])
    shown = ""
    for (party, job), numbers in phases.items():
        if party != shown:
            table.add_section()
        table.add_row(party if party != shown else "", job, " ".join(numbers))
        shown = party
    console.print(table)


def _table(title: str, texts: Iterable[str], numbers: Iterable[str] = ()) -> Table:
    """An empty table with columns for texts, and right-aligned ones for numbers."""
    table = Table(title=title, title_justify="left")
    for name in texts:
        table.add_column(name)
    for name in numbers:
        table.add_column(name, justify="right")
    return table
