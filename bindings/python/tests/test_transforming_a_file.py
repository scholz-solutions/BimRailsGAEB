"""A file becomes the next one. README.md explains each test."""

import re
from collections.abc import Iterable
from keyword import iskeyword
from typing import Any, TypeAlias

from bimrails_gaeb import (
    Address,
    Document,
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
    XML_SPACE,
    Edition,
    Schemas,
    each_tender,
    each_version_and_phase,
)
from gaeb_steps import (
    answers,
    can_be_answered,
    steps_to_a_bid,
    with_bill_in_place,
    with_numbers,
    with_references,
    without_answers,
    without_empty_award,
)
from gaeb_xml import as_other, canonical, expected, text
from hypothesis import assume, given, note
from hypothesis import strategies as st
from lxml import etree

Changes: TypeAlias = dict[tuple[str, ...], str | None]


def _without(document: Document, losses: Iterable[Loss]) -> Document:
    """The document after making the changes that the library reports."""
    paths = {tuple(re.findall(r"\w+", loss.path)): loss for loss in losses}
    return _changed(document, {path: it.replacement for path, it in paths.items()})


def _changed(value: Any, changes: Changes) -> Any:
    """The value after the changes. Their keys are paths of field names and indices."""
    if not changes:
        return value
    if () in changes:
        return changes[()]
    if hasattr(value, "_0"):
        return type(value)(_changed(value._0, changes))
    below: dict[str, Changes] = {}
    for (step, *path), replacement in changes.items():
        below.setdefault(step, {})[*path] = replacement
    if isinstance(value, tuple):
        values = [
            (it, _changed(it, below.get(str(i), {}))) for i, it in enumerate(value)
        ]
        return [new for old, new in values if new is not None or old is None]
    names = {step: f"{step}_" if iskeyword(step) else step for step in below}
    return value.__replace__(
        **{n: _changed(getattr(value, n), below[step]) for step, n in names.items()}
    )


@each_version_and_phase
@given(data=st.data())
def test_only_what_has_no_place_is_left_out(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    own = data.draw(st.sampled_from(CASES))
    source = data.draw(documents(schemas.load(*own).root, own[0].header(own[1])))
    version = getattr(Version, edition.name)
    before = read_str(canonical(source))
    document, losses = convert(before, version=version, phase=phase)
    # What only moves or is numbered in another way is not lost.
    before = with_numbers(with_bill_in_place(before, phase), phase)
    before = with_references(before, phase)
    # It does not matter whether the user has already changed the phase.
    changed = before.__replace__(phase=phase)
    assert convert(changed, version=version, phase=phase)[0] == document
    document = without_empty_award(document, own[1])
    note(f"from {own[0].version} {own[1]}, losses: {[str(loss) for loss in losses]}")

    # Bidders must not see the estimated prices, though version 3.1 allows them.
    if phase == "83":
        assert not find(document, Price)

    def without(some: Iterable[Loss]) -> etree._Element:
        file = etree.fromstring(write_string(_without(before, some)))
        return as_other(file, own, (edition, phase))

    # The file contains nothing that the target does not allow, even if it is incomplete.
    schema = schemas.load(edition, phase)
    written = write_string(document)
    assert not schema.without_place(written)

    # The report is complete: making these changes by hand gives the same file.
    wanted = without(losses)
    # A bid needs the long text; libxml2 misses that in the schemas of 3.1.
    no_text = wanted.xpath("//*[local-name() = 'Description'][not(*)]")
    if schema.problem(canonical(wanted)) is None and not no_text:
        assert written == expected(wanted)
    else:
        # The file is incomplete, or the versions write the same text differently.
        assert text(written) == text(expected(wanted))
        return

    # Nothing is left out needlessly: with a loss put back, the file is invalid.
    # The schemas of 3.1 do not say what belongs to a phase, so they cannot tell.
    if losses and edition.version != "3.1":
        kept = data.draw(st.sampled_from(losses))
        more = without(loss for loss in losses if loss != kept)
        assert schema.problem(canonical(more)) is not None, kept


@each_tender
@given(data=st.data())
def test_the_order_has_the_work_of_the_tender_and_the_prices_of_the_bid(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    bid_phase, order_phase = {"83": ("84", "86"), "83Z": ("84Z", "86ZR")}[phase]
    source = data.draw(
        documents(schemas.load(edition, phase).root, edition.header(phase))
    )
    tender = read_str(canonical(source))
    assume(tender.bill_of_quantities is not None)
    assume(can_be_answered(source))
    # The bidder's program may use another version.
    theirs = data.draw(st.sampled_from([e for e, p in CASES if p == bid_phase]))
    bid, _ = convert(tender, version=getattr(Version, theirs.name), phase=bid_phase)
    for step in steps_to_a_bid(bid, data):
        bid = step(bid)
    sent = write_string(bid)
    if theirs == edition:
        assert schemas.load(theirs, bid_phase).problem(sent) is None
    note(sent)

    offer = take_over_bid(tender, read_str(sent))
    assert answers(offer) == answers(bid)
    assert without_answers(offer) == without_answers(tender)

    order, losses = convert(offer, phase=order_phase)
    note(str([str(l) for l in losses]))
    assert answers(order) == answers(bid)


@given(data=st.data())
def test_a_change_applies_everywhere_and_to_nothing_else(
    schemas: Schemas, data: st.DataObject
):
    edition, phase = data.draw(st.sampled_from(CASES))
    schema = schemas.load(edition, phase)
    source = data.draw(documents(schema.root, edition.header(phase)))
    kind, field, places = data.draw(
        st.sampled_from(
            [
                (Address, "city", ["City"]),
                (Item, "quantity", ["Item/Qty", "HourItem/Qty", "AddItem/Qty"]),
                (Price, "unit", ["UP"]),
            ]
        )
    )
    new = str(data.draw(st.integers(0, 999)))

    def change(value: Any) -> Any:
        return value.__replace__(**{field: new}) if getattr(value, field) else value

    changed = edit(read_str(canonical(source)), kind, change)
    for place in places:
        for node in source.iterfind(".//{*}" + place.replace("/", "/{*}")):
            node.text = new if node.text and node.text.strip(XML_SPACE) else node.text
    assert write_string(changed) == expected(source)
