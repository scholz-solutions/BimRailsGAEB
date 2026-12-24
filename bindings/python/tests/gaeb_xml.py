"""Canonical XML by libxml2, independent of the library."""

from gaeb_amounts import calculated
from gaeb_schemas import XML_SPACE, Edition
from lxml import etree

# Text and attributes that `read_str` keeps unchanged; it drops the white space
# around all others.
RAW_TEXT = {"span", "Image", "image", "Style"}
RAW_ATTRIBUTES = {("QTakeoff", "Row")}


def canonical(document: etree._Element) -> str:
    """The document as Canonical XML 1.0."""
    return etree.tostring(document, method="c14n").decode()


def expected(document: etree._Element) -> str:
    """The XML the library has to write for a document.

    This is Canonical XML 1.0 without the white space that the documentation of
    `bimrails_gaeb::read_str` says is dropped, and with the right amounts.
    """
    document = etree.fromstring(canonical(calculated(document)))
    for node in document.iter():
        name = etree.QName(node).localname
        if name not in RAW_TEXT:
            node.text = (node.text or "").strip(XML_SPACE)
        for key, value in node.items():
            if (name, key) not in RAW_ATTRIBUTES:
                node.set(key, value.strip(XML_SPACE))
    return canonical(document)


def as_other(
    document: etree._Element, own: tuple[Edition, str], other: tuple[Edition, str]
) -> etree._Element:
    """The same content as a file of another version and phase."""
    (own_edition, own_phase), (edition, phase) = own, other
    namespace = own_edition.namespace(own_phase)
    xml = canonical(document).replace(namespace, edition.namespace(phase), 1)
    result = etree.fromstring(xml)
    for name, text in edition.header(phase).items():
        next(result.iter(f"{{*}}{name}")).text = text
    return result


def text(xml: str) -> str:
    """All texts, without what the versions write in different ways.

    That is white space, elements within a text, and the request for a quantity
    (`QtySpec`), which goes without saying for a free one in version 3.1.
    """
    root = etree.fromstring(xml)
    for free in root.iterfind(".//{*}SubDescr[{*}QtyTBD]/{*}QtySpec"):
        free.text = None
    return "".join("".join(root.itertext()).split())
