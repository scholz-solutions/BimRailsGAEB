"""Hypothesis strategy for GAEB documents that are valid by their XSD.

The schema is the only source: every element, attribute and value is drawn
from its declaration, independent of the model of the library.
"""

from collections.abc import Callable
from functools import cache
from typing import Any, TypeAlias

from hypothesis import reject
from hypothesis import strategies as st
from lxml import etree
from xmlschema.names import (
    XSD_FRACTION_DIGITS,
    XSD_ID,
    XSD_IDREF,
    XSD_INTEGER,
    XSD_TOTAL_DIGITS,
)
from xmlschema.validators import XsdElement, XsdGroup, XsdUnion

# Elements, groups, attributes and types of a schema. `Any`, because the
# annotations of xmlschema do not tell simple from complex types.
Component: TypeAlias = Any

# Longest text drawn unless it has the maximum length, places of the schema a
# document is made to contain, and elements after which no optional content is
# added.
MAX_TEXT = 12
MAX_PLACES = 20
MAX_ELEMENTS = 200
# Lists and tables nest without a limit; `read_str` allows 64 elements. Here is
# room for the required content of the last element.
MAX_DEPTH = 40
# How much of the optional content an element has, in tenths.
FILL = st.sampled_from([1, 1, 1, 8])

SIGNATURE = "{http://www.w3.org/2000/09/xmldsig#}Signature"

# All characters of XML 1.0; often those with a special meaning in XML.
TEXT = st.sampled_from("aB0&<>\"' \t\n\r\u00a0ä€😀") | st.characters(
    codec="utf-8",
    exclude_categories=["Cc", "Cs"],
    exclude_characters="\ufffe\uffff",
)
ASCII = st.characters(min_codepoint=0x20, max_codepoint=0x7E)
ZONE = st.sampled_from(["", "Z", "+01:00", "-14:00"])


def _is(simple: Component, name: str) -> bool:
    """Whether a type is the built-in type `name` or a restriction of it."""
    return simple.is_derived(simple.maps.types[name])


def _decimals(simple: Component) -> st.SearchStrategy[str]:
    """Numbers within the range and the digits of the type."""
    fraction = simple.get_facet(XSD_FRACTION_DIGITS)
    total = simple.get_facet(XSD_TOTAL_DIGITS)
    if fraction is not None:
        places = fraction.value
    else:
        places = 0 if _is(simple, XSD_INTEGER) else 3
    limit = 10 ** ((total.value if total is not None else 12) - places) - 1
    low = -limit if simple.min_value is None else simple.min_value
    high = limit if simple.max_value is None else simple.max_value
    numbers = st.integers(0, places).flatmap(lambda n: st.decimals(low, high, places=n))
    # Plain, with a plus sign, and with leading zeros.
    return st.builds(format, numbers, st.sampled_from(["f", "+f", "09f"]))


def _floats(simple: Component) -> st.SearchStrategy[str]:
    """Numbers in single precision; smaller ones would count as zero."""
    special = {"inf": "INF", "-inf": "-INF", "nan": "NaN"}
    # NaN is not within any range, but not every validator refuses it.
    ranged = simple.min_value is not None or simple.max_value is not None
    numbers = st.floats(width=32, allow_nan=not ranged, allow_subnormal=False)
    texts = st.builds(format, numbers, st.sampled_from(["", "E"]))
    return texts.map(lambda t: special.get(t.lower(), t)).filter(simple.is_valid)


VALUES: dict[str, Callable[[Component], st.SearchStrategy[str]]] = {
    "decimal": _decimals,
    "float": _floats,
    "date": lambda _: st.builds("{}{}".format, st.dates(), ZONE),
    "time": lambda _: st.builds("{}{}".format, st.times(), ZONE),
    "gYearMonth": lambda _: st.dates().map(lambda d: d.isoformat()[:7]),
}


@cache
def _values(simple: Component) -> st.SearchStrategy[str]:
    """Valid values of a simple type."""
    if isinstance(simple, XsdUnion):
        return st.one_of([_values(member) for member in simple.member_types])
    if simple.enumeration:
        return st.sampled_from([str(value) for value in simple.enumeration])
    if values := VALUES.get(simple.primitive_type.local_name):
        return values(simple)
    if simple.patterns:
        pattern = simple.patterns.patterns[0]
        texts = st.from_regex(pattern, fullmatch=True, alphabet=ASCII)
        return texts.filter(simple.is_valid)
    longest = simple.max_length
    if longest is None:
        return st.text(TEXT, max_size=MAX_TEXT)
    short = st.text(TEXT, max_size=min(MAX_TEXT, longest))
    return short | st.sampled_from("a😀").map(lambda c: c * longest)


def _content(declaration: Component) -> Component:
    """The group of the content of an element, or the type of its text."""
    kind = declaration.type
    return kind if kind.is_simple() else kind.content


def _parts(part: Component) -> list[Component]:
    """The parts of a group; the one part of an element is its group.

    The digital signature of version 3.1 is left out: the library does not
    support it on purpose.
    """
    if isinstance(part, XsdElement):
        group = _content(part)
        return [group] if isinstance(group, XsdGroup) else []
    return [p for p in part if p.max_occurs != 0 and p.name != SIGNATURE]


def _names(path: tuple[Component, ...]) -> tuple[str, ...]:
    """The names of the elements on a path, and of the attribute at its end."""
    return tuple(part.local_name for part in path if not isinstance(part, XsdGroup))


