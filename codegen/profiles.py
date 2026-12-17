"""Phase identities of the official entry schemas."""

from collections.abc import Iterator
from functools import cache
from pathlib import Path
from typing import NamedTuple
from xml.etree import ElementTree as ET


class Entry(NamedTuple):
    """One phase of an official entry schema."""

    xsd: Path
    version: str
    phase: str
    namespace: str
    family: str


SCHEMAS = Path(__file__).with_name("schemas.tsv")


def published(files: Path, pattern: str, listing: Path = SCHEMAS) -> Iterator[Path]:
    """Files matching pattern in the archives of a source list."""
    for record in listing.read_text().splitlines():
        archive = Path(record.split("\t", 1)[0])
        if archive.suffix == ".zip":
            yield from (files / archive.stem).glob(pattern)


@cache
def entries(files: Path) -> tuple[Entry, ...]:
    return tuple(_entries(files))


def _entries(files: Path) -> Iterator[Entry]:
    for path in sorted(published(files, "GAEB*xsd")):
        root = ET.parse(path).getroot()
        entry = root.find('./{*}element[@name="GAEB"]')
        if entry is None:
            continue
        ns = root.attrib["targetNamespace"]
        if ns.endswith(("/200407", "/200706")):
            version = "3.1"
            phases = [
                e.attrib["value"]
                for e in root.findall('.//{*}element[@name="DP"]//{*}enumeration')
            ]
        else:
            version = ns.rsplit("/", 1)[1]
            phases = [path.name.split("_")[3]]
        if entry.attrib["type"] == "tgGAEB_Cost":
            family = "ElementalCosting"
        else:
            (family,) = (
                e.attrib["name"]
                for e in root.findall(
                    f'.//{{*}}complexType[@name="{entry.attrib["type"]}"]//{{*}}element[@name]'
                )
                if e.attrib["name"] not in {"GAEBInfo", "PrjInfo", "AddText"}
            )
        for phase in phases:
            yield Entry(path, version, phase, ns, family)
