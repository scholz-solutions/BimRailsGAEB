"""Independent prices, percentage discounts and fixed deductions via gaebboss-core."""

import re
import subprocess
from decimal import Decimal
from pathlib import Path


def amounts(rows):
    cargo = Path(__file__).with_name("ava") / "Cargo.toml"
    table = "".join("\t".join(row) + "\n" for row in rows)
    run = subprocess.run(
        [
            "cargo",
            "run",
            "--quiet",
            "--locked",
            "--manifest-path",
            cargo,
            "--",
            ".",
            "amounts",
        ],
        check=True,
        input=table,
        encoding="utf-8",
        stdout=subprocess.PIPE,
    )
    return dict(zip(rows, map(Decimal, run.stdout.splitlines()), strict=True))


DECIMAL = re.compile(r"[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)")


def results(rules, code):
    inputs = sorted(
        {
            pair[0]
            for entries in rules.values()
            for pair in entries
            if isinstance(pair, tuple)
        }
    )
    expected = amounts(inputs)

    def errors(entries):
        for entry in entries:
            if isinstance(entry, str):
                yield entry
            elif expected[entry[0]] != entry[1]:
                yield code

    return {path: list(errors(entries)) for path, entries in rules.items()}
