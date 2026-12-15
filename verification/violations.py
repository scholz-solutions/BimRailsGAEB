"""Deliberate XSD violations derived from the declaration behind each node.

Each candidate breaks one constraint of XSD 1.0 Part 1 (occurrence, attribute
use, element-only content, ID/IDREF) or one facet of Part 2 §4.3 and names the
start tag where a validator detects it. Whether the result is invalid is left
to System.Xml; xmlschema only maps nodes to their declarations.
"""

import xml.parsers.expat
from collections.abc import Callable
from copy import deepcopy
from decimal import Decimal, InvalidOperation
from io import BytesIO
from itertools import pairwise
from typing import Any, NamedTuple, cast

import xmlschema
from branches import Component
from lxml import etree as ET
from xmlschema import names

Declarations = dict[ET._Element, Component]
# Apply a violation to a copy of the tree and return the document-order
# indexes of the start tags where a validator may detect it.
Change = Callable[[ET._Element], list[int]]

FACETS = {
    "enumeration": names.XSD_ENUMERATION,
    "pattern": names.XSD_PATTERN,
    "length": names.XSD_LENGTH,
    "minLength": names.XSD_MIN_LENGTH,
    "maxLength": names.XSD_MAX_LENGTH,
    "totalDigits": names.XSD_TOTAL_DIGITS,
    "fractionDigits": names.XSD_FRACTION_DIGITS,
    "minInclusive": names.XSD_MIN_INCLUSIVE,
    "maxInclusive": names.XSD_MAX_INCLUSIVE,
    "minExclusive": names.XSD_MIN_EXCLUSIVE,
    "maxExclusive": names.XSD_MAX_EXCLUSIVE,
}


# Lexical spaces that accept any string before facets apply.
TEXTUAL = {"string", "anyURI", "QName", "NOTATION"}
# Longer length limits are effectively unbounded; their values are not tested.
LONGEST = 10_000


class Violation(NamedTuple):
    """One broken constraint; nodes are addressed by document order."""

    kind: str
    change: Change


def declarations(model: xmlschema.XMLSchema10, root: ET._Element) -> Declarations:
    found: Declarations = {}

    def hook(node: Any, decl: Component) -> bool:  # noqa: ANN401
        found[node] = decl
        return False

    # xmlschema accepts lxml elements; its annotations name only ElementTree.
    model.is_valid(cast("Any", root), validation_hook=hook)
    return found


def simple(t: Component) -> Component | None:
    if t.is_simple():
        return t
    return t.content if t.has_simple_content() else None


def facet(t: Component, name: str) -> Component | None:
    get = getattr(t, "get_facet", None)
    return None if get is None else get(FACETS[name])


def bound(t: Component, name: str) -> Decimal | None:
    found = facet(t, name)
    if found is None:
        return None
    try:
        return Decimal(str(found.value))
    except InvalidOperation:
        return None


def lexical(t: Component, value: str) -> dict[str, list[str]]:
    """Candidate values that each target one facet or the primitive type."""
    v = value.strip()
    out: dict[str, list[str]] = {}
    if t.enumeration:
        out["enumeration"] = [f"{v}x", f"x{v}", "", "-"]
    elif t.patterns:
        out["pattern"] = ["", "!", f"{v}!", f"!{v}", f"{v}ä", v[:-1]]
    out.update(lengths(t, v))
    digits = facet(t, "totalDigits")
    if digits is not None:
        out["totalDigits"] = ["1" * (digits.value + 1)]
    fraction = facet(t, "fractionDigits")
    if fraction is not None:
        out["fractionDigits"] = ["0." + "1" * (fraction.value + 1)]
    out.update(ranges(t))
    primitive = getattr(t, "primitive_type", None)
    if primitive is not None and primitive.local_name not in TEXTUAL:
        out["type"] = [f"x{v}", f"{v}x"]
    return out


def lengths(t: Component, v: str) -> dict[str, list[str]]:
    """Values one character beyond a length facet (XSD 1.0 Part 2 §§4.3.1-4.3.3)."""
    out = {}
    for name, longer, shorter in (
        ("length", True, True),
        ("minLength", False, True),
        ("maxLength", True, False),
    ):
        found = facet(t, name)
        if found is None or found.value > LONGEST:
            continue
        limit = int(found.value)
        values = []
        if longer:
            values.append(((v or "a") * (limit + 1))[: limit + 1])
        if shorter and limit > 0:
            values.append((v * limit)[: limit - 1])
        out[name] = values
    return out


def ranges(t: Component) -> dict[str, list[str]]:
    out = {}
    for name, step in (
        ("minInclusive", -1),
        ("maxInclusive", 1),
        ("minExclusive", 0),
        ("maxExclusive", 0),
    ):
        limit = bound(t, name)
        if limit is not None:
            out[name] = [str(limit + step)]
    return out


def invalid(t: Component, values: list[str]) -> list[str]:
    return [v for v in dict.fromkeys(values) if not t.is_valid(v)]


