"""A file comes from a partner or goes to one. README.md explains each test."""

import re
from collections.abc import Iterable

import pytest
from bimrails_gaeb import (
    Category,
    Description,
    Error,
    Item,
    MarkupItem,
    MaterialItem,
    find_all,
    from_xml,
    to_xml,
)
from gaeb_amounts import amounts, check_amounts
from gaeb_documents import documents
from gaeb_schemas import CASES, XML_SPACE, Edition, Schemas, each_version_and_phase
from gaeb_steps import without_empty_award
from gaeb_xml import as_other, canonical, expected, readable, without_amounts
from hypothesis import assume, given, note
from hypothesis import strategies as st
from lxml import etree

NUMBERED = (Category, Item, MarkupItem, MaterialItem)


def _full_numbers(file: etree._Element) -> dict[str, str]:
    """The ordinal numbers of the categories and items, by identifier."""
    numbers = {}
    for node in file.iterfind(".//{*}BoQBody//{*}*[@RNoPart]"):
        above = [*node.iterancestors("{*}BoQCtgy")]
        parts = [it.get("RNoPart", "") for it in [*reversed(above), node]]
        parts += filter(None, [node.get("RNoIndex")])
        id = node.get("ID", "").strip(XML_SPACE)
        numbers[id] = ".".join(part.strip(XML_SPACE) for part in parts)
    return numbers


def _lines(texts: Iterable[str]) -> list[list[list[list[str]]]]:
    """The words in each cell of each line of the texts, in any order of the texts."""
    lines = [
        [it.split("\t") for it in text.split("\n") if it.strip()] for text in texts
    ]
    return sorted(
        [[cell.split() for cell in line] for line in it] for it in lines if it
    )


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
        # A few letters in windows-1252 can also be UTF-8, which the library tries first.
        is_other = xml.isascii() or "\ufffd" in xml.decode("utf-8", "replace")
        assume(encoding != "windows-1252" or is_other)
    note(xml)
    document = from_xml(xml)
    written = to_xml(document)
    assert written == canonical(etree.fromstring(written))
    assert without_amounts(written) == expected(source)
    if phase == "84":
        # The amounts of a bid cannot be calculated from the file.
        assert amounts(source) <= amounts(etree.fromstring(written))
    else:
        check_amounts(etree.fromstring(written))
    entries = [it for kind in NUMBERED for it in find_all(document, kind)]
    numbers = {it.id: it.full_number for it in entries if it.full_number}
    assert numbers == _full_numbers(source)
    descriptions = find_all(document, Description)
    texts = [text for it in descriptions for text in (it.detail, it.outline) if text]
    shown = map(readable, source.iter("{*}DetailTxt", "{*}OutlTxt"))
    assert _lines(map(str, texts)) == _lines(shown)

    # Another version and phase may not allow all of the content.
    other, other_phase = data.draw(st.sampled_from(CASES))
    document = document.__replace__(version=other.name, phase=other_phase)
    document = without_empty_award(document, other_phase)
    written = to_xml(document)
    if other_phase == "84":
        # The file of a bid contains only what its schema allows.
        assert to_xml(from_xml(written)) == written
    elif phase == "84":
        # Its amounts stay only in a bid.
        assert without_amounts(to_xml(from_xml(written))) == without_amounts(written)
    else:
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
