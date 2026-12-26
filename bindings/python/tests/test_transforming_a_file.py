"""A file becomes the next one. README.md explains each test."""

import re
from collections.abc import Iterable
from copy import deepcopy
from keyword import iskeyword
from typing import Any, TypeAlias

import pytest
from bimrails_gaeb import (
    Address,
    Category,
    CostElement,
    Document,
    Entry,
    Error,
    Item,
    MarkupItem,
    Notice,
    Price,
    Property,
    ReferenceGroup,
    Totals,
    convert,
    edit,
    find_all,
    from_xml,
    notices,
    remove_entry,
    take_over_bid,
    to_xml,
)
from gaeb_amounts import name, with_quantities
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
    as_written_in,
    can_be_answered,
    steps_to_a_bid,
    vat_rates,
    with_leading_zeros,
    without_answers,
    without_empty_award,
)
from gaeb_xml import (
    as_other,
    canonical,
    complete_file,
    expected,
    full_numbers,
    text,
    without_amounts,
)
from hypothesis import assume, given, note
from hypothesis import strategies as st
from lxml import etree

Changes: TypeAlias = dict[tuple[str, ...], str | None]

# What the bidder has to fill in. An item needs no price if it is not offered.
ANSWERS = {
    "Item": ["UP", *[f"UPComp{number}" for number in range(1, 7)], "DiscountPcnt"],
    "MarkupItem": ["Markup"],
    "TextComplement": ["ComplBody"],
}
ENTRIES = ["{*}Item", "{*}MarkupItem", "{*}Remark", "{*}PerfDescr"]
PLACEHOLDER = re.compile(r"[\s._…]*")
# Notices with which a file is still valid.
VALID = {"unanswered", "deviating"}
VERSION_AND_PHASE = {"GAEBInfo", "Version", "VersDate", "DP"}


def _without(document: Document, changed: Iterable[Notice]) -> Document:
    """The document after making the changes that the library reports."""
    changes: Changes = {}
    entries: list[str] = []
    for notice in changed:
        *above, name = re.findall(r"\w+", notice.path)
        if notice.path.startswith("bill_of_quantities.") and above[-1] == "content":
            entry = _at(document, [*above, name])
            if isinstance(entry, Entry) and entry.value.id:
                entries.append(entry.value.id)
                continue
        changes[*above, name] = notice.replacement
        if name == "discount_amount" and notice.replacement:
            changes[*above, name] = None
            changes[*above, "discount_percent"] = notice.replacement.removesuffix(" %")
    document = _without_lost_references(document, _changed(document, changes))
    for id in entries:
        # This also removes the references to it.
        document = remove_entry(document, id)
    return document


def _without_lost_references(before: Document, after: Document) -> Document:
    """The changed document without references of cost elements to what is gone."""
    ids = [
        [it.id for kind in (CostElement, Property) for it in find_all(document, kind)]
        for document in (before, after)
    ]
    gone = [id for id in ids[0] if id not in ids[1]]

    def change(group: ReferenceGroup) -> ReferenceGroup:
        # The reference to a member of the consortium is only the identifier.
        targets = [(it, getattr(it.value, "id", it.value)) for it in group.references]
        return group.__replace__(
            references=[it for it, id in targets if id not in gone]
        )

    return edit(after, ReferenceGroup, change) if gone else after


def _at(value: Any, path: list[str]) -> Any:
    """The value at a path of field names and indices."""
    for step in path:
        while hasattr(value, "__match_args__"):
            value = value.value
        value = value[int(step)] if step.isdecimal() else getattr(value, step)
    return value


def _changed(value: Any, changes: Changes) -> Any:
    """The value after the changes. Their keys are paths of field names and indices."""
    if not changes:
        return value
    if () in changes:
        return changes[()]
    if hasattr(value, "__match_args__"):
        return type(value)(_changed(value.value, changes))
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


def _with_a_mistake(xml: bytes, data: st.DataObject) -> bytes:
    """The file with one element that is missing, repeated or has a wrong text."""
    file = etree.fromstring(xml)
    nodes = [it for it in file.iter() if name(it) not in VERSION_AND_PHASE]
    # The phase is inside some of them.
    nodes = [it for it in nodes if it.find(".//{*}DP") is None]
    if not nodes:
        return xml
    node = data.draw(st.sampled_from(nodes))
    has_text = bool(node.text) and len(node) == 0
    match data.draw(st.sampled_from(["missing", "repeated", *["text"] * has_text])):
        case "missing":
            next(node.iterancestors()).remove(node)
        case "repeated":
            for number in range(data.draw(st.integers(1, 7))):
                more = deepcopy(node)
                for it in more.iter("{*}*"):
                    if "ID" in it.attrib:
                        it.set("ID", f"{it.get('ID')}.{number}")
                node.addnext(more)
        case "text":
            texts = ["", "x", "1,5", "1.2345", "-1", "2026-02-30", "2026-12-24"]
            node.text = data.draw(st.sampled_from([*texts, "a" * 300]))
    return canonical(file)


