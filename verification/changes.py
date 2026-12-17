"""Several changes, insertions and removals, and the differences they make.

The expected differences follow the documented contract of
Document.differences, computed with lxml: attributes, nonblank text nodes and
empty elements, each by a path with one-based indices among siblings of the
same name, compared as two maps.
"""

from collections.abc import Iterator
from copy import deepcopy

from canonical import XML_SPACE
from generate import Draw
from hypothesis import strategies as st
from lxml import etree as ET

Expected = list[tuple[str, str | None, str | None]]


def attributes(node: ET._Element) -> Iterator[tuple[str, object]]:
    for key, value in node.attrib.items():
        name = ET.QName(key)
        yield (
            (f"@{{{name.namespace}}}{name.localname}" if name.namespace else f"@{key}"),
            value,
        )


def texts(node: ET._Element) -> Iterator[tuple[ET._Element | None, str | None]]:
    """Each child with the text before it, and the text after the last."""
    text = node.text
    for child in node:
        yield child, text
        text = child.tail
    yield None, text


def members(node: ET._Element, namespace: str) -> Iterator[tuple[str, object]]:
    """Path segments of an element's attributes, texts and child elements."""
    yield from attributes(node)
    count = 0
    counts: dict[str, int] = {}
    for child, text in texts(node):
        if text and text.strip(XML_SPACE):
            count += 1
            yield f"text()[{count}]", text
        if child is not None and isinstance(child.tag, str):
            name = ET.QName(child)
            key = name.localname if name.namespace == namespace else str(child.tag)
            counts[key] = counts.get(key, 0) + 1
            yield f"{key}[{counts[key]}]", child


def leaves(node: ET._Element, namespace: str, path: str) -> Iterator[tuple[str, str]]:
    found = list(members(node, namespace))
    if not found:
        yield path, ""
    for segment, value in found:
        if isinstance(value, ET._Element):
            yield from leaves(value, namespace, f"{path}/{segment}")
        else:
            yield f"{path}/{segment}", str(value)


def expected(before: bytes, after: bytes) -> Expected:
    old_root, new_root = ET.fromstring(before), ET.fromstring(after)
    namespace = str(ET.QName(old_root).namespace)
    old = dict(leaves(old_root, namespace, "/GAEB[1]"))
    new = dict(leaves(new_root, namespace, "/GAEB[1]"))
    return sorted(
        (path, old.get(path), new.get(path))
        for path in old.keys() | new.keys()
        if old.get(path) != new.get(path)
    )


def fixed(root: ET._Element) -> set[ET._Element]:
    """Elements that carry the document's identity, with their ancestors.

    Version, release and phase identify the profile; test_contradictions
    covers changes to them.
    """
    found: set[ET._Element] = {root}
    for node in (
        *root.iterfind("{*}GAEBInfo/{*}Version"),
        *root.iterfind("{*}GAEBInfo/{*}VersDate"),
        *root.iterfind("{*}*/{*}DP"),
    ):
        found.update((node, *node.iterancestors()))
    return found


def change(root: ET._Element, draw: Draw) -> str | None:
    """Change a leaf text or an attribute."""
    keep = fixed(root)
    texts = [
        (n, None)
        for n in root.iter("*")
        if not len(n) and n.text and n.text.strip(XML_SPACE) and n not in keep
    ]
    attributes = [(n, str(key)) for n in root.iter("*") for key in n.attrib]
    options = texts + attributes
    if not options:
        return None
    node, attribute = draw(st.sampled_from(options))
    before = node.text if attribute is None else node.get(attribute)
    text = st.characters(codec="utf-8", min_codepoint=32, max_codepoint=0xFFFD)
    after = draw(
        st.text(text, min_size=1).filter(lambda v: v.strip(XML_SPACE) and v != before)
    )
    if attribute is None:
        node.text = after
    else:
        node.set(attribute, after)
    return "changed"


def movable(root: ET._Element) -> list[ET._Element]:
    keep = fixed(root)
    return [n for n in root.iter("*") if n not in keep and n.getparent() is not None]


def insert(root: ET._Element, draw: Draw) -> str | None:
    """Insert a copy of an element among its siblings."""
    options = movable(root)
    if not options:
        return None
    node = draw(st.sampled_from(options))
    parent = node.getparent()
    assert parent is not None
    copy = deepcopy(node)
    copy.tail = node.tail
    parent.insert(draw(st.integers(0, len(parent))), copy)
    return "inserted"


def remove(root: ET._Element, draw: Draw) -> str | None:
    """Remove an element and keep the text that follows it."""
    options = movable(root)
    if not options:
        return None
    node = draw(st.sampled_from(options))
    parent = node.getparent()
    assert parent is not None
    previous = node.getprevious()
    tail = node.tail or ""
    if previous is not None:
        previous.tail = (previous.tail or "") + tail
    else:
        parent.text = (parent.text or "") + tail
    parent.remove(node)
    return "removed"


EDITS = (change, insert, remove)
