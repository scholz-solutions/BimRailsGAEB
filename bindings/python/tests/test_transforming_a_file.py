"""A file becomes the next one. README.md says what each test is for."""

import re
from collections.abc import Iterable
from typing import Any

import pytest
from bimrails_gaeb import (
    Address,
    Item,
    Loss,
    Price,
    Version,
    convert,
    edit,
    find,
    read_str,
    take_over_bid,
    write_string,
)
from gaeb_documents import documents
from gaeb_schemas import (
    CASES,
    EDITIONS,
    XML_SPACE,
    Edition,
    Schemas,
    each_version_and_phase,
)
from gaeb_steps import answers, can_be_answered, steps_to_a_bid, without_answers
from gaeb_xml import as_other, canonical, expected, text
from hypothesis import assume, given, note
from hypothesis import strategies as st
from lxml import etree

XML = "{http://www.w3.org/XML/1998/namespace}"


def _without(document: etree._Element, losses: Iterable[Loss]) -> etree._Element:
    """The file with the same changes that the library reports."""
    document = etree.fromstring(canonical(document))
    found = [(*_find(document, loss.path), loss.replacement) for loss in losses]
    for node, attribute, replacement in found:
        if attribute:
            del node.attrib[attribute]
        elif replacement is not None:
            node.text = replacement
        else:
            parent = node.getparent()
            assert parent is not None
            parent.remove(node)
    return document


def _find(root: etree._Element, path: str) -> tuple[etree._Element, str]:
    """The element of a path, and the name of the attribute if it is one."""
    path, _, attribute = path.partition("/@")
    steps = re.sub(r"([^/\[\]]+)(\[\d+\])?", r"*[local-name()='\1']\2", path)
    (node,) = root.xpath(f"/{steps}")
    return node, attribute.replace("xml:", XML)


@each_version_and_phase
@given(data=st.data())
def test_only_what_has_no_place_is_left_out(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    own = data.draw(st.sampled_from(CASES))
    source = data.draw(documents(schemas.load(*own).root, own[0].header(own[1])))
    version = getattr(Version, edition.name)
    document, losses = convert(
        read_str(canonical(source)), version=version, phase=phase
    )
    note(f"from {own[0].version} {own[1]}, losses: {[str(loss) for loss in losses]}")

    # Bidders must not see the estimated prices, though version 3.1 allows them.
    if phase == "83":
        assert not find(document, Price)

    # The report is complete: with the same changes the file is the same.
    schema = schemas.load(edition, phase)
    wanted = as_other(_without(source, losses), own, (edition, phase))
    written = write_string(document)
    if schema.problem(canonical(wanted)) is None:
        assert written == expected(wanted)
    else:
        # More is needed, or the versions write the same text in different ways.
        assert text(written) == text(expected(wanted))
        return

    # Nothing is left out without need: with it, the file is not valid. Version
    # 3.1 does not say which content belongs to a phase, so it cannot judge.
    if losses and edition.version != "3.1":
        kept = data.draw(st.sampled_from(losses))
        others = [loss for loss in losses if loss != kept]
        more = as_other(_without(source, others), own, (edition, phase))
        assert schema.problem(canonical(more)) is not None, kept


@pytest.mark.parametrize("edition", EDITIONS, ids=lambda e: f"{e.version}-{e.date}")
@given(data=st.data())
def test_the_order_has_the_work_of_the_tender_and_the_prices_of_the_bid(
    schemas: Schemas, edition: Edition, data: st.DataObject
):
    source = data.draw(
        documents(schemas.load(edition, "83").root, edition.header("83"))
    )
    tender = read_str(canonical(source))
    assume(tender.bill_of_quantities is not None)
    assume(can_be_answered(source))
    # The bidder may use a program of another age.
    theirs = data.draw(st.sampled_from(EDITIONS))
    bid, _ = convert(tender, version=getattr(Version, theirs.name), phase="84")
    for step in steps_to_a_bid(bid, data):
        bid = step(bid)
    sent = write_string(bid)
    if theirs == edition:
        assert schemas.load(theirs, "84").problem(sent) is None
    note(sent)

    offer = take_over_bid(tender, read_str(sent))
    assert answers(offer) == answers(bid)
    assert without_answers(offer) == without_answers(tender)

    order, losses = convert(offer, phase="86")
    note(str([str(l) for l in losses]))
    assert answers(order) == answers(bid)


@each_version_and_phase
@given(data=st.data())
def test_a_change_applies_everywhere_and_to_nothing_else(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    schema = schemas.load(edition, phase)
    source = data.draw(documents(schema.root, edition.header(phase)))
    kind, field, path = data.draw(
        st.sampled_from(
            [
                (Address, "city", "City"),
                (Item, "quantity", "Item/Qty"),
                (Price, "unit", "UP"),
            ]
        )
    )
    new = str(data.draw(st.integers(0, 999)))

    def change(value: Any) -> Any:
        return value.__replace__(**{field: new}) if getattr(value, field) else value

    changed = edit(read_str(canonical(source)), kind, change)
    for node in source.iterfind(".//{*}" + path.replace("/", "/{*}")):
        node.text = new if node.text and node.text.strip(XML_SPACE) else node.text
    assert write_string(changed) == expected(source)
