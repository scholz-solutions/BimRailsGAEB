"""The renovation of a family house, told by the files that the parties send."""

import shutil
from decimal import Decimal
from pathlib import Path

import award
import construction
import costs
import display
import operation
import planning
import tendering
from project import PHASES, Exchange

OUTPUT = Path(__file__).parent / "output"

# The net costs of each stage, and what Max pays for the first service. They were
# calculated from the quantities and prices without the library.
EXPECTED = {
    "Rough estimate": "97530.00",
    "Cost calculation": "95876.64",
    "Priced bill": "98384.63",
    "Contracts": "91690.30",
    "Final costs": "93295.88",
    "Service": "409.69",
}


def check(exchange: Exchange, amounts: dict[str, Decimal]) -> None:
    """Stops with an error if an amount is wrong or a kind of document is missing."""
    wrong = [
        f"{name}: {amounts[name]} instead of {expected}"
        for name, expected in EXPECTED.items()
        if amounts[name] != Decimal(expected)
    ]
    sent = {document.kind for document in exchange.sent}
    wrong += [f"{kind}: not used" for kind in PHASES if kind not in sent]
    if wrong:
        raise RuntimeError("\n".join(wrong))


def main() -> None:
    """Tells the story from the first estimate to the first service."""
    shutil.rmtree(OUTPUT, ignore_errors=True)
    OUTPUT.mkdir()
    exchange = Exchange(OUTPUT)
    display.cover(
        display.OLD_HOUSE,
        "The house of Max Mustermann, built in 1974",
        f"Loses heat everywhere. Budget: {display.euro(costs.BUDGET)}",
        "yellow",
    )
    stages = planning.plan(exchange)
    library, packages = tendering.prepare(exchange, stages)
    contracts, tiles = award.award(exchange, packages, stages)
    final = construction.build(exchange, contracts, tiles, stages)
    service = operation.operate(exchange, library, final)

    amounts = {stage: sum(groups.values()) for stage, groups in stages.items()}
    check(exchange, amounts | {"Service": Decimal(service.invoice.total_gross)})
    display.phases(exchange.sent, PHASES)
    display.cover(
        display.NEW_HOUSE,
        "The same house with roof, windows, facade and ventilation, 2028",
        f"{len(exchange.sent)} files in {OUTPUT.name}/, all complete, all amounts right",
        "green",
    )


if __name__ == "__main__":
    main()
