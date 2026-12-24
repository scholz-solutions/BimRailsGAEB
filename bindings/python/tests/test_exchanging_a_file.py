"""A file comes from a partner or goes to one. README.md explains each test."""

import bimrails_gaeb
import pytest
from gaeb_documents import documents
from gaeb_schemas import CASES, Edition, Schemas, each_version_and_phase
from gaeb_xml import as_other, canonical, expected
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
    # The root tag stays intact, because libxml2 is stricter with namespaces than XML.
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


@each_version_and_phase
@given(data=st.data())
def test_everything_in_a_document_is_in_the_file(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    # Content from any version and phase; the target may not allow all of it.
    own_edition, own_phase = data.draw(st.sampled_from(CASES))
    own = schemas.load(own_edition, own_phase)
    source = data.draw(documents(own.root, own_edition.header(own_phase)))
    document = bimrails_gaeb.read_str(canonical(source)).__replace__(
        version=getattr(bimrails_gaeb.Version, edition.name), phase=phase
    )
    written = bimrails_gaeb.write_string(document)
    assert bimrails_gaeb.read_str(written) == document

    # If the schema of the target allows the content, the file has to be exact.
    wanted = as_other(source, (own_edition, own_phase), (edition, phase))
    if schemas.load(edition, phase).problem(canonical(wanted)) is None:
        assert written == expected(wanted)
