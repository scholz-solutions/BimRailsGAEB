"""A file comes from a partner or goes to one. README.md explains each test."""

import re

import pytest
from bimrails_gaeb import Version, read_str, write_string
from gaeb_amounts import check_amounts
from gaeb_documents import documents
from gaeb_schemas import CASES, Edition, Schemas, each_version_and_phase
from gaeb_steps import without_empty_award
from gaeb_xml import as_other, canonical, expected, without_amounts
from hypothesis import given, note
from hypothesis import strategies as st
from lxml import etree


@each_version_and_phase
@given(data=st.data())
def test_nothing_in_a_file_is_lost(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    schema = schemas.load(edition, phase)
    source = data.draw(documents(schema.root, edition.header(phase)))
    # Programs write a file with or without line breaks and an XML declaration.
    xml = etree.tostring(
        source,
        encoding="unicode",
        pretty_print=data.draw(st.booleans()),
        doctype=data.draw(st.sampled_from([None, '<?xml version="1.0"?>'])),
    )
    note(xml)
    document = read_str(xml)
    written = write_string(document)
    assert written == canonical(etree.fromstring(written))
    assert without_amounts(written) == expected(source)
    check_amounts(etree.fromstring(written))

    # Another version and phase may not allow all of the content.
    other, other_phase = data.draw(st.sampled_from(CASES))
    document = document.__replace__(
        version=getattr(Version, other.name), phase=other_phase
    )
    document = without_empty_award(document, other_phase)
    written = write_string(document)
    assert read_str(written) == document

    # If its schema allows the content, the file has to be exact.
    wanted = as_other(source, (edition, phase), (other, other_phase))
    if schemas.load(other, other_phase).problem(canonical(wanted)) is None:
        assert without_amounts(written) == expected(wanted)


@given(data=st.data())
def test_a_truncated_file_is_noticed(schemas: Schemas, data: st.DataObject):
    edition, phase = data.draw(st.sampled_from(CASES))
    schema = schemas.load(edition, phase)
    xml = canonical(data.draw(documents(schema.root, edition.header(phase))))
    truncated = xml[: data.draw(st.integers(0, len(xml) - 1))]
    note(truncated)

    with pytest.raises(ValueError, match="^(XML error|missing|invalid value): "):
        read_str(truncated)


@given(data=st.data())
def test_small_errors_in_the_xml_are_accepted(schemas: Schemas, data: st.DataObject):
    edition, phase = data.draw(st.sampled_from(CASES))
    schema = schemas.load(edition, phase)
    xml = canonical(data.draw(documents(schema.root, edition.header(phase))))
    # A `&` that nothing follows but text cannot be the start of a reference.
    damaged = re.sub(r"&amp;(?=[^&;<>\"]*[<\"])", "&", xml)
    ends = [match.start() for match in re.finditer("</", damaged)]
    errors = st.sampled_from(["\x0b", "&#x1F;", "<!-- a -- b -->"])
    for end in sorted(data.draw(st.sets(st.sampled_from(ends))), reverse=True):
        damaged = damaged[:end] + data.draw(errors) + damaged[end:]
    damaged += data.draw(st.sampled_from(["", "\0", "text"]))
    note(damaged)
    assert read_str(damaged) == read_str(xml)
