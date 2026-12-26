"""Canonical XML from libxml2, to compare with the output of the library."""

import re

from bimrails_gaeb import (
    Document,
)
from gaeb_amounts import AGREED, name
from gaeb_schemas import XML_SPACE, Edition, is_invoice, is_trade
from gaeb_steps import in_phase
from lxml import etree

# `from_xml` drops the white space around all texts and attributes but these.
RAW_TEXT = {"span", "Image", "image", "Style"}
RAW_ATTRIBUTES = {("QTakeoff", "Row")}


def canonical(document: etree._Element) -> bytes:
    """The document as Canonical XML 1.0."""
    return etree.tostring(document, method="c14n")


def _remove_empty(document: etree._Element) -> None:
    """Removes lists and references without content, which the library leaves out."""
    reference = "PriceModification/{*}Quotation"
    for empty in [
        "CtlgAttachment",
        "ECCtgy/{*}ECBody",
        "MastAgrItems",
        "OrderInfo",
        "RefItems",
        reference,
    ]:
        for node in document.findall(f".//{{*}}{empty}"):
            if len(node) == 0 and not node.attrib:
                next(node.iterancestors()).remove(node)


def _merge_groups(document: etree._Element) -> None:
    """Puts neighbouring items for master agreements into one group.

    The library does not keep the groups, which have no meaning.
    """
    for group in document.findall(".//{*}MastAgrItems"):
        above = group.getprevious()
        if above is not None and name(above) == "MastAgrItems":
            above.extend(list(group))
            next(group.iterancestors()).remove(group)


def _is_given(node: etree._Element) -> bool:
    """Whether an amount is one that the library does not calculate."""
    if name(node) in AGREED:
        return True
    above = next(node.iterancestors())
    has_price = None not in (above.find("{*}Qty"), above.find("{*}UP"))
    has_parts = above.find("{*}CostElement") is not None
    return name(above) == "CostElement" and not has_price and not has_parts


def _remove_amounts(document: etree._Element) -> None:
    paths = [
        "{*}IT",
        "{*}ITMarkup",
        "{*}Totals/{*}*",
        "{*}Property[{*}ArithmeticQuantityApproach]/{*}ValueQuantityApproach",
        "{*}QtyDeterm[{*}QDetermItem]/{*}Qty",
    ]
    for node in [it for path in paths for it in document.iterfind(f".//{path}")]:
        if not _is_given(node):
            next(node.iterancestors()).remove(node)
    # Without its amounts, one of these can be empty.
    for node in [*document.iter("{*}Totals"), *document.iter("{*}ECInfo")]:
        if len(node) == 0:
            next(node.iterancestors()).remove(node)


def without_amounts(xml: bytes) -> bytes:
    """The XML without the values that the library calculates.

    `gaeb_amounts.py` checks the amounts, and `gaeb_takeoffs.py` the quantities.
    """
    document = etree.fromstring(xml)
    _remove_amounts(document)
    return canonical(document)


def expected(document: etree._Element) -> bytes:
    """The XML that the library has to write for a document, without amounts.

    This is Canonical XML 1.0 without the white space that `from_xml` drops according to
    its documentation.
    """
    document = etree.fromstring(canonical(document))
    _remove_amounts(document)
    _remove_empty(document)
    _merge_groups(document)
    for node in document.iterfind(".//{*}Attachment/{*}Type"):
        # Both texts stand for the same format.
        node.text = "jpeg" if node.text == "jpg" else node.text
    for node in document.iterfind(".//{*}Order//{*}Cur"):
        # A currency without a code is the same as one with an empty code.
        node.set("ISO", node.get("ISO", ""))
    for node in document.iter():
        if name(node) not in RAW_TEXT:
            node.text = (node.text or "").strip(XML_SPACE)
        for key, value in node.items():
            if (name(node), key) not in RAW_ATTRIBUTES:
                node.set(key, value.strip(XML_SPACE))
    return canonical(document)


