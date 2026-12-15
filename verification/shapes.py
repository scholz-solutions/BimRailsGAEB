"""Generate version and phase profiles for structural translation from the GAEB XSD."""

import sys
from itertools import groupby
from pathlib import Path
from types import SimpleNamespace

import xmlschema
from profiles import entries


def children(group, required=True):
    mandatory = required and group.min_occurs > 0 and group.model != "choice"
    for part in group:
        if part.max_occurs == 0:
            continue
        if isinstance(part, xmlschema.validators.XsdGroup):
            yield from children(part, mandatory)
        elif part.name:
            yield part, mandatory and part.min_occurs > 0


def optional_sequence(group, namespace):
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


def choices(group, namespace):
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


def constraints(t):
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


def members(element, namespace):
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


def specializations(schema):
    # XSD 1.0 Structures §3.3.4. An xsi:type can refine the declared type.
    derived = {}
    for t in sorted(schema.types.values(), key=lambda t: t.name):
        item = SimpleNamespace(type=t, attributes=getattr(t, "attributes", {}))
        base = t
        while base is not None:
            derived.setdefault(base.name or base, {})[t] = item
            base = base.base_type
        derived.setdefault(schema.maps.any_type.name, {})[t] = item
    return derived


def refinements(element, derived):
    base = element.type
    for t, instance in derived.get(base.name or base, {}).items():
        if t.is_derived(base):
            yield "^" + t.local_name, instance


def add_schema(graph, schema):
    root = schema.elements["GAEB"]
    work = [root]
    start = len(graph)
    indices = {root.type: start}

    def index(element):
        if element is None:
            return 0
        if element.type not in indices:
            indices[element.type] = start + len(work)
            work.append(element)
        return indices[element.type]

    derived = specializations(schema)
    for e in work:
        edges = {}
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


def compact(graph):
    # Recursive types (e.g. BoQCtgy) need a fixed point, not a bottom-up hash.
    labels = [0] * len(graph)
    while True:
        groups = {}
        refined = []
        for edges in graph:
            key = tuple((name, req, labels[v]) for name, (req, v) in edges.items())
            refined.append(groups.setdefault(key, len(groups)))
        if refined == labels:
            return groups, labels
        labels = refined


def generate(files):
    releases = {}
    graph = [{}]
    for path, rows in groupby(entries(files), key=lambda r: r[0]):
        schema = xmlschema.XMLSchema10(path, validation="lax", allow="local")
        date, index = add_schema(graph, schema)
        for _, version, phase, namespace, family in rows:
            key = (version, phase, date, namespace, family)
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
