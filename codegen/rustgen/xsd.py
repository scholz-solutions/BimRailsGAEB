"""The complex types of the official XSDs, and which of them are equal."""

from __future__ import annotations

import tomllib
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path

import xmlschema
from profiles import Entry, entries
from xmlschema.validators import (
    XsdAnyElement,
    XsdAttribute,
    XsdComplexType,
    XsdElement,
    XsdGroup,
    XsdSimpleType,
)

NUMBER_BASES = {"{http://www.w3.org/2001/XMLSchema}decimal"}
XML_NAMESPACE = "http://www.w3.org/XML/1998/namespace"
HINTS = tomllib.loads(Path(__file__).parent.with_name("hints.toml").read_text())


@dataclass(frozen=True)
class Leaf:
    """A simple value: text, a decimal or an element kept as XML."""

    kind: str  # "text", "number" or "xml"
    # The XSD facets the value must meet: maxLength, totalDigits, fractionDigits.
    facets: tuple[tuple[str, int], ...] = ()


@dataclass(frozen=True)
class Attr:
    name: str
    namespace: str
    kind: str
    field: str  # the name in the central model


@dataclass(frozen=True)
class Child:
    """An element particle. `node` is a Node or a Leaf."""

    name: str
    namespace: str
    node: Node | Leaf
    min: int
    max: int | None
    field: str  # the name in the central model; differs where a version renamed it

    @property
    def key(self) -> str:
        """The name in XML, qualified outside the XSD's own namespace."""
        return f"{{{self.namespace}}}{self.name}" if self.namespace else self.name

    @property
    def field_key(self) -> str:
        return f"{{{self.namespace}}}{self.field}" if self.namespace else self.field


@dataclass(frozen=True)
class Group:
    model: str
    min: int
    max: int | None
    items: tuple[Group | Child, ...]


@dataclass(eq=False)
class Node:
    """A complex type of one XSD."""

    name: str
    attrs: tuple[Attr, ...] = ()
    content: Group | None = None
    simple: Leaf | None = None
    key: int = -1


FACETS = ("maxLength", "totalDigits", "fractionDigits")


def facets(t: object) -> tuple[tuple[str, int], ...]:
    """The length and digit facets of a simple type, the nearest restriction first."""
    found: dict[str, int] = {}
    while t is not None:
        own = getattr(t, "facets", None) or {}
        for name in FACETS:
            facet = own.get(f"{{http://www.w3.org/2001/XMLSchema}}{name}")
            if facet is not None and name not in found:
                found[name] = int(facet.value)
        t = getattr(t, "base_type", None)
    return tuple(sorted(found.items()))


def leaf_kind(t: object) -> str:
    while t is not None:
        if getattr(t, "name", None) in NUMBER_BASES:
            return "number"
        t = getattr(t, "base_type", None)
    return "text"


# The elements whose XSD type derives from xs:decimal other than through
# xs:integer, by the type that holds them and their field name.
DECIMAL_FIELDS: set[tuple[str, str]] = set()


def decimal(t: object) -> bool:
    """Whether a type is a decimal: xs:decimal, but not an integer."""
    content = getattr(t, "content", None)
    if isinstance(t, XsdComplexType):
        t = content if isinstance(content, XsdSimpleType) else None
    while t is not None:
        name = getattr(t, "name", None) or ""
        if name.endswith("}integer"):
            return False
        if name in NUMBER_BASES:
            return True
        t = getattr(t, "base_type", None)
    return False


def type_name(t: object, owner: str, element: str) -> str:
    """A named type keeps its name; an anonymous one is named after its place."""
    name = getattr(t, "local_name", None)
    name = name.removeprefix("tg") if name else f"{owner}{element}"
    return HINTS["types"].get(name, name)


