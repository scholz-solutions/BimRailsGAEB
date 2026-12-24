"""A file becomes the next one. README.md says what each test is for."""

import re
from collections.abc import Iterable
from typing import Any, TypeVar

import bimrails_gaeb
import pytest
from bimrails_gaeb import (
    Address,
    Article,
    BillOfQuantities,
    Category,
    ContractParty,
    Document,
    Item,
    Loss,
    LotGroup,
    Price,
    Product,
    Project,
    Text,
    TextComplement,
    TextNode,
    Totals,
    Version,
    WageChangeGroup,
    convert,
    edit,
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
from gaeb_xml import as_other, canonical, expected, text
from hypothesis import assume, given, note, reject
from hypothesis import strategies as st
from lxml import etree

T = TypeVar("T")

XML = "{http://www.w3.org/XML/1998/namespace}"

# What a version or phase needs in addition, or limits more than another one.
UP_TO_THE_CALLER = "missing|requires|at most|more than|is not an IBAN$"


def _values(document: Document, kind: type[T]) -> list[T]:
    """All values of a class in a document."""
    found: list[T] = []

    def add(value: T) -> T:
        found.append(value)
        return value

    edit(document, kind, add)
    return found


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
    if phase == "83" and own[1] != phase:
        assert not _values(document, Price)

    # The report is complete: with the same changes the file is the same.
    schema = schemas.load(edition, phase)
    wanted = as_other(_without(source, losses), own, (edition, phase))
    try:
        written = write_string(document)
    except ValueError as error:
        written, reason = None, str(error)
        note(reason)
    if written is None:
        assert re.search(UP_TO_THE_CALLER, reason)
        assert schema.problem(canonical(wanted)) is not None
        return
    assert schema.problem(written) is None
    if schema.problem(canonical(wanted)) is not None:
        # The versions write the same text in different ways.
        assert text(written) == text(expected(wanted))
        return
    assert written == expected(wanted)

    # Nothing is left out without need: with it, the file is not valid. Version
    # 3.1 does not say which content belongs to a phase, so it cannot judge.
    if losses and (edition.version != "3.1" or own[1] == phase):
        kept = data.draw(st.sampled_from(losses))
        others = [loss for loss in losses if loss != kept]
        more = as_other(_without(source, others), own, (edition, phase))
        assert schema.problem(canonical(more)) is not None, kept


def _bid(tender: Document, version: Version, data: st.DataObject) -> Document:
    """What a bidder makes of a tender: all prices and texts it asks for."""
    amounts = st.decimals(0, 9999, places=2).map(str)
    words = st.text("abc äß", min_size=1, max_size=9).map(str.strip)
    totals = Totals(total="1.00", vat="19")

    def offer(item: Item) -> Item:
        return item.__replace__(
            price=Price(unit=data.draw(amounts)),
            product=Product(articles=[Article(brand=data.draw(words), outline=Text())]),
            sustainability=(),
        )

    def fill(complement: TextComplement) -> TextComplement:
        if complement.completed_by != "Bidder":
            return complement
        span = TextNode.Span(bimrails_gaeb.Span(text=data.draw(words)))
        return complement.__replace__(
            body=Text(content=[TextNode.Paragraph(Text(content=[span]))])
        )

    bid, _ = convert(tender, version=version, phase="84")
    bid = edit(edit(bid, Item, offer), TextComplement, fill)
    for kind in (BillOfQuantities, Category, LotGroup):
        bid = edit(bid, kind, lambda part: part.__replace__(totals=totals))
    # A bid needs the name of the project, which the tender may lack.
    bid = edit(bid, Project, lambda it: it.__replace__(name=it.name or "Neubau"))
    bid = edit(bid, WageChangeGroup, lambda group: group.__replace__(factor="1"))
    address = Address(name="Bau GmbH", street="Weg 1", postal_code="1", city="Ulm")
    return bid.__replace__(contractor=ContractParty(address=address))


def _answers(document: Document) -> list[str | None]:
    """The prices, products and text complements of the bidder."""
    texts = _values(document, TextComplement)
    items = _values(document, Item)
    return [
        *[str(text.body) for text in texts if text.completed_by == "Bidder"],
        *[item.price.unit if item.price else None for item in items],
        *[item.product.articles[0].brand if item.product else None for item in items],
    ]


def _without_answers(document: Document) -> Document:
    def clear(complement: TextComplement) -> TextComplement:
        if complement.completed_by != "Bidder":
            return complement
        return complement.__replace__(body=None, value=None, empty=None)

    def clear_item(item: Item) -> Item:
        # Both sides may name a product and so on; what the bidder says counts.
        return item.__replace__(price=None, product=None, sustainability=(), vat=None)

    for kind in (BillOfQuantities, Category, LotGroup):
        document = edit(document, kind, lambda part: part.__replace__(totals=None))
    document = edit(document, WageChangeGroup, lambda it: it.__replace__(factor=None))
    document = edit(document, Item, clear_item)
    document = edit(document, TextComplement, clear)
    return document.__replace__(contractor=None)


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
    # GAEB allows text complements of the bidder only in long texts.
    in_short_text = "{*}Award//{*}OutlTxt//{*}TextComplement[@Kind='Bidder']"
    assume(source.find(in_short_text) is None)
    # The bidder may use a program of another age.
    theirs = data.draw(st.sampled_from(EDITIONS))
    bid = _bid(tender, getattr(Version, theirs.name), data)
    try:
        sent = write_string(bid)
    except ValueError:
        # Another version may require more or allow only shorter texts.
        assert theirs != edition
        reject()
    note(sent)

    offer = take_over_bid(tender, read_str(sent))
    assert _answers(offer) == _answers(bid)
    assert _without_answers(offer) == _without_answers(tender)

    order, losses = convert(offer, phase="86")
    note(str([str(l) for l in losses]))
    assert _answers(order) == _answers(bid)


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
