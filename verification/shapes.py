"""Generate version and phase profiles for structural translation from the GAEB XSD."""

import sys
from collections.abc import Iterator
from itertools import groupby
from pathlib import Path
from types import SimpleNamespace

import xmlschema
from branches import Component
from profiles import entries

# A member name, whether it is required and the declaration it leads to.
Member = tuple[str, bool, Component | None]
Graph = list[dict[str, tuple[bool, int]]]


def children(
    group: Component, *, required: bool = True
) -> Iterator[tuple[Component, bool]]:
    mandatory = required and group.min_occurs > 0 and group.model != "choice"
    for part in group:
        if part.max_occurs == 0:
            continue
        if isinstance(part, xmlschema.validators.XsdGroup):
            yield from children(part, required=mandatory)
        elif part.name:
            yield part, mandatory and part.min_occurs > 0


def optional_sequence(group: Component, namespace: str) -> Iterator[Member]:
    # In tgItem, for example, UseDur implies HoldOutType despite minOccurs=0
    # on the enclosing sequence.
    if group.model != "sequence" or len(group) < 2:
        return
    if all(
        isinstance(e, xmlschema.validators.XsdElement)
        and e.target_namespace == namespace
        and e.max_occurs != 0
        for e in group
    ):
        required = [e.local_name for e in group if e.min_occurs]
        if required:
            names = "|".join(e.local_name for e in group)
            yield f"#if:{names}:{'|'.join(required)}", False, None


def choices(group: Component, namespace: str) -> Iterator[Member]:
    if group.min_occurs == 0:
        yield from optional_sequence(group, namespace)
        return
    if group.model == "choice":
        if not group.is_emptiable():
            names = [
                e.local_name
                for e in group.iter_elements()
                if e.name and e.target_namespace == namespace and e.max_occurs
            ]
            if names:
                yield "?" + "|".join(names), True, None
        return
    for part in group:
        if isinstance(part, xmlschema.validators.XsdGroup):
            yield from choices(part, namespace)


def constraints(t: Component) -> Iterator[Member]:
    if t.is_complex():
        if not t.has_simple_content():
            return
        t = t.content
    primitive = getattr(getattr(t, "primitive_type", None), "local_name", None)
    if primitive == "decimal":
        yield "#decimal", False, None
    if primitive == "string" and t.max_length is not None:
        yield f"#max:{t.max_length}", False, None
    if getattr(t, "enumeration", None) and all(
        isinstance(s, str) for s in t.enumeration
    ):
        yield "#enum:" + "|".join(t.enumeration), False, None
    patterns = getattr(t, "patterns", None)
    if patterns:
        yield "#pattern:" + "|".join(patterns.regexps), False, None


def members(element: Component, namespace: str) -> Iterator[Member]:
    for attr in getattr(element, "attributes", {}).values():
        if attr.name and attr.use != "prohibited":
            name = attr.name.replace("{http://www.w3.org/XML/1998/namespace}", "xml:")
            yield "@" + name, attr.use == "required", attr
    t = element.type
    yield from constraints(t)
    if t.is_complex() and not t.has_simple_content():
        yield from choices(t.content, namespace)
        for child, required in children(t.content):
            if child.target_namespace == namespace:
                yield child.local_name, required, child


def specializations(
    schema: Component,
) -> dict[Component, dict[Component, SimpleNamespace]]:
    # XSD 1.0 Structures §3.3.4. An xsi:type can refine the declared type.
    derived: dict[Component, dict[Component, SimpleNamespace]] = {}
    for t in sorted(schema.types.values(), key=lambda t: t.name or ""):
        item = SimpleNamespace(type=t, attributes=getattr(t, "attributes", {}))
        base = t
        while base is not None:
            derived.setdefault(base.name or base, {})[t] = item
            base = base.base_type
        derived.setdefault(schema.maps.any_type.name, {})[t] = item
    return derived


def refinements(
    element: Component, derived: dict[Component, dict[Component, SimpleNamespace]]
) -> Iterator[tuple[str, SimpleNamespace]]:
    base = element.type
    for t, instance in derived.get(base.name or base, {}).items():
        if t.is_derived(base):
            yield "^" + t.local_name, instance


def add_schema(graph: Graph, schema: Component) -> tuple[str, int]:
    root = schema.elements["GAEB"]
    work = [root]
    start = len(graph)
    indices = {root.type: start}

    def index(element: Component | None) -> int:
        if element is None:
            return 0
        if element.type not in indices:
            indices[element.type] = start + len(work)
            work.append(element)
        return indices[element.type]

    derived = specializations(schema)
    for e in work:
        edges: dict[str, tuple[bool, int]] = {}
        for name, required, child in members(e, root.target_namespace):
            value = index(child)
            if name in edges and edges[name][1] != value:
                raise ValueError(f"{schema.url}: ambiguous child {name}")
            edges[name] = required, value
        for name, instance in refinements(e, derived):
            edges[name] = False, index(instance)
        graph.append(edges)
    info = next(
        c for c in root.type.content.iter_elements() if c.local_name == "GAEBInfo"
    )
    date = next(
        c for c in info.type.content.iter_elements() if c.local_name == "VersDate"
    )
    # The 2007 distribution (archives 39–41) uses unrestricted tgVersDate.
    (release,) = date.type.enumeration or ["2007-06"]
    return str(release), start


def compact(
    graph: Graph,
) -> tuple[dict[tuple[tuple[str, bool, int], ...], int], list[int]]:
    # Recursive types (e.g. BoQCtgy) need a fixed point, not a bottom-up hash.
    labels = [0] * len(graph)
    while True:
        groups: dict[tuple[tuple[str, bool, int], ...], int] = {}
        refined: list[int] = []
        for edges in graph:
            key = tuple((name, req, labels[v]) for name, (req, v) in edges.items())
            refined.append(groups.setdefault(key, len(groups)))
        if refined == labels:
            return groups, labels
        labels = refined


def generate(files: Path) -> None:
    releases: dict[tuple[str, str, str, str, str], dict[bool, int]] = {}
    graph: Graph = [{}]
    for path, rows in groupby(entries(files), key=lambda r: r.xsd):
        schema = xmlschema.XMLSchema10(path, validation="lax", allow="local")
        date, index = add_schema(graph, schema)
        for row in rows:
            key = (row.version, row.phase, date, row.namespace, row.family)
            # GAEB 3.1 §5.1. Write X84 with its specific schema, but accept
            # fields of the general schema that also declares DP 84.
            releases.setdefault(key, {})["_84" not in path.name] = index
    groups, labels = compact(graph)
    for key, roots in sorted(releases.items()):
        print(*key, *(labels[roots[k]] for k in sorted(roots)), sep="\t")
    print()
    for edges, label in groups.items():
        fields = [f"{name}{'!' if req else ''}={v}" for name, req, v in edges]
        print(label, *fields, sep="\t")


if __name__ == "__main__":
    generate(Path(sys.argv[1]) / "files")