class Reader:
    """Turn the xmlschema components of one XSD into Nodes."""

    def __init__(self, schema: xmlschema.XMLSchema10) -> None:
        self.namespace = schema.target_namespace
        self.nodes: dict[int, Node] = {}

    def node(
        self, t: XsdComplexType | XsdSimpleType, owner: str, element: str
    ) -> Node | Leaf:
        if isinstance(t, XsdSimpleType):
            return Leaf(leaf_kind(t), facets(t))
        if t.local_name == "anyType":
            return Leaf("xml")
        if id(t) in self.nodes:
            return self.nodes[id(t)]
        content = t.content
        group = content if isinstance(content, XsdGroup) else None
        elements = group is not None and any(
            e.max_occurs != 0 for e in group.iter_elements()
        )
        if elements and t.mixed:
            return Leaf("xml")
        n = Node(type_name(t, owner, element))
        self.nodes[id(t)] = n
        attrs = [
            a
            for a in t.attributes.values()
            if isinstance(a, XsdAttribute) and a.local_name
        ]
        renamed = HINTS["names"].get(n.name, {})
        n.attrs = tuple(
            sorted(
                (
                    Attr(
                        a.local_name,
                        self.qualified(a),
                        leaf_kind(a.type),
                        renamed.get(f"@{a.local_name}", a.local_name),
                    )
                    for a in attrs
                ),
                key=lambda a: (a.namespace, a.name),
            )
        )
        if isinstance(content, XsdSimpleType):
            n.simple = Leaf(leaf_kind(content), facets(content))
        elif group is not None and elements:
            n.content = self.group(group, n.name)
        elif t.mixed:
            # Mixed content without child elements is text (tgISOCur from 3.3 on).
            n.simple = Leaf("text")
        return n

    def qualified(self, a: XsdAttribute) -> str:
        ns = a.target_namespace or ""
        return "" if ns == self.namespace or (not a.qualified and ns == "") else ns

    def group(self, g: XsdGroup, owner: str) -> Group:
        renamed = HINTS["names"].get(owner, {})
        items: list[Group | Child] = []
        for p in g:
            if p.max_occurs == 0:
                continue
            if isinstance(p, XsdGroup):
                inner = self.group(p, owner)
                if inner.items:
                    items.append(inner)
            elif isinstance(p, XsdAnyElement) and not isinstance(p, XsdElement):
                raise TypeError("wildcard in a GAEB type")
            else:
                items.append(self.child(p, owner, renamed))
        return Group(g.model, g.min_occurs, g.max_occurs, tuple(items))

    def child(self, p: XsdElement, owner: str, renamed: dict[str, str]) -> Child:
        """A child element: of a GAEB type, or foreign and kept as XML."""
        if p.target_namespace != self.namespace:
            return Child(
                p.local_name,
                p.target_namespace,
                Leaf("xml"),
                p.min_occurs,
                p.max_occurs,
                p.local_name,
            )
        node = self.node(p.type, owner, p.local_name)
        field = renamed.get(p.local_name, p.local_name)
        if decimal(p.type):
            DECIMAL_FIELDS.add((owner, field))
        return Child(p.local_name, "", node, p.min_occurs, p.max_occurs, field)


@dataclass
class Schema:
    xsd: Path
    entries: list[Entry]
    namespace: str
    root: Node
    nodes: list[Node]
    date: str | None  # the GAEBInfo/VersDate the XSD requires, if any
    name: str = ""  # the Rust name, set by `name_schemas`


def release(s: xmlschema.XMLSchema10) -> str | None:
    """The one value of GAEBInfo/VersDate, absent where the XSD leaves it open."""

    def child(parent: xmlschema.XsdElement, name: str) -> xmlschema.XsdElement:
        assert isinstance(parent.type, XsdComplexType)
        assert isinstance(parent.type.content, XsdGroup)
        found = next(
            e for e in parent.type.content.iter_elements() if e.local_name == name
        )
        assert isinstance(found, xmlschema.XsdElement)
        return found

    date = child(child(s.elements["GAEB"], "GAEBInfo"), "VersDate")
    values = getattr(date.type, "enumeration", None) or []
    assert len(values) <= 1, values
    return str(values[0]) if values else None


def load(files: Path) -> list[Schema]:
    by_xsd: dict[Path, list[Entry]] = defaultdict(list)
    for e in entries(files):
        by_xsd[e.xsd].append(e)
    schemas = []
    for xsd, es in sorted(
        by_xsd.items(), key=lambda kv: kv[0].relative_to(files).as_posix()
    ):
        s = xmlschema.XMLSchema10(str(xsd), validation="lax")
        r = Reader(s)
        root = r.node(s.elements["GAEB"].type, "", "GAEB")
        assert isinstance(root, Node)
        schemas.append(
            Schema(xsd, es, r.namespace, root, list(r.nodes.values()), release(s))
        )
    return schemas


def shallow(n: Node, key: dict[int, int]) -> tuple[object, ...]:
    def part(p: Group | Child) -> object:
        if isinstance(p, Group):
            return ("g", p.model, p.min, p.max, tuple(part(i) for i in p.items))
        target = p.node if isinstance(p.node, Leaf) else key[id(p.node)]
        return ("c", p.key, p.min, p.max, target)

    return (n.name, n.attrs, n.simple, part(n.content) if n.content else None)


def classify(nodes: list[Node]) -> None:
    """Give equal types the same key. Partition refinement allows cycles."""
    key = {id(n): 0 for n in nodes}
    count = 1
    while True:
        sigs: dict[tuple[object, ...], int] = {}
        new = {
            id(n): sigs.setdefault((key[id(n)], shallow(n, key)), len(sigs))
            for n in nodes
        }
        if len(sigs) == count:
            break
        key, count = new, len(sigs)
    for n in nodes:
        n.key = key[id(n)]


def schema_base(s: Schema) -> str:
    """Version and phase, or the family where one XSD holds several phases."""
    version = s.entries[0].version.replace(".", "")
    if len(s.entries) == 1:
        return f"V{version}X{s.entries[0].phase.replace('.', '_')}"
    return f"V{version}{s.entries[0].family}"


def name_schemas(schemas: list[Schema]) -> None:
    """A name per XSD; the date tells apart XSDs of the same phases."""
    count = Counter(schema_base(s) for s in schemas)
    for s in schemas:
        s.name = schema_base(s)
        if count[s.name] > 1 and s.date:
            s.name += "D" + s.date.replace("-", "")
    assert len({s.name for s in schemas}) == len(schemas)


def schema_ident(s: Schema) -> str:
    return s.name
