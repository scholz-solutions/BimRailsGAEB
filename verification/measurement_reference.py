# /// script
# dependencies = ["duckdb==1.4.4"]
# ///
"""Regenerate measurements.tsv from a fetched corpus with pdftotext -layout."""

import re
import subprocess
import sys
from pathlib import Path
from xml.etree import ElementTree as ET

import duckdb


def published(path, expected):
    raw = subprocess.check_output(
        ["pdftotext", "-layout", path, "-"], text=True, encoding="utf-8"
    )
    values = {}
    for line in raw.splitlines():
        words = line.split()
        if line.strip().startswith("Summe Position "):
            key = words[2]
        elif re.match(r"^\d{4}[A-Z]\d\s", line) and len(line.rstrip()) > 98:
            key = words[0]
        else:
            continue
        values[key] = words[-1].strip("()").replace(".", "").replace(",", ".")
    assert sum("." in k for k in values) == 14 and len(values) == expected + 14
    return values


def evaluate(expression):
    assert re.fullmatch(r"[.0-9()*+-]+(?:/2)?", expression)
    # Keep the half-area expressions in DECIMAL arithmetic.
    sql = expression.replace("/2", "*0.5")
    return duckdb.sql(f"SELECT {sql}, round({sql}, 3)").fetchone()


def sortsys(path):
    values = {}
    for item in ET.parse(path).findall(".//{*}Item"):
        amounts = []
        for node in item.findall(".//{*}QTakeoff"):
            row = node.get("Row")
            assert row[23:31] == "  100091"
            result, rounded = evaluate(row[31:69].strip().removesuffix("="))
            amounts.append(result)
            values[row[69:75]] = rounded
        total = duckdb.sql(
            "SELECT round(sum(v),3) FROM (VALUES "
            + ",".join(f"({v})" for v in amounts)
            + ") AS t(v)"
        ).fetchone()[0]
        values["01." + item.get("RNoPart")] = total
    return values


def generate(root):
    base = published(root / "downloads/55.pdf", 49)
    printed = published(root / "downloads/56.pdf", 52)
    changes = {k: v for k, v in printed.items() if base.get(k) != v}
    assert set(changes) == {
        "001.002.0010",
        "001.002.0030",
        "0003D0",
        "0004O5",
        "0004P0",
    }
    # 54 §2.6 specifies 999, unlike the published example 56.
    extra, _ = evaluate("999*155.000*99.000")
    criteria = {
        "0004O5": extra,
        "001.002.0030": evaluate(f"{base['001.002.0030']}+{extra}")[1],
    }
    for source, values in (
        ("55", base),
        ("56", changes),
        ("54", criteria),
        ("sortsys", sortsys(root / "files/sortsys/sortsys.x31")),
    ):
        for key, value in values.items():
            print(
                source,
                key,
                f"{value:.3f}" if not isinstance(value, str) else value,
                sep="\t",
            )


generate(Path(sys.argv[1]))