def _unanswered(bid: bytes) -> set[str]:
    """The identifiers of the entries that the bidder has not completed."""
    entries = set()
    for kind, places in ANSWERS.items():
        for node in etree.fromstring(bid).iterfind(f".//{{*}}{kind}"):
            given = [it for place in places for it in node.iterfind(f"{{*}}{place}")]
            # Without the empty text of a complement the file is invalid, which has
            # another notice.
            is_invalid = kind == "TextComplement" and not given
            if is_invalid or node.find("{*}NotOffered") is not None:
                continue
            # Dots or a line only mark the place for the answer.
            is_open = all(PLACEHOLDER.fullmatch("".join(it.itertext())) for it in given)
            if is_open and node.get("Kind", "Bidder").strip(XML_SPACE) == "Bidder":
                above = next(node.iterancestors(*ENTRIES), node)
                entries.add(above.get("ID", "").strip(XML_SPACE))
    return entries


def _repeated_numbers(xml: bytes) -> int:
    """How many entries have a number that is not unique in their bill."""
    bills = etree.fromstring(xml).iter("{*}BoQ")
    numbers = [[*full_numbers(bill).values()] for bill in bills]
    return sum(own.count(it) > 1 for own in numbers for it in own)


def _dropped(document: Document) -> set[str | None]:
    """The identifiers of the entries that the client has dropped (entfällt)."""
    items = [*find_all(document, Item), *find_all(document, MarkupItem)]
    marks = {it.id: it.flags.not_applicable for it in items}
    marks |= {it.id: it.not_applicable for it in find_all(document, Category)}
    return {id for id, mark in marks.items() if mark == "Yes"}


