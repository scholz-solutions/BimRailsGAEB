"""A file comes from a partner or goes to one. README.md explains each test."""

import re

import pytest
from bimrails_gaeb import Error, from_xml, to_xml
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
    # Programs write a file with or without line breaks and in several encodings.
    encoding = data.draw(st.sampled_from(["utf-8", "utf-16", "windows-1252"]))
    xml = etree.tostring(
        source,
        encoding="unicode",
        pretty_print=data.draw(st.booleans()),
        doctype=f'<?xml version="1.0" encoding="{encoding}"?>',
    )
    if data.draw(st.booleans()):
        # lxml would drop the tag characters (U+E0000 to U+E007F) here.
        xml = xml.encode(encoding, "xmlcharrefreplace")
    note(xml)
    document = from_xml(xml)
    written = to_xml(document)
    assert written == canonical(etree.fromstring(written))
    assert without_amounts(written) == expected(source)
    check_amounts(etree.fromstring(written))

    # Another version and phase may not allow all of the content.
    other, other_phase = data.draw(st.sampled_from(CASES))
    document = document.__replace__(version=other.name, phase=other_phase)
    document = without_empty_award(document, other_phase)
    written = to_xml(document)
    assert from_xml(written) == document

    # If its schema allows the content, the file has to be exact.
    wanted = as_other(source, (edition, phase), (other, other_phase))
    if schemas.load(other, other_phase).problem(canonical(wanted)) is None:
        assert without_amounts(written) == expected(wanted)


@given(data=st.data())
def test_a_damaged_file_does_no_harm(schemas: Schemas, data: st.DataObject):
    edition, phase = data.draw(st.sampled_from(CASES))
    schema = schemas.load(edition, phase)
    xml = canonical(data.draw(documents(schema.root, edition.header(phase)))).decode()
    start = data.draw(st.integers(0, len(xml) - 1))
    with pytest.raises(Error, match=": "):
        from_xml(xml[:start])

    end = start + data.draw(st.integers(0, 20))
    new = data.draw(st.sampled_from(["", "<", ">", "&", '"', "9" * 40]))
    damaged = xml[:start] + new + xml[end:]
    note(damaged)
    try:
        document = from_xml(damaged)
    except Error:
        return
    assert from_xml(to_xml(document)) == document


@given(data=st.data())
def test_small_errors_in_the_xml_are_accepted(schemas: Schemas, data: st.DataObject):
    edition, phase = data.draw(st.sampled_from(CASES))
    schema = schemas.load(edition, phase)
    xml = canonical(data.draw(documents(schema.root, edition.header(phase)))).decode()
    # Without a `;` before the next tag or quote, a `&` cannot start a reference.
    damaged = re.sub(r"&amp;(?=[^&;<>\"]*[<\"])", "&", xml)
    ends = [match.start() for match in re.finditer("</", damaged)]
    unknown = ["<Vendor>1</Vendor>", '<v:x xmlns:v="urn:v">a</v:x>']
    errors = st.sampled_from(["\x0b", "&#x1F;", "<!-- a -- b -->", *unknown])
    for end in sorted(data.draw(st.sets(st.sampled_from(ends))), reverse=True):
        damaged = damaged[:end] + data.draw(errors) + damaged[end:]
    damaged += data.draw(st.sampled_from(["", "\0", "text"]))
    note(damaged)
    assert from_xml(damaged) == from_xml(xml)
