"""A file comes from a business partner. README.md says what each test is for."""

import bimrails_gaeb
import pytest
from gaeb_documents import documents
from gaeb_schemas import Edition, Schemas, each_version_and_phase
from gaeb_xml import canonical, expected
from hypothesis import given, note
from hypothesis import strategies as st
from lxml import etree


@each_version_and_phase
@given(data=st.data())
def test_nothing_in_the_file_is_lost(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    schema = schemas.load(edition, phase)
    document = data.draw(documents(schema.root, edition.header(phase)))
    # Programs write a file with or without line breaks and an XML declaration.
    xml = etree.tostring(
        document,
        encoding="unicode",
        pretty_print=data.draw(st.booleans()),
        doctype=data.draw(st.sampled_from([None, '<?xml version="1.0"?>'])),
    )
    note(xml)

    assert bimrails_gaeb.write_string(bimrails_gaeb.read_str(xml)) == expected(document)


@each_version_and_phase
@given(data=st.data())
def test_a_broken_file_is_noticed(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    schema = schemas.load(edition, phase)
    xml = canonical(data.draw(documents(schema.root, edition.header(phase))))
    # The root tag stays, because libxml2 is stricter with namespaces than XML.
    position = st.integers(xml.index(">") + 1, len(xml))
    start, end = sorted([data.draw(position), data.draw(position)])
    added = data.draw(st.text(st.sampled_from("<>/&;!-[]=\"'aB1 \x01"), max_size=5))
    damaged = xml[:start] + added + xml[end:]
    note(damaged)

    try:
        etree.fromstring(damaged)
    except etree.XMLSyntaxError:
        with pytest.raises(ValueError, match="^(XML error|missing|invalid value): "):
            bimrails_gaeb.read_str(damaged)