@each_version_and_phase
@given(data=st.data())
def test_only_what_has_no_place_is_left_out(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    own = data.draw(st.sampled_from(CASES))
    source = data.draw(documents(schemas, *own))
    before = from_xml(canonical(source))
    document, left_out = convert(before, version=edition.name, phase=phase)
    # What is only written in another way is not lost.
    before = as_written_in(before, phase)
    # Some changes depend on the phase that the file comes from.
    is_new = own != (edition, phase)
    new_file = [
        it for it in left_out if it.path.startswith("creation.") or "%" in str(it)
    ]
    assert is_new or not new_file
    # Otherwise it does not matter whether the user has already changed the phase, except
    # that a bid would keep the sums of an invoice, in which other entries count. A markup
    # does not apply to hourly work, which is now an item like any other.
    markups = [it for it in left_out if it.path.endswith(".markup")]
    changed = _without(before, [*new_file, *markups]).__replace__(phase=phase)
    if (own[1][:2], phase) != ("89", "84"):
        again, _ = convert(changed, version=edition.name, phase=phase)
        # Only the file of a bid shows the totals of items that do not count.
        is_bid = phase == "84"
        assert to_xml(again) == to_xml(document) if is_bid else again == document
    document = without_empty_award(document, own[1])
    note(f"from {own[0].version} {own[1]}, changes: {[str(it) for it in left_out]}")

    # Bidders must not see the estimated prices, though version 3.1 allows them.
    if phase == "83":
        assert not find_all(document, Price)

    # The new file must not name the program and the certificate of the old one.
    if is_new:
        new = document.creation
        assert (new.software, new.converter, new.certificate) == (None, None, None)

    # What the client has dropped must not come back. Only a bid has the same entries.
    items = [*find_all(document, Item), *find_all(document, MarkupItem)]
    left = {it.id for it in [*items, *find_all(document, Category)]}
    assert phase == "84" or _dropped(before) & left <= _dropped(document)

    def without(some: Iterable[Notice]) -> etree._Element:
        file = complete_file(_without(before, some))
        return as_other(file, own, (edition, phase))

    # The file contains nothing that the target does not allow, even if it is incomplete.
    schema = schemas.load(edition, phase)
    written = to_xml(document)
    assert not schema.without_place(written)

    # What makes the file invalid has a notice, and nothing else has.
    for file in [written, _with_a_mistake(written, data)]:
        content = from_xml(file)
        wrong = [str(it) for it in notices(content) if it.kind not in VALID]
        # The schemas do not say that an ordinal number has to be unique.
        repeated = [it for it in wrong if re.search("full_number: .* unique$", it)]
        assert len(repeated) == _repeated_numbers(to_xml(content))
        problem = schema.problem(to_xml(content))
        assert (wrong != repeated) == (problem is not None), (wrong, problem)
        unanswered = {it.id for it in notices(content) if it.kind == "unanswered"}
        assert unanswered == (_unanswered(to_xml(content)) if phase == "84" else set())

    # The report is complete: making these changes by hand gives the same file.
    wanted = without(left_out)
    # The names of the programs, which a time contract requires, are not made up.
    lost = [it for it in left_out if not it.path.startswith("creation.")]
    complete = canonical(without(lost))
    if schema.problem(complete) is None:
        assert without_amounts(written) == expected(wanted)
    else:
        # The file is incomplete, or the versions write the same text differently.
        assert text(without_amounts(written)) == text(expected(wanted))
        return

    # Nothing is left out needlessly: with a value put back, the file is invalid.
    # The schemas of 3.1 do not say what belongs to a phase, so they cannot tell.
    misplaced = [it for it in left_out if it not in new_file]
    if misplaced and edition.version != "3.1":
        kept = data.draw(st.sampled_from(misplaced))
        more = canonical(without(it for it in lost if it != kept))
        # What applied only to a dropped entry goes with it, such as a wage change.
        goes_anyway = more == complete
        assert goes_anyway or schema.problem(more) is not None, kept


@each_tender
@given(data=st.data())
def test_the_order_has_the_work_of_the_tender_and_the_prices_of_the_bid(
    schemas: Schemas, edition: Edition, phase: str, data: st.DataObject
):
    bid_phase, order_phase = {"83": ("84", "86"), "83Z": ("84Z", "86ZR")}[phase]
    source = data.draw(documents(schemas, edition, phase))
    tender = from_xml(canonical(source))
    assume(tender.bill_of_quantities is not None)
    assume(can_be_answered(source))
    # The bidder's program may use another version.
    theirs = data.draw(st.sampled_from([e for e, p in CASES if p == bid_phase]))
    bid, _ = convert(tender, version=theirs.name, phase=bid_phase)
    for step in steps_to_a_bid(bid, data):
        bid = step(bid)
    sent = to_xml(bid)
    if theirs == edition:
        assert schemas.load(theirs, bid_phase).problem(sent) is None
    if data.draw(st.booleans()):
        # The two numbers `1` and `01` mean the same.
        sent = with_leading_zeros(sent)
    note(sent)

    offer = take_over_bid(tender, from_xml(sent))
    assert answers(offer) == answers(bid)
    rates = zip(vat_rates(bid), vat_rates(tender), strict=True)
    assert vat_rates(offer) == [theirs or ours for theirs, ours in rates]
    assert without_answers(offer) == without_answers(tender)

    # Nothing in the bid is dropped without an error, even if it is not in the tender.
    if bid.wage_change:
        fewer = bid.wage_change.__replace__(groups=bid.wage_change.groups[1:])
        for ours in [None, fewer]:
            with pytest.raises(Error, match="^wage_change: "):
                take_over_bid(tender.__replace__(wage_change=ours), bid)

    order, _ = convert(offer, phase=order_phase)
    assert answers(order) == answers(bid)


@given(data=st.data())
def test_a_change_applies_everywhere_and_to_nothing_else(
    schemas: Schemas, data: st.DataObject
):
    edition, phase = data.draw(st.sampled_from(CASES))
    source = with_quantities(data.draw(documents(schemas, edition, phase)))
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

    changed = from_xml(canonical(source))
    # The whole document, or only one of its categories or items.
    kinds = {"BoQCtgy": Category, "Item": Item}
    parts = [it for it in source.iter() if name(it) in kinds]
    within = data.draw(st.sampled_from([source, *parts]))

    def change_part(part: Any) -> Any:
        if part.id != within.get("ID"):
            return part
        part = edit(part, kind, change)
        assert all(getattr(it, field) in {new, "", None} for it in find_all(part, kind))
        # The amounts depend on the change, and only a document calculates them.
        amounts = (*find_all(part, Item), *find_all(part, Totals))
        assert all(it.total is None for it in amounts)
        return part

    if within is source:
        changed = edit(changed, kind, change)
    else:
        changed = edit(changed, kinds[name(within)], change_part)
    for place in places:
        for node in source.iterfind(".//{*}" + place.replace("/", "/{*}")):
            if within not in node.iterancestors():
                continue
            node.text = new if node.text and node.text.strip(XML_SPACE) else node.text
    assert without_amounts(to_xml(changed)) == expected(source)
    assert from_xml(to_xml(changed)) == changed
