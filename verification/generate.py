"""Walk the official schema graph. Sample lexical values from its facets and public files."""

from collections import Counter, defaultdict
from collections.abc import Callable, Iterable, Iterator
from functools import lru_cache
from itertools import count
from string import printable
from typing import Protocol, TypeVar

import branches
import reach
import xmlschema
from branches import Component, Plan
from hypothesis import strategies as st
from lxml import etree as ET
from profiles import Entry

T = TypeVar("T")
Options = tuple[str, ...] | st.SearchStrategy[str]
Pick = Callable[[Options], str]
# An xsi:type replacement and whether it is written into the instance.
Overrides = dict[Component, tuple[Component, bool]]


def present(value: T | None) -> T:
    """The value of a lookup the document is known to contain."""
    assert value is not None
    return value


Sample = tuple[Plan, Overrides]


class Draw(Protocol):
    """Hypothesis `data.draw` passed into helpers."""

    def __call__(self, strategy: st.SearchStrategy[T], /) -> T: ...


vocabulary: defaultdict[str | None, Counter[str]] = defaultdict(Counter)


def collect(trees: Iterable[ET._ElementTree]) -> None:
    for tree in trees:
        for node in tree.iter("*"):
            if not len(node) and node.text and len(node.text) < 100:
                vocabulary[ET.QName(node).localname][node.text] += 1
                vocabulary[None][node.text] += 1
            if style := node.get("style"):
                vocabulary["@style"][style] += 1


def styles() -> Options:
    """Style values of the publishers' files: tgAttStyle leaves its values to
    the property table of the Fachdokumentation."""
    return tuple(v for v, _ in vocabulary["@style"].most_common(10))


@lru_cache(maxsize=1024)
def values(t: Component, name: str) -> Options:
    if t.enumeration:
        return tuple(map(str, t.enumeration))
    samples = vocabulary[None].most_common(50) + vocabulary[name].most_common(10)
    candidates = tuple(dict.fromkeys(s for s, _ in samples if t.is_valid(s)))
    if not candidates:
        more = vocabulary[t.primitive_type.local_name.capitalize()]
        candidates = tuple(s for s in ["", *more] if t.is_valid(s))
    if not candidates:
        generator = st.from_regex(
            t.patterns.patterns[0], fullmatch=True, alphabet=printable.rstrip("\v\f")
        )
        return generator.filter(t.is_valid)
    return candidates


class Builder:
    """Instantiate schema declarations with values chosen by `pick`."""

    def __init__(self, row: Entry, pick: Pick) -> None:
        self.version = row.version
        self.phase = row.phase
        self.ns = row.namespace
        self.family = row.family
        self.pick = pick
        self.ids: Iterator[object] = count(1)
        self.overrides: Overrides = {}

    def literal(self, decl: Component) -> str:
        if decl.fixed is not None:
            return str(decl.fixed)
        if decl.local_name == "Version":
            return self.version
        if decl.local_name == "DP" and decl.type.is_valid(self.phase):
            return self.phase
        t = decl.type if decl.type.is_simple() else decl.type.content
        if t.local_name == "ID":
            return f"id{next(self.ids)}"
        if t.local_name == "IDREF":
            return "id1"
        own = styles() if decl.local_name == "style" else ()
        return self.pick(own or values(t, decl.local_name))

    def children(
        self, group: Component, ancestors: tuple[Component, ...]
    ) -> list[ET._Element]:
        if not group.min_occurs:
            return []
        parts = [part for part in group if part.max_occurs != 0]
        if group.model == "choice":
            # Prefer terminating branches in the recursive BoQ/description types.
            parts.sort(
                key=lambda c: (
                    getattr(c, "type", None) in ancestors,
                    c.min_occurs,
                )
            )
            for part in parts:
                try:
                    nodes = self.expand(part, ancestors)
                    return nodes * int(group.min_occurs)
                except ValueError:
                    pass
            raise ValueError(group)
        return [
            child
            for _ in range(group.min_occurs)
            for part in parts
            for child in self.expand(part, ancestors)
        ]

    def expand(
        self, part: Component, ancestors: tuple[Component, ...]
    ) -> list[ET._Element]:
        if isinstance(part, xmlschema.validators.XsdGroup):
            return self.children(part, ancestors)
        required = part.local_name == self.family and len(ancestors) == 1
        return [
            self.node(part, ancestors)
            for _ in range(max(int(required), part.min_occurs))
        ]

    def node(
        self, decl: Component, ancestors: tuple[Component, ...] = ()
    ) -> ET._Element:
        if decl.type in ancestors:
            raise ValueError("recursive branch")
        node = self.element(decl)
        t = decl.type
        if t.is_simple() or t.has_simple_content():
            node.text = self.literal(decl)
        elif t.content is not None:
            node.extend(self.children(t.content, (*ancestors, t)))
        return node

    def alternate(
        self, decl: Component, ancestors: tuple[Component, ...]
    ) -> ET._Element:
        t, dynamic = self.overrides[decl]
        sample = reach.as_type(decl, t)
        plan = branches.plans(branches.paths(sample))[0]
        result = branches.node(self, plan, (sample,), ancestors)
        if dynamic:
            result.set(reach.XSI_TYPE, t.local_name)
        return result

    def element(self, decl: Component) -> ET._Element:
        node = ET.Element(decl.name, nsmap={None: self.ns})
        for name, attr in decl.attributes.items():
            if attr.use == "required":
                node.set(name, self.literal(attr))
        return node


def plans(schema: xmlschema.XMLSchema10, entry: Component) -> Iterator[Sample]:
    paths = list(branches.paths(entry))
    complete = branches.plans(paths)
    for plan in complete:
        yield plan, {}
    by_decl = {path[-1]: path for path in paths}
    seen: set[Component] = set()
    for decl, path in by_decl.items():
        for member in getattr(decl.type, "member_types", ()):
            if member.enumeration and member not in seen:
                seen.add(member)
                yield branches.plans([path])[0], {decl: (member, False)}
    _, attrs = reach.declarations(entry)
    for decl, t in reach.alternatives(schema, by_decl.keys(), attrs):
        yield (
            next(plan for plan in complete if by_decl[decl] in plan),
            {decl: (t, True)},
        )