@cache
def places(root: Component) -> dict[tuple[str, ...], tuple[Component, ...]]:
    """The shortest path to every element and attribute of the schema, by names."""
    places = []
    seen = set()
    queue: list[tuple[Component, ...]] = [(root,)]
    for path in queue:
        part = path[-1]
        key = part.type if isinstance(part, XsdElement) else part
        if key in seen:
            continue
        seen.add(key)
        if isinstance(part, XsdElement):
            places += [(*path, a) for a in part.attributes.values()]
        children = [(*path, p) for p in _parts(part)]
        places += [p for p in children if isinstance(p[-1], XsdElement)]
        queue += children
    return {_names(path): path for path in reversed(places)}


class _Builder:
    """Draws one document with `document`; the other methods are its parts."""

    def __init__(self, draw: st.DrawFn, fixed: dict[str, str], prefix: str) -> None:
        self.draw = draw
        self.fixed = fixed
        self.prefix = prefix
        self.wanted: set[Component] = set()
        self.count = 0
        self.depth = 0
        self.ids: list[str] = []
        self.keys: set[tuple[str, str]] = set()
        self.references: list[tuple[etree._Element, str]] = []

    def document(
        self, root: Component, topics: list[tuple[str, ...]]
    ) -> etree._Element:
        # Purely random documents hardly get to the depths of the schema. So
        # some places are drawn first; the document contains each if it can.
        known = places(root)
        drawn = st.sampled_from(list(known.values()))
        count = self.draw(st.integers(0, MAX_PLACES))
        self.wanted = {part for _ in range(count) for part in self.draw(drawn)}
        for names in topics:
            starts = (names[:end] for end in range(len(names), 0, -1))
            self.wanted.update(next((known[n] for n in starts if n in known), ()))
        document = self.element(root)
        # Only the complete document has all IDs to refer to.
        for node, name in self.references:
            if not self.ids:
                reject()
            node.set(name, self.draw(st.sampled_from(self.ids)))
        return document

    def is_full(self) -> bool:
        """Whether to add only required content."""
        return self.count >= MAX_ELEMENTS or self.depth >= MAX_DEPTH

    def optional(self, fill: int) -> bool:
        """Whether to add optional content, in `fill` of ten cases."""
        return not self.is_full() and self.draw(st.integers(0, 9)) >= 10 - fill

    def take(self, part: Component) -> bool:
        """Whether a part is wanted, once."""
        wanted = part in self.wanted
        self.wanted.discard(part)
        return wanted

    def element(self, declaration: Component) -> etree._Element:
        self.count += 1
        node = etree.Element(
            declaration.name, nsmap={None: declaration.target_namespace}
        )
        # Some elements are almost complete, so that all of their parts meet.
        fill = self.draw(FILL)
        for name, attribute in declaration.attributes.items():
            if (
                self.take(attribute)
                or attribute.use == "required"
                or self.optional(fill)
            ):
                self.attribute(node, name, attribute.type)
        content = _content(declaration)
        if isinstance(content, XsdGroup):
            self.depth += 1
            for _ in range(self.occurrences(content, fill)):
                self.group(node, content, fill)
            self.depth -= 1
        else:
            node.text = self.fixed.get(declaration.local_name)
            if node.text is None:
                node.text = self.draw(_values(content))
        return node

    def attribute(self, node: etree._Element, name: str, simple: Component) -> None:
        if _is(simple, XSD_ID):
            value = f"{self.prefix}{len(self.ids)}"
            self.ids.append(value)
        elif _is(simple, XSD_IDREF):
            self.references.append((node, name))
            return
        else:
            values = _values(simple)
            if name in {"ID", "Key"}:
                # `xs:unique`
                values = values.filter(lambda v: (name, v.strip()) not in self.keys)
            value = self.draw(values)
            self.keys.add((name, value.strip()))
        node.set(name, value)

    def group(self, node: etree._Element, group: Component, fill: int) -> None:
        parts = _parts(group)
        if group.model == "choice" and parts:
            wanted = [p for p in parts if p in self.wanted]
            if self.is_full():
                wanted = wanted or parts[:1]
            parts = [self.draw(st.sampled_from(wanted or parts))]
        for part in parts:
            for _ in range(self.occurrences(part, fill)):
                if isinstance(part, XsdGroup):
                    self.group(node, part, fill)
                else:
                    node.append(self.element(part))

    def occurrences(self, part: Component, fill: int) -> int:
        count = max(part.min_occurs, self.take(part))
        limit = count + 2
        if part.max_occurs is not None:
            limit = min(limit, part.max_occurs)
        while count < limit and self.optional(fill):
            count += 1
        return count


@st.composite
def documents(
    draw: st.DrawFn,
    root: Component,
    fixed: dict[str, str],
    prefix: str = "id",
    topics: list[tuple[str, ...]] | None = None,
) -> etree._Element:
    """Documents of the schema with the element `root`.

    Args:
        draw: Set by Hypothesis.
        root: Declaration of the root element.
        fixed: Text of elements by name, for values the schema leaves open.
        prefix: Start of all IDs, to combine parts of several documents.
        topics: Places, by names, that the document contains as far as the
            schema knows them.
    """
    return _Builder(draw, fixed, prefix).document(root, topics or [])
