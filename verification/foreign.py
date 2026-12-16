"""Select the publisher's XSD independently from file extension and XML header."""

from collections.abc import Iterator
from pathlib import Path
from typing import NamedTuple

from lxml import etree as ET
from profiles import Entry, entries, published


class Original(NamedTuple):
    """A publisher file with the entry schema selected from its header."""

    xsd: Path
    path: Path
    version: str
    phase: str
    family: str
    tree: ET._ElementTree


def edition(path: Path) -> str:
    # GAEB 2007-06 is the only distribution without a date in the filename.
    return path.stem[-7:] if path.stem[-3] == "-" else "2007-06"


def select(
    files: Path, version: str, phase: str, release: str | None = None
) -> Entry | None:
    candidates = (r for r in entries(files) if (r.version, r.phase) == (version, phase))
    if release:
        candidates = (r for r in candidates if edition(r.xsd) == release)
    # The dedicated X84 supersedes the general Award root in the same edition.
    return max(
        candidates, key=lambda r: (edition(r.xsd), "_84" in r.xsd.name), default=None
    )


def foreign(files: Path) -> Iterator[Original]:
    samples = Path(__file__).with_name("samples.tsv")
    for doc in sorted(published(files, "*.[Xx][0-9][0-9]*", samples)):
        if doc.name.startswith("._"):
            continue
        tree = ET.parse(doc, ET.XMLParser(no_network=True, resolve_entities=False))
        phase = doc.suffix[2:]
        version = tree.findtext("{*}GAEBInfo/{*}Version")
        release = tree.findtext("{*}GAEBInfo/{*}VersDate")
        assert version is not None, doc
        row = select(files, version, phase, release)
        assert row, doc
        assert ET.QName(tree.getroot()).namespace == row.namespace, doc
        yield Original(row.xsd, doc, version, phase, row.family, tree)