def full_numbers(bills: etree._Element) -> dict[str, str]:
    """The ordinal numbers of the categories and items, by identifier."""
    numbers = {}
    for node in bills.iterfind(".//{*}BoQBody//{*}*[@RNoPart]"):
        above = [*node.iterancestors("{*}BoQCtgy")]
        parts = [it.get("RNoPart", "") for it in [*reversed(above), node]]
        parts += filter(None, [node.get("RNoIndex")])
        id = node.get("ID", "").strip(XML_SPACE)
        numbers[id] = ".".join(part.strip(XML_SPACE) for part in parts)
    return numbers


def readable(text: etree._Element) -> str:
    """What a reader sees of a text in a file. Only the words, lines and cells count."""
    result = ""
    for event, node in etree.iterwalk(text, events=("start", "end")):
        kind, is_start = name(node), event == "start"
        if kind == "span" and is_start:
            result += re.sub(r"[\t\n\r]", " ", node.text or "")
        elif kind in {"p", "div", "li", "tr", "br", "page"}:
            # A row stays on one line, whatever its cells contain, and so do the mark of
            # a list item (which ends with a `\v`) and what comes next in the item.
            in_row = next(node.iterancestors("{*}tr"), None) is not None
            is_marked = result.endswith("\v") and not (kind == "li" and not is_start)
            result += "" if is_marked else " " if in_row else "\n"
        elif kind in {"th", "td"} and is_start and node.getprevious() is not None:
            result += "\t"
        elif (
            kind == "ComplBody"
            and not is_start
            and not "".join(node.itertext()).strip()
        ):
            # The body repeats the number in the element before it.
            above = node.getprevious()
            result += above.get("Value", "") if above is not None else ""
        if kind == "li" and is_start:
            result += _mark(node)
    return result


def _mark(item: etree._Element) -> str:
    above = next(item.iterancestors())
    if name(above) == "ul":
        return "- \v"
    start = above.get("start", "").strip(XML_SPACE)
    first = int(start) if re.fullmatch(r"[+-]?[0-9]+", start) else 1
    return f"{first + len(list(item.itersiblings('{*}li', preceding=True)))}. \v"


def _kind(edition: Edition, phase: str) -> str:
    """The element that contains the content of a file."""
    if is_trade(phase):
        # Version 3.1 has other names for some elements in it.
        return "Order 3.1" if edition.version == "3.1" else "Order"
    if is_invoice(phase):
        return "Invoice"
    return {"31": "QtyDeterm", "50": "ElementalCosting", "51": "ElementalCosting"}.get(
        phase[:2], "Award"
    )


def complete_file(document: Document) -> etree._Element:
    """The file of a document, with everything that `to_xml` leaves out of a bid."""
    if document.kind != "bid":
        return etree.fromstring(document.to_xml())
    # An alternative bid (85) has the same elements, and nothing is left out of it.
    file = document.__replace__(kind="alternative bid").to_xml()
    file = file.replace(b"/DA85/", b"/DA84/", 1)
    return etree.fromstring(file.replace(b"<DP>85</DP>", b"<DP>84</DP>", 1))


def as_other(
    document: etree._Element, own: tuple[Edition, str], other: tuple[Edition, str]
) -> etree._Element:
    """The same content as a file of another version and phase."""
    (own_edition, own_phase), (edition, phase) = own, other
    if _kind(*own) != _kind(*other):
        # These have the same content in other places, which the library knows.
        moved = Document.from_xml(canonical(document))
        return complete_file(in_phase(moved, edition, phase))
    namespace = own_edition.namespace(own_phase)
    xml = canonical(document).decode()
    xml = xml.replace(namespace, edition.namespace(phase), 1)
    result = etree.fromstring(xml)
    for kind, text in edition.header(phase).items():
        next(result.iter(f"{{*}}{kind}")).text = text
    return result


def text(xml: bytes) -> str:
    """All texts, without what the versions write in different ways.

    That is white space, the elements within a text, and the request for a quantity
    (`QtySpec`), which version 3.1 leaves out if the quantity is free.
    """
    root = etree.fromstring(xml)
    for free in root.iterfind(".//{*}SubDescr[{*}QtyTBD]/{*}QtySpec"):
        free.text = None
    return "".join("".join(root.itertext()).split())