def offsets(raw: bytes) -> list[tuple[int, int]]:
    """Line and column of each start tag, read with expat (independent of libxml2)."""
    starts: list[int] = []
    parser = xml.parsers.expat.ParserCreate()
    parser.StartElementHandler = lambda *_: starts.append(parser.CurrentByteIndex)
    parser.ParseFile(BytesIO(raw))
    result = []
    line, column, previous = 1, 1, 0
    for start in starts:
        # Count incrementally: start tags come in increasing byte order and
        # each slice begins and ends at a character boundary ("<").
        newlines = raw.count(b"\n", previous, start)
        if newlines:
            line += newlines
            previous = raw.rfind(b"\n", previous, start) + 1
            column = 1
        column += len(raw[previous:start].decode())
        previous = start
        result.append((line, column))
    return result


class Planner:
    """Enumerate violations of a schema-valid tree by kind."""

    def __init__(self, root: ET._Element, found: Declarations) -> None:
        self.root = root
        self.found = found
        self.order = {n: i for i, n in enumerate(root.iter("*"))}
        self.kinds: dict[str, list[Violation]] = {}

    def add(self, kind: str, change: Change) -> None:
        self.kinds.setdefault(kind, []).append(Violation(kind, change))

    def at(self, root: ET._Element, node: ET._Element) -> ET._Element:
        return next(n for i, n in enumerate(root.iter("*")) if i == self.order[node])

    def plan(self) -> dict[str, list[Violation]]:
        for node, decl in self.found.items():
            self.values(node, decl)
            self.attributes(node, decl)
            self.content(node, decl)
        self.identities()
        return self.kinds

    def values(self, node: ET._Element, decl: Component) -> None:
        t = simple(decl.type)
        if t is None or decl.fixed is not None:
            return
        for kind, candidates in lexical(t, node.text or "").items():
            for value in invalid(t, candidates):
                self.add(kind, self.text(node, value))

    def text(self, node: ET._Element, value: str) -> Change:
        def change(root: ET._Element) -> list[int]:
            self.at(root, node).text = value
            return [self.order[node]]

        return change

    def attribute(self, node: ET._Element, name: str, value: str | None) -> Change:
        def change(root: ET._Element) -> list[int]:
            target = self.at(root, node)
            if value is None:
                del target.attrib[name]
            else:
                target.set(name, value)
            return [self.order[node]]

        return change

    def attributes(self, node: ET._Element, decl: Component) -> None:
        for name, attr in decl.attributes.items():
            value = node.get(name) if isinstance(name, str) else None
            if value is None:
                continue
            if attr.use == "required":
                self.add("required attribute", self.attribute(node, name, None))
            if attr.fixed is not None or attr.type.local_name in {"ID", "IDREF"}:
                continue
            for kind, candidates in lexical(attr.type, value).items():
                for bad in invalid(attr.type, candidates):
                    self.add(f"attribute {kind}", self.attribute(node, name, bad))

    def content(self, node: ET._Element, decl: Component) -> None:
        t = decl.type
        if t.is_complex() and t.is_element_only():
            self.add("element-only content", self.text(node, "x"))
        counts: dict[object, list[ET._Element]] = {}
        for child in node:
            counts.setdefault(child.tag, []).append(child)
        for siblings in counts.values():
            child_decl = self.found.get(siblings[0])
            if child_decl is None:
                continue
            if child_decl.min_occurs and len(siblings) == child_decl.min_occurs:
                self.add("minOccurs", self.remove(siblings[-1]))
            if child_decl.max_occurs is not None and (
                len(siblings) == child_decl.max_occurs
            ):
                self.add("maxOccurs", self.repeat(siblings[-1]))

    def remove(self, node: ET._Element) -> Change:
        def change(root: ET._Element) -> list[int]:
            target = self.at(root, node)
            parent = target.getparent()
            assert parent is not None
            after = target.getnext()
            parent.remove(target)
            # The next sibling is not expected, or the parent ends too early.
            places = [n for n in (after, parent) if n is not None]
            index = {n: i for i, n in enumerate(root.iter("*"))}
            return [index[n] for n in places if isinstance(n, ET._Element)]

        return change

    def repeat(self, node: ET._Element) -> Change:
        def change(root: ET._Element) -> list[int]:
            target = self.at(root, node)
            copy = deepcopy(target)
            copy.tail = None
            target.addnext(copy)
            index = {n: i for i, n in enumerate(root.iter("*"))}
            return [index[copy]]

        return change

    def identities(self) -> None:
        typed = [
            (node, name, kind)
            for node, decl in self.found.items()
            for name, attr in decl.attributes.items()
            if isinstance(name, str)
            and node.get(name) is not None
            and (kind := attr.type.local_name) in {"ID", "IDREF"}
        ]
        ids = [(n, a) for n, a, k in typed if k == "ID"]
        # XSD 1.0 Part 1 §3.3.4 Validation Root Valid (ID/IDREF).
        for (first, name), (later, other) in pairwise(ids):
            self.add("duplicate ID", self.attribute(later, other, first.get(name)))
        taken = {n.get(a) for n, a in ids}
        unknown = "missing"
        while unknown in taken:
            unknown += "x"
        for node, name, kind in typed:
            if kind == "IDREF":
                self.add("dangling IDREF", self.attribute(node, name, unknown))


def plan(model: xmlschema.XMLSchema10, root: ET._Element) -> dict[str, list[Violation]]:
    return Planner(root, declarations(model, root)).plan()
