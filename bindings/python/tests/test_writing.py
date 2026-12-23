"""Writing: only valid GAEB XML is written, and in every version and phase.

What each test is for is in README.md.
"""

import re
from typing import Any

import bimrails_gaeb
from gaeb_documents import documents, places
from gaeb_model import changes, places_in
from gaeb_schemas import CASES, XML_SPACE, Edition, Schemas, each_version_and_phase
from gaeb_xml import canonical, expected
from hypothesis import given, note
from hypothesis import strategies as st
from lxml import etree


def written(document: bimrails_gaeb.Document) -> str | ValueError:
    """The XML, or the error if the library refuses to write it."""
    try:
        return bimrails_gaeb.write_string(document)
    except ValueError as error:
        return error


def contents(document: Any) -> dict[tuple[str | int, ...], str]:
    """All texts of a document by their places, without white space around them."""
    texts: dict[tuple[str | int, ...], str] = {}
    for place in places_in(document):
        # A plain text in version 3.1 does not keep where a span ends.
        in_span = place.owner is bimrails_gaeb.Span and place.name == "text"
        path = place.path[:-3] if in_span else place.path
        if isinstance(place.value, str):
            texts[path] = texts.get(path, "") + place.value
    stripped = {path: text.strip(XML_SPACE) for path, text in texts.items()}
    return {path: text for path, text in stripped.items() if text}


@each_version_and_phase
@given(data=st.data())
def test_a_change_is_written_valid_or_refused(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    schema = schemas.load(edition, phase)
    other_edition, other_phase = data.draw(st.sampled_from(CASES))
    other_root = schemas.load(other_edition, other_phase).root
    # What is allowed elsewhere is what a program most easily gets wrong here.
    foreign = [n for n in places(other_root) if n not in places(schema.root)]
    topic = st.sampled_from(foreign or list(places(schema.root)))
    topics = data.draw(st.lists(topic, max_size=10))
    ours = documents(schema.root, edition.header(phase), "id", topics)
    header = other_edition.header(other_phase)
    theirs = documents(other_root, header, "other", topics)
    document, other = (
        bimrails_gaeb.read_str(canonical(data.draw(drawn))) for drawn in (ours, theirs)
    )

    for place, new, changed in data.draw(changes(document, other)):
        result = written(changed)
        note(f"{place.path}: {place.value!r} -> {new!r}\n{result}")

        if isinstance(result, str):
            assert schema.problem(result) is None
            again = bimrails_gaeb.read_str(result)
            assert again == changed or contents(again) == contents(changed)
            continue
        error, reason = str(result).split(": ", 1)
        path = re.sub(r"\[\d+\]", "", error).split("/")
        unknown = reason.startswith(("not allowed in", "not available in"))
        assert schema.allows(path) != unknown


@each_version_and_phase
@given(data=st.data())
def test_version_and_phase_can_be_changed(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    schema = schemas.load(edition, phase)
    source = data.draw(documents(schema.root, edition.header(phase)))
    document = bimrails_gaeb.read_str(canonical(source))
    new_edition, new_phase = data.draw(st.sampled_from(CASES))
    version = getattr(bimrails_gaeb.Version, new_edition.name)
    target = schemas.load(new_edition, new_phase)

    # The same change in the XML, which the schema judges.
    xml = canonical(source).replace(
        edition.namespace(phase), new_edition.namespace(new_phase), 1
    )
    moved = etree.fromstring(xml)
    for name, text in new_edition.header(new_phase).items():
        next(moved.iter(f"{{*}}{name}")).text = text
    result = written(document.__replace__(version=version, phase=new_phase))
    note(f"{new_edition.date} {new_phase}: {result}")

    if target.problem(canonical(moved)) is None:
        assert result == expected(moved)
    else:
        assert isinstance(result, ValueError)
