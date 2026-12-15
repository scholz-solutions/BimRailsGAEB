"""Select the publisher's XSD independently from file extension and XML header."""

from lxml import etree as ET
from profiles import entries, published


def edition(path):
    # GAEB 2007-06 is the only distribution without a date in the filename.
    return path.stem[-7:] if path.stem[-3] == "-" else "2007-06"


def select(files, version, phase, release=None):
    candidates = (r for r in entries(files) if r[1:3] == (version, phase))
    if release:
        candidates = (r for r in candidates if edition(r[0]) == release)
    # The dedicated X84 supersedes the general Award root in the same edition.
    return max(
        candidates, key=lambda r: (edition(r[0]), "_84" in r[0].name), default=None
    )


def foreign(files):
    for doc in sorted(published(files, "*.[Xx][0-9][0-9]*")):
        if doc.name.startswith("._"):
            continue
        tree = ET.parse(doc, ET.XMLParser(no_network=True, resolve_entities=False))
        phase = doc.suffix[2:]
        version = tree.findtext("{*}GAEBInfo/{*}Version")
        release = tree.findtext("{*}GAEBInfo/{*}VersDate")
        row = select(files, version, phase, release)
        assert row, doc
        xsd, _, _, ns, family = row
        assert ET.QName(tree.getroot()).namespace == ns, doc
        yield xsd, doc, version, phase, family, tree
