"""Hypothesis strategy for GAEB documents that are valid by their XSD.

Every element, attribute and value is drawn from its declaration in the schema,
independently of the model of the library.
"""

from collections.abc import Callable
from functools import cache
from typing import Any, TypeAlias

from gaeb_schemas import Edition, Schemas
from hypothesis import reject
from hypothesis import strategies as st
from lxml import etree
from xmlschema.names import (
    XSD_FRACTION_DIGITS,
    XSD_ID,
    XSD_IDREF,
    XSD_INTEGER,
    XSD_NCNAME,
    XSD_TOTAL_DIGITS,
)
from xmlschema.validators import XsdElement, XsdGroup, XsdUnion

# An element, group, attribute or type of a schema. It is `Any` because the
# annotations of xmlschema do not distinguish simple and complex types.
Component: TypeAlias = Any

# Length of random texts. Some texts have the maximum length of the schema instead.
MAX_TEXT = 12
# How many places of the schema are picked for the document to contain.
MAX_PLACES = 20
# Beyond this many elements, only required content is added.
MAX_ELEMENTS = 200
# Beyond this depth, only required content is added. Lists and tables can nest
# without limit, but `from_xml` accepts at most 64 levels.
MAX_DEPTH = 40
# How much of its optional content an element gets, in tenths.
FILL = st.sampled_from([1, 1, 1, 8])

# Largest everyday quantity or price.
EVERYDAY = 250
# The elements that references are meant for. The schema allows any identifier.
TARGETS = {
    "RefLotNo": "BoQCtgy",
    "RefItem": "Item",
    "BoQItemRef": "Item",
    "BoQCtgyRef": "BoQCtgy",
    "CostElementRef": "CostElement",
    "CategoryElementRef": "CategoryElement",
    "DimensionElementRef": "DimensionElement",
    "ConsortiumMemberRef": "ConsortiumMember",
    "Quotation": "Kind",
}

SIGNATURE = "{http://www.w3.org/2000/09/xmldsig#}Signature"

# All characters of XML 1.0, with a preference for those with a special meaning.
TEXT = st.sampled_from("aB0&<>\"' \t\n\r\u00a0ä€😀") | st.characters(
    codec="utf-8",
    exclude_categories=["Cc", "Cs"],
    exclude_characters="\ufffe\uffff",
)
NAME = r"[A-Za-z_][A-Za-z0-9_.-]*"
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
    # Mostly everyday numbers, whose products and sums stay within the limits.
    usual = (max(low, min(0, high)), min(high, EVERYDAY))
    ranges = st.sampled_from([usual, usual, usual, (low, high)])
    numbers = st.tuples(ranges, st.integers(0, places)).flatmap(
        lambda drawn: st.decimals(*drawn[0], places=drawn[1])
    )
    # Plain, with a plus sign, and with leading zeros.
    return st.builds(format, numbers, st.sampled_from(["f", "+f", "09f"]))


def _floats(simple: Component) -> st.SearchStrategy[str]:
    """Numbers in single precision, without subnormal ones, which may become zero."""
    special = {"inf": "INF", "-inf": "-INF", "nan": "NaN"}
    # NaN is outside of every range, but some validators accept it.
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
        # The pattern of names contains all letters of Unicode, which is slow.
        is_name = _is(simple, XSD_NCNAME)
        pattern = NAME if is_name else simple.patterns.patterns[0]
        texts = st.from_regex(pattern, fullmatch=True, alphabet=ASCII)
        return texts.filter(simple.is_valid)
    longest = simple.max_length
    if longest is None:
        return st.text(TEXT, max_size=MAX_TEXT)
    short = st.text(TEXT, max_size=min(MAX_TEXT, longest))
    return short | st.sampled_from("a😀").map(lambda c: c * longest)


def _content(declaration: Component) -> Component:
    """The group of an element's content, or the type of its text."""
    kind = declaration.type
    return kind if kind.is_simple() else kind.content


