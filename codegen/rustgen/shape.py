"""The fields of one XSD type: attributes, text and child elements in XSD order."""

from __future__ import annotations

import re
from dataclasses import dataclass, field

from rustgen.xsd import Child, Group, Leaf, Node

RUST_KEYWORDS = {
    "as", "break", "const", "continue", "crate", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod",
    "move", "mut", "pub", "ref", "return", "self", "static", "struct", "super",
    "trait", "true", "type", "unsafe", "use", "where", "while", "async",
    "await", "dyn", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen",
}  # fmt: skip


def snake(name: str) -> str:
    name = name.replace("-", "_").replace("BoQ", "Boq")
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", name)
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", s).lower()
    s = re.sub(r"_+", "_", s).strip("_")
    return f"{s}_" if s in RUST_KEYWORDS else s


def camel(name: str) -> str:
    parts = re.split(r"[_\-.]", name)
    return "".join(p[:1].upper() + p[1:] for p in parts if p)


def rust_str(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


# --- Fields ------------------------------------------------------------------


@dataclass
class Field:
    """A field of a generated struct: an attribute, the text or child elements."""

    key: (
        str  # attribute "@name", text "#value", or the child's key in the central model
    )
    name: str  # element or attribute name in XML
    namespace: str
    target: str  # "text", "number", "xml" or a central type name
    many: bool = False
    ident: str = ""  # the name in the central model
    xml_key: str = ""  # the child's key in XML
    facets: tuple[tuple[str, int], ...] = ()  # of a simple value

    def __post_init__(self) -> None:
        self.ident = self.ident or self.name
        self.xml_key = self.xml_key or self.key


@dataclass
class Shape:
    attrs: list[Field] = field(default_factory=list)
    value: Field | None = None
    flat: dict[str, Field] = field(default_factory=dict)
    items: dict[str, Field] | None = None
    order: list[str] = field(
        default_factory=list
    )  # flat keys and "*items" in XSD order


def repeated(p: Group | Child) -> bool:
    return p.max is None or p.max > 1


def target(c: Child) -> str:
    return c.node.kind if isinstance(c.node, Leaf) else c.node.name


def leaf_facets(c: Child) -> tuple[tuple[str, int], ...]:
    return c.node.facets if isinstance(c.node, Leaf) else ()


def members(g: Group) -> list[Child]:
    out: list[Child] = []
    for p in g.items:
        out.extend(members(p) if isinstance(p, Group) else [p])
    return out


INF = 2**31


def most(p: Group | Child, key: str) -> int:
    """How often the element `key` can occur at most in particle p."""
    if isinstance(p, Child):
        inner = 1 if p.field_key == key else 0
    else:
        counts = [most(i, key) for i in p.items]
        inner = sum(counts) if p.model == "sequence" else max(counts, default=0)
    return min(INF, inner * (INF if p.max is None else p.max))


def least(p: Group | Child, key: str) -> int:
    """How often the element `key` must occur at least in particle p."""
    if isinstance(p, Child):
        inner = 1 if p.field_key == key else 0
    else:
        counts = [least(i, key) for i in p.items]
        inner = sum(counts) if p.model == "sequence" else min(counts, default=0)
    return inner * p.min


def nullable(p: Group | Child) -> bool:
    """Whether particle p may be empty."""
    if p.min == 0 or isinstance(p, Child):
        return p.min == 0
    inner = [nullable(i) for i in p.items]
    return all(inner) if p.model == "sequence" else any(inner) or not inner


def keys(p: Group | Child) -> list[str]:
    """The element keys inside particle p, in document order."""
    if isinstance(p, Child):
        return [p.field_key]
    return [k for i in p.items for k in keys(i)]


def choices(p: Group | Child) -> list[list[str]]:
    """The choices that must be answered: the keys of each required choice no
    single element of which is itself required."""
    if isinstance(p, Child) or p.min == 0:
        return []
    if p.model == "sequence":
        return [c for i in p.items for c in choices(i)]
    return [] if nullable(p) else [keys(p)]


class ShapeBuilder:
    """Collect the fields of one type from its content model."""

    def __init__(self, n: Node) -> None:
        self.n = n
        self.sh = Shape()
        self.sh.attrs = [
            Field(
                "@" + a.namespace + a.field, a.name, a.namespace, a.kind, ident=a.field
            )
            for a in n.attrs
        ]
        if n.simple:
            self.sh.value = Field("#value", "", "", n.simple.kind)

    def items(self, g: Group) -> None:
        if self.sh.items is not None:
            raise ValueError(f"{self.n.name}: two repeated groups")
        self.sh.items = {}
        for c in members(g):
            f = self.sh.items.setdefault(
                c.field_key,
                Field(
                    c.field_key,
                    c.name,
                    c.namespace,
                    target(c),
                    many=True,
                    ident=c.field,
                    xml_key=c.key,
                    facets=leaf_facets(c),
                ),
            )
            if f.target != target(c):
                raise ValueError(f"{self.n.name}/{c.key}: two types in one XSD")
        self.sh.order.append("*items")

    def child(self, p: Child) -> None:
        old = self.sh.flat.get(p.field_key)
        if old is not None:
            if old.target != target(p):
                raise ValueError(f"{self.n.name}/{p.key}: two types in one XSD")
            return
        assert self.n.content is not None
        many = most(self.n.content, p.field_key) > 1
        self.sh.flat[p.field_key] = Field(
            p.field_key,
            p.name,
            p.namespace,
            target(p),
            many,
            ident=p.field,
            xml_key=p.key,
            facets=leaf_facets(p),
        )
        self.sh.order.append(p.field_key)

    def walk(self, g: Group) -> None:
        for p in g.items:
            if isinstance(p, Child):
                self.child(p)
            elif repeated(p):
                self.items(p)
            else:
                self.walk(p)

    def build(self) -> Shape:
        content = self.n.content
        if content is not None:
            if repeated(content):
                self.items(content)
            else:
                self.walk(content)
            check_order(self.n.name, content, self.sh)
        return self.sh


def shape(n: Node) -> Shape:
    return ShapeBuilder(n).build()


def written_keys(p: Group | Child, in_items: set[str]) -> list[str]:
    """The keys in `Shape.order` under which the elements of p are written."""
    if isinstance(p, Child):
        return ["*items" if p.field_key in in_items else p.field_key]
    return [k for i in p.items for k in written_keys(i, in_items)]


def check_sequence(g: Group, rank: dict[str, int], in_items: set[str]) -> bool:
    last = -1
    for p in g.items:
        ranks = [rank[k] for k in written_keys(p, in_items)]
        if ranks and min(ranks) < last:
            return False
        last = max([last, *ranks])
    return True


def check_order(name: str, g: Group, sh: Shape) -> None:
    """Writing fields in `order` must give every sequence of the XSD its order."""
    rank = {k: i for i, k in enumerate(sh.order)}
    in_items = set(sh.items or ())
    pending = [g]
    while pending:
        group = pending.pop()
        if repeated(group):
            continue
        if group.model == "sequence" and not check_sequence(group, rank, in_items):
            raise ValueError(f"{name}: fields cannot be written in XSD order")
        pending.extend(p for p in group.items if isinstance(p, Group))
