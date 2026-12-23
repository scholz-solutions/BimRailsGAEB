"""Round trip of generated documents: canonical XML in, the same XML out."""

import inspect
import operator
from functools import lru_cache
from pathlib import Path
from typing import Any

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

# Text and attributes that `read_str` keeps unchanged; it drops the white space
# around all others.
RAW_TEXT = {"span", "Image", "image", "Style"}
RAW_ATTRIBUTES = {("QTakeoff", "Row")}
XML_SPACE = " \t\r\n"


def canonical(document: etree._Element) -> str:
    """Canonical XML 1.0 by libxml2, independent of the library."""
    return etree.tostring(document, method="c14n").decode()


def expected(document: etree._Element) -> str:
    """The XML the library has to write for a document.

    This is Canonical XML 1.0 without the white space that the documentation of
    `bimrails_gaeb::read_str` says is dropped.
    """
    document = etree.fromstring(canonical(document))
    for node in document.iter():
        name = etree.QName(node).localname
        if name not in RAW_TEXT:
            node.text = (node.text or "").strip(XML_SPACE)
        for key, value in node.items():
            if (name, key) not in RAW_ATTRIBUTES:
                node.set(key, value.strip(XML_SPACE))
    return canonical(document)


def rebuilt(value: Any) -> Any:
    """A copy made in Python from all fields, as a program would make it."""
    cls = type(value)
    if isinstance(value, tuple | list):
        return [rebuilt(entry) for entry in value]
    if cls.__module__ != "bimrails_gaeb" or cls is bimrails_gaeb.Version:
        return value
    # Fails if the package does not export the class.
    cls = operator.attrgetter(cls.__qualname__)(bimrails_gaeb)
    if hasattr(cls, "__match_args__"):  # variant of an enum
        return cls(*(rebuilt(content) for content in value))
    fields = [
        n for n, member in vars(cls).items() if inspect.isgetsetdescriptor(member)
    ]
    return cls(**{name: rebuilt(getattr(value, name)) for name in fields})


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

    read = bimrails_gaeb.read_str(xml)
    copy = rebuilt(read)

    assert copy == read
    assert bimrails_gaeb.write_string(copy) == expected(document)
