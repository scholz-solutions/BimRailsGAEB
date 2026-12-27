"""The integration test: are the amounts right, and is every kind of document there?"""

from decimal import Decimal

from parties import architect_linden, client_max
from shared.folders import OUTPUT, PHASES

# Calculated without the library: the net costs of each stage, and what Max pays for the
# first service.
EXPECTED = {
    "Rough estimate": "97530.00",
    "Cost calculation": "95846.96",
    "Priced bill": "98384.63",
    "Contracts": "91690.30",
    "Final costs": "93295.88",
    "First service": "409.69",
}


def check() -> None:
    """Stops with an error if something is wrong."""
    stages = architect_linden.costs_at_each_stage()
    amounts = {stage: sum(groups.values()) for stage, groups in stages.items()}
    service = client_max.SERVICE.last("invoice").invoice
    amounts["First service"] = Decimal(service.total_gross)
    errors = [
        f"{name}: {amounts[name]} instead of {expected}"
        for name, expected in EXPECTED.items()
        if amounts[name] != Decimal(expected)
    ]
    errors += [
        f"{kind}: not used"
        for kind, phase in PHASES.items()
        if not any(OUTPUT.glob(f"*/*/*.x{phase}"))
    ]
    if errors:
        raise RuntimeError("\n".join(errors))