def _parts(part: Component) -> list[Component]:
    """The parts of a group. An element has one part, the group of its content.

    The digital signature of version 3.1 is left out, because the library
    deliberately does not support it.
    """
    if isinstance(part, XsdElement):
        group = _content(part)
        return [group] if isinstance(group, XsdGroup) else []
    return [p for p in part if p.max_occurs != 0 and p.name != SIGNATURE]


@cache
def _places(root: Component) -> list[tuple[Component, ...]]:
    """The shortest path to every element and attribute of the schema."""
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
    return places


class _Builder:
    """Draws one document. The entry point is `document`.

    `fixed` has the text of elements by name, for values the schema leaves open.
    """

    def __init__(self, draw: st.DrawFn, fixed: dict[str, str]) -> None:
        self.draw = draw
        self.fixed = fixed
        self.wanted: set[Component] = set()
        self.count = 0
        self.depth = 0
        self.ids: dict[str, etree._Element] = {}
        self.keys: set[tuple[str, str]] = set()
        self.references: list[tuple[etree._Element, str]] = []

    def document(self, root: Component) -> etree._Element:
        # Purely random documents rarely reach the deep parts of the schema. So
        # some places are picked first, and the document contains them if it can.
        place = st.sampled_from(_places(root))
        count = self.draw(st.integers(0, MAX_PLACES))
        self.wanted = {part for _ in range(count) for part in self.draw(place)}
        document = self.element(root)
        # References are filled in at the end, when all IDs exist.
        for node, name in self.references:
            node.set(name, self.draw(st.sampled_from(self.targets(node))))
        return document

    def targets(self, node: etree._Element) -> list[str]:
        """The identifiers that a reference may have."""
        # What a bill of quantities refers to is in the same bill. Only the markups
        # among the items for master agreements refer to such an item.
        bill = next(node.iterancestors("{*}BoQ"), None)
        group = next(node.iterancestors("{*}MastAgrItems"), None)
        near = {
            id: etree.QName(it).localname
            for id, it in self.ids.items()
            if (bill is None or it is bill or bill in it.iterancestors("{*}BoQ"))
            and next(it.iterancestors("{*}MastAgrItems"), group) is group
        }
        if not near:
            reject()
        kind = TARGETS.get(etree.QName(node).localname)
        ids = [id for id, own in near.items() if own == kind]
        if not ids or self.draw(st.integers(0, 9)) == 0:
            return list(near)
        return ids

    def is_full(self) -> bool:
        """Whether only required content may still be added."""
        return self.count >= MAX_ELEMENTS or self.depth >= MAX_DEPTH

    def optional(self, fill: int) -> bool:
        """Whether to add optional content: yes in `fill` out of ten cases."""
        return not self.is_full() and self.draw(st.integers(0, 9)) >= 10 - fill

    def take(self, part: Component) -> bool:
        """Whether a part is still wanted. Only the first call returns true."""
        wanted = part in self.wanted
        self.wanted.discard(part)
        return wanted

    def element(self, declaration: Component) -> etree._Element:
        self.count += 1
        node = etree.Element(
            declaration.name, nsmap={None: declaration.target_namespace}
        )
        # Some elements are almost complete, so that all their parts occur together.
        fill = self.draw(FILL)
        for name, attribute in declaration.attributes.items():
            if (
                self.take(attribute)
                or attribute.use == "required"
                # The schema allows a period of payment without any information.
                or declaration.local_name == "CashDiscDays"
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
            value = f"id{len(self.ids)}"
            self.ids[value] = node
        elif _is(simple, XSD_IDREF):
            self.references.append((node, name))
            return
        else:
            values = _values(simple)
            if name == "start":
                # The schema allows any text for the first number of a list.
                values |= st.integers(0, 99).map(str)
            if name in {"ID", "Key"}:
                # The schema requires these to be unique (`xs:unique`).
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
    draw: st.DrawFn, schemas: Schemas, edition: Edition, phase: str
) -> etree._Element:
    """Files of a version and phase."""
    root = schemas.load(edition, phase).root
    return _Builder(draw, edition.header(phase)).document(root)
