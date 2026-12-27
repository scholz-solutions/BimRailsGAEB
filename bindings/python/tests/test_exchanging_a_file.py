"""A file comes from a partner or goes to one. README.md explains each test."""

import re
from collections.abc import Iterable

import pytest
from bimrails_gaeb import (
    Category,
    Description,
    Document,
    Error,
    Item,
    MarkupItem,
    find_all,
)
from gaeb_amounts import check_amounts, with_quantities
from gaeb_documents import documents
from gaeb_schemas import CASES, Edition, Schemas, each_version_and_phase
from gaeb_steps import in_phase, without_empty_award
from gaeb_xml import (
    as_other,
    canonical,
    expected,
    full_numbers,
    readable,
    without_amounts,
)
from hypothesis import assume, given, note
from hypothesis import strategies as st
from lxml import etree

NUMBERED = (Category, Item, MarkupItem)

# What no XML parser accepts inside of an element.
WRONG_XML = [
    "&unknown;",
    "&#0;",
    '<a b="1" b="2"/>',
    '<a b="1 & 2"/>',
    "<a b=1/>",
    "</a>",
]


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
    source = data.draw(documents(schemas, edition, phase))
    # Programs write a file with or without line breaks and in several encodings.
    encoding = data.draw(st.sampled_from(["utf-8", "utf-16", "windows-1252"]))
    text = etree.tostring(
        source,
        encoding="unicode",
        pretty_print=data.draw(st.booleans()),
        doctype=f'<?xml version="1.0" encoding="{encoding}"?>',
    )
    # lxml would drop the tag characters (U+E0000 to U+E007F) here.
    xml = text.encode(encoding, "xmlcharrefreplace")
    # A few letters in windows-1252 can also be UTF-8, which the library tries first.
    is_other = xml.isascii() or "\ufffd" in xml.decode("utf-8", "replace")
    assume(encoding != "windows-1252" or is_other)
    note(xml)
    document = Document.from_xml(xml)
    written = document.to_xml()
    assert written == canonical(etree.fromstring(written))
    source = with_quantities(source)
    assert without_amounts(written) == expected(source)
    check_amounts(etree.fromstring(written))
    entries = [it for kind in NUMBERED for it in find_all(document, kind)]
    numbers = {it.id: it.full_number for it in entries if it.full_number}
    assert numbers == full_numbers(source)
    descriptions = find_all(document, Description)
    texts = [text for it in descriptions for text in (it.detail, it.outline) if text]
    shown = map(readable, source.iter("{*}DetailTxt", "{*}OutlTxt"))
    assert _lines(map(str, texts)) == _lines(shown)

    # Another version and phase may not allow all of the content.
    other, other_phase = data.draw(st.sampled_from(CASES))
    document = in_phase(document, other, other_phase)
    document = without_empty_award(document, other_phase)
    written = document.to_xml()
    if "84" in (phase, other_phase):
        # The file of a bid contains less than the document, and only a bid keeps sums that
        # the bidder states without their items.
        file = with_quantities(etree.fromstring(written))
        assert without_amounts(Document.from_xml(written).to_xml()) == expected(file)
    else:
        assert Document.from_xml(written) == document

    # If its schema allows the content, the file has to be exact.
    wanted = as_other(source, (edition, phase), (other, other_phase))
    if schemas.load(other, other_phase).problem(canonical(wanted)) is None:
        assert without_amounts(written) == expected(wanted)


@given(data=st.data())
def test_a_damaged_file_does_no_harm(schemas: Schemas, data: st.DataObject):
    edition, phase = data.draw(st.sampled_from(CASES))
    xml = canonical(data.draw(documents(schemas, edition, phase))).decode()
    start = data.draw(st.integers(0, len(xml) - 1))
    with pytest.raises(Error, match=": "):
        Document.from_xml(xml[:start].encode())

    # The errors of the XML parser are passed on.
    end = data.draw(st.sampled_from([it.start() for it in re.finditer("</", xml)]))
    wrong = data.draw(st.sampled_from(WRONG_XML))
    with pytest.raises(Error, match="^XML: "):
        Document.from_xml(f"{xml[:end]}{wrong}{xml[end:]}".encode())

    end = start + data.draw(st.integers(0, 20))
    new = data.draw(st.sampled_from(["", "<", ">", "&", '"', "9" * 40]))
    damaged = xml[:start] + new + xml[end:]
    note(damaged)
    try:
        document = Document.from_xml(damaged.encode())
    except Error:
        return
    assert Document.from_xml(document.to_xml()) == document


@given(data=st.data())
def test_small_errors_in_the_xml_are_accepted(schemas: Schemas, data: st.DataObject):
    edition, phase = data.draw(st.sampled_from(CASES))
    xml = canonical(data.draw(documents(schemas, edition, phase))).decode()
    # Without a `;` before the next tag, a `&` cannot start a reference. In an attribute, it is
    # an error.
    damaged = re.sub(r"&amp;(?=[^&;<>\"]*<)", "&", xml)
    ends = [match.start() for match in re.finditer("</", damaged)]
    unknown = ["<Vendor>1</Vendor>", '<v:x xmlns:v="urn:v">a</v:x>']
    errors = st.sampled_from(["<!-- a -- b -->", *unknown])
    for end in sorted(data.draw(st.sets(st.sampled_from(ends))), reverse=True):
        damaged = damaged[:end] + data.draw(errors) + damaged[end:]
    damaged += data.draw(st.sampled_from(["", "\0", "text"]))
    note(damaged)
    assert Document.from_xml(damaged.encode()) == Document.from_xml(xml.encode())
