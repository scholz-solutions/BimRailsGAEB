"""Round trip of generated documents: canonical XML in, the same XML out."""

import re
from functools import lru_cache
from pathlib import Path

import bimrails_gaeb
import pytest
import xmlschema
from gaeb_documents import documents
from gaeb_schemas import EDITIONS, Edition, schema_path
from hypothesis import HealthCheck, given, note, settings
from hypothesis import strategies as st
from lxml import etree
from xmlschema.validators import XsdElement

CASES = [
    pytest.param(edition, phase, id=f"{edition.version}-{edition.date}-X{phase}")
    for edition in EDITIONS
    for phase in edition.phases.split()
]

# Text and attributes the library keeps unchanged; it trims all others.
# `MastAgrLbl` is plain text in version 3.1 and formatted text since 3.2.
RAW_TEXT = {"span", "Image", "image", "Style", "MastAgrLbl"}
RAW_ATTRIBUTES = {("QTakeoff", "Row")}
XML_SPACE = " \t\r\n"


def canonical(document: etree._Element) -> str:
    """Canonical XML 1.0 by libxml2, independent of the library."""
    return etree.tostring(document, method="c14n").decode()


def expected(document: etree._Element) -> str:
    """The XML the library has to write for a document.

    This is Canonical XML 1.0 apart from the deviations listed in the
    documentation of `bimrails_gaeb::write_string`. They are exact: when one
    of them disappears, the test fails until it is removed here too.
    """
    document = etree.fromstring(canonical(document))
    for node in document.iter():
        name = etree.QName(node).localname
        text = node.text or ""
        if name not in RAW_TEXT:
            node.text = text.strip()
        elif name != "MastAgrLbl" and not text.strip(XML_SPACE):
            # quick-xml issue 896
            node.text = ""
        for key, value in node.items():
            if (name, key) not in RAW_ATTRIBUTES:
                node.set(key, value.strip())
    # quick-xml escapes `>` in attributes and writes decimal character
    # references. In canonical XML a bare `>` is in an attribute or ends a tag.
    xml = re.sub(r'="[^"<]*"', lambda m: m[0].replace(">", "&gt;"), canonical(document))
    for hexadecimal, decimal in {"9": "9", "A": "10", "D": "13"}.items():
        xml = xml.replace(f"&#x{hexadecimal};", f"&#{decimal};")
    return xml


@lru_cache(maxsize=1)
def load(path: Path) -> tuple[XsdElement, etree.XMLSchema]:
    """The root element of a schema, and a validator independent of it."""
    # The schemas of version 3.4 have restrictions that are not quite valid.
    schema = xmlschema.XMLSchema10(path, validation="lax")
    return schema.elements["GAEB"], etree.XMLSchema(etree.parse(path))


@pytest.fixture(scope="session")
def cache(pytestconfig: pytest.Config) -> Path:
    return pytestconfig.cache.mkdir("gaeb-schemas")


@pytest.mark.parametrize(("edition", "phase"), CASES)
@settings(deadline=None, suppress_health_check=[HealthCheck.too_slow])
@given(data=st.data())
def test_canonical_xml_round_trip(
    cache: Path, edition: Edition, phase: str, data: st.DataObject
):
    root, validator = load(schema_path(edition, phase, cache))
    fixed = {"Version": edition.version, "VersDate": edition.date, "DP": phase}
    document = data.draw(documents(root, fixed))
    xml = canonical(document)
    note(xml)
    validator.assertValid(etree.fromstring(xml))

    written = bimrails_gaeb.write_string(bimrails_gaeb.read_str(xml))

    assert written == expected(document)
