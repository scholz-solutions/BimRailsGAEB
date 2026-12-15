"""Select the publisher's XSD independently from file extension and XML header."""

from lxml import etree as ET
from profiles import entries, published


def foreign(files):
    catalog = list(entries(files))
    for doc in sorted(published(files, "*.[Xx][0-9][0-9]*")):
        if doc.name.startswith("._"):
            continue
        tree = ET.parse(doc, ET.XMLParser(no_network=True, resolve_entities=False))
        phase = doc.suffix[2:]
        version = tree.findtext("{*}GAEBInfo/{*}Version")
        release = tree.findtext("{*}GAEBInfo/{*}VersDate")
        candidates = [r for r in catalog if r[1:3] == (version, phase)]
        # 2007-06 has undated file names. The dedicated X84 supersedes the general Award root.
        if len(candidates) > 1:
            dated = [r for r in candidates if release in r[0].name]
            candidates = dated or [r for r in candidates if "2009-12" not in r[0].name]
        xsd, _, _, ns, family = max(candidates, key=lambda r: "_84" in r[0].name)
        assert ET.QName(tree.getroot()).namespace == ns, doc
        yield xsd, doc, version, phase, family, tree
