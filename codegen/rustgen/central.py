"""The central model: per GAEB type the union of its fields over all XSDs."""

from __future__ import annotations

from dataclasses import dataclass, field

from rustgen.shape import Shape, camel, least, shape, snake
from rustgen.xsd import XML_NAMESPACE, Node, Schema


@dataclass
class CentralField:
    key: str
    name: str
    namespace: str
    targets: set[str] = field(default_factory=set)
    many: bool = False
    member: bool = False  # part of the repeated group
    attr: bool = False
    rust: str = ""  # field name
    open: bool = False  # converted by hand
    promoted: str | None = None  # a leaf kind that some variants hold directly

    @property
    def target(self) -> str:
        if self.promoted:
            return next(t for t in self.targets if t not in {"text", "number", "xml"})
        return next(iter(self.targets))


@dataclass
class Central:
    name: str
    variants: list[Node] = field(default_factory=list)
    shapes: list[Shape] = field(default_factory=list)
    fields: dict[str, CentralField] = field(default_factory=dict)
    value: str | None = None
    has_items: bool = False

    @property
    def rust(self) -> str:
        return camel(self.name)

    @property
    def module(self) -> str:
        return snake(self.name)

    def flat(self) -> list[CentralField]:
        return [f for f in self.fields.values() if not f.member]

    def members(self) -> list[CentralField]:
        return [f for f in self.fields.values() if f.member]


LEAF_RUST = {"text": "String", "number": "Decimal", "xml": "Xml"}


def variants(schemas: list[Schema]) -> dict[str, Central]:
    """Group the distinct types of all XSDs by their central name."""
    centrals: dict[str, Central] = {}
    seen: set[int] = set()
    for s in schemas:
        for n in s.nodes:
            c = centrals.setdefault(n.name, Central(n.name))
            if n.key not in seen:
                seen.add(n.key)
                c.variants.append(n)
                c.shapes.append(shape(n))
    return centrals


def merge(c: Central, sh: Shape) -> None:
    """Add the fields of one variant to its central type."""
    if sh.value:
        c.value = merge_leaf(c.value, sh.value.target, c.name)
    for f in sh.attrs:
        cf = c.fields.setdefault(
            f.key, CentralField(f.key, f.ident, f.namespace, attr=True)
        )
        cf.targets.add(f.target)
    for f in sh.flat.values():
        cf = c.fields.setdefault(f.key, CentralField(f.key, f.ident, f.namespace))
        cf.targets.add(f.target)
        cf.many |= f.many
    for f in (sh.items or {}).values():
        cf = c.fields.setdefault(f.key, CentralField(f.key, f.ident, f.namespace))
        cf.targets.add(f.target)
        cf.member = cf.many = True
        c.has_items = True


def build(schemas: list[Schema]) -> dict[str, Central]:
    centrals = variants(schemas)
    for c in centrals.values():
        for sh in c.shapes:
            merge(c, sh)
    for c in centrals.values():
        for f in c.fields.values():
            resolve(f, centrals)
        name_fields(c)
    return centrals


def merge_leaf(old: str | None, new: str, owner: str) -> str:
    if old is None or old == new:
        return new
    raise ValueError(f"{owner}: text of two kinds")


def resolve(f: CentralField, centrals: dict[str, Central]) -> None:
    if len(f.targets) == 1:
        return
    leaves = {t for t in f.targets if t in LEAF_RUST}
    types = f.targets - leaves
    if len(leaves) == 1 and len(types) == 1:
        (leaf,) = leaves
        (name,) = types
        if centrals[name].value == leaf:
            f.promoted = leaf
            return
    f.open = True


def name_fields(c: Central) -> None:
    used = {"kept", "items", "value", "at"}
    for f in c.fields.values():
        name = snake(f.name)
        if f.attr and f.namespace == XML_NAMESPACE:
            name = f"xml_{name}"
        while name in used:
            name += "_attr" if f.attr else "_"
        used.add(name)
        f.rust = name


@dataclass
class Variant:
    central: Central
    node: Node
    shape: Shape
    index: int

    @property
    def rust(self) -> str:
        return f"V{self.index}"


def open_choice(c: Central, v: Variant, group: list[str]) -> bool:
    """A choice of which the XSD requires one, all of them direct fields."""
    content = v.node.content
    if content is None or any(least(content, k) > 0 for k in group):
        return False
    return all(k in v.shape.flat and not c.fields[k].member for k in group)
