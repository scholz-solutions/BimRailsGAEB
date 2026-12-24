"""Canonical XML from libxml2, to compare with the output of the library."""

from gaeb_amounts import calculated
from gaeb_schemas import XML_SPACE, Edition
from lxml import etree

# `read_str` drops the white space around all texts and attributes but these.
RAW_TEXT = {"span", "Image", "image", "Style"}
RAW_ATTRIBUTES = {("QTakeoff", "Row")}


def canonical(document: etree._Element) -> str:
    """The document as Canonical XML 1.0."""
    return etree.tostring(document, method="c14n").decode()


def expected(document: etree._Element) -> str:
    """The XML that the library has to write for a document.

    This is Canonical XML 1.0 with the correct amounts, and without the white space
    that `read_str` drops according to its documentation.
    """
    document = etree.fromstring(canonical(calculated(document)))
    for bill in document.iter("{*}BoQ"):
        # A list without entries has no element of its own.
        for empty in bill.xpath("*[local-name() = 'CtlgAttachment'][not(*)]"):
            bill.remove(empty)
    for node in document.iter():
        name = etree.QName(node).localname
        if name not in RAW_TEXT:
            node.text = (node.text or "").strip(XML_SPACE)
        for key, value in node.items():
            if (name, key) not in RAW_ATTRIBUTES:
                node.set(key, value.strip(XML_SPACE))
    return canonical(document)


# Phase 31 has other names and places for some elements of a bill of quantities.
NAMES = {
    "PrjInfo/NamePrj": "RefPrjName",
    "PrjInfo/PrjID": "RefPrjID",
    "BoQInfo/Name": "RefBoQName",
}
# The order of the elements that phase 31 has directly in the bill.
ORDER = [
    "RefBoQName",
    "RefBoQID",
    "BoQBkdn",
    "Ctlg",
    "BoQBody",
    "CtlgAssign",
    "CtlgAttachment",
]


def _find(node: etree._Element, path: str) -> etree._Element | None:
    return node.find("/".join(f"{{*}}{name}" for name in path.split("/")))


def _new(parent: etree._Element, at: int, name: str) -> etree._Element:
    node = etree.Element(etree.QName(etree.QName(parent).namespace, name))
    parent.insert(at, node)
    return node


def _rename(node: etree._Element, name: str) -> None:
    node.tag = etree.QName(etree.QName(node).namespace, name).text


def _local(node: etree._Element) -> str:
    return etree.QName(node).localname


def _to_takeoff(root: etree._Element) -> None:
    """Moves the content of a bill of quantities to the places of phase 31."""
    for path, name in NAMES.items():
        for node in root.findall(".//{*}" + path.replace("/", "/{*}")):
            _rename(node, name)
    award = next(root.iterfind("{*}Award"))
    _rename(award, "QtyDeterm")
    info, bill = _find(award, "AwardInfo"), _find(award, "BoQ")
    guid = None if info is None else _find(info, "BoQID")
    if guid is not None:
        _rename(guid, "RefBoQID")
        (_new(award, len(award), "BoQ") if bill is None else bill).insert(0, guid)
    if info is not None and not len(info):
        award.remove(info)
    if bill is not None:
        _unpack_info(award, bill)
    project = _find(root, "PrjInfo")
    if project is not None:
        award.insert(0, project)
    for node in root.iterfind(".//{*}Item"):
        node.extend(node.findall("{*}CtlgAssign"))


def _unpack_info(award: etree._Element, bill: etree._Element) -> None:
    """Moves the content of `BoQInfo`, which phase 31 does not have."""
    info = next(bill.iterfind("{*}BoQInfo"), None)
    for node in [] if info is None else list(info):
        if _local(node) in ORDER:
            bill.append(node)
        elif _local(node) == "QtyDetermInfo":
            award.insert(0, node)
    if info is not None and not len(info):
        bill.remove(info)
    order = {name: i for i, name in enumerate(ORDER)}
    bill[:] = sorted(bill, key=lambda node: order.get(_local(node), len(order)))


def _from_takeoff(root: etree._Element) -> None:
    """Moves the content of phase 31 to its places in a bill of quantities."""
    takeoff = next(root.iterfind("{*}QtyDeterm"))
    _rename(takeoff, "Award")
    project = _find(takeoff, "PrjInfo")
    if project is not None:
        takeoff.addprevious(project)
    bill = next(takeoff.iterfind("{*}BoQ"))
    guid, info = _find(bill, "RefBoQID"), _find(takeoff, "QtyDetermInfo")
    if guid is not None:
        _new(takeoff, 1 if info is None else 2, "AwardInfo").append(guid)
        _rename(guid, "BoQID")
    above = _new(bill, 0, "BoQInfo")
    for name in ("RefBoQName", "BoQBkdn", "CtlgAssign", "Ctlg"):
        above.extend(bill.findall(f"{{*}}{name}"))
    if info is not None:
        above.append(info)
    for path, name in NAMES.items():
        above, _, own = path.partition("/")
        for node in root.findall(f".//{{*}}{above}/{{*}}{name}"):
            _rename(node, own)
    for node in root.iterfind(".//{*}Item"):
        node[:] = sorted(node, key=_local)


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
    if own_phase != "31" and phase == "31":
        _to_takeoff(result)
    if own_phase == "31" and phase != "31":
        _from_takeoff(result)
    return result


def text(xml: str) -> str:
    """All texts, without what the versions write in different ways.

    That is white space, the elements within a text, and the request for a quantity
    (`QtySpec`), which version 3.1 leaves out if the quantity is free.
    """
    root = etree.fromstring(xml)
    for free in root.iterfind(".//{*}SubDescr[{*}QtyTBD]/{*}QtySpec"):
        free.text = None
    return "".join("".join(root.itertext()).split())
