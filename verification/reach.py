"""Measure declaration coverage by decoding serialized instances with xmlschema."""

from collections import deque
from copy import copy


def declarations(root):
    """Count local declarations by component identity, including anonymous types."""
    todo = deque([root])
    seen_types = set()
    elements = set()
    attributes = set()
    while todo:
        element = todo.popleft()
        elements.add(element)
        t = element.type
        if t in seen_types:
            continue
        seen_types.add(t)
        attributes.update(
            a for a in element.attributes.values() if a.name and a.use != "prohibited"
        )
        if t.is_complex() and not t.has_simple_content():
            todo.extend(
                e
                for e in t.content.iter_elements()
                if e.max_occurs != 0
                and e.name
                and e.target_namespace == root.target_namespace
            )
    return elements, attributes


def members(t, text):
    for member in getattr(t, "member_types", ()):
        if text is None or member.is_valid(text):
            yield from types(member, text)
            if text is not None:  # XSD 1.0 Datatypes §2.5.1.3: first match.
                break


def types(t, text=None):
    """Traverse all alternatives, or the ones used by a serialized value."""
    while t is not None:
        yield t
        yield from members(t, text)
        if item := getattr(t, "item_type", None):
            for token in [None] if text is None else text.split():
                yield from types(item, token)
        t = t.base_type


XSI_TYPE = "{http://www.w3.org/2001/XMLSchema-instance}type"


def alternatives(schema, elements, attrs):
    named = set(schema.types.values())
    static = {t for d in elements | attrs for t in types(d.type)}
    origins = {}
    for decl in elements:
        if decl.fixed is None:
            origins.setdefault(decl.type, decl)
    any_types = [b for b in origins if b.name == schema.maps.any_type.name]
    for t in sorted(named - static, key=lambda t: t.name):
        for base in (*types(t), *any_types):
            if (
                base in origins
                and t.is_derived(base)
                and not t.is_blocked(origins[base])
            ):
                yield origins[base], t
                break


def observe(schema, documents):
    hits, used = set(), set()

    def visit(node, decl):
        hits.add(decl)
        explicit = node.get(XSI_TYPE)
        t = schema.types[explicit] if explicit else decl.type
        used.update(types(t, node.text or ""))
        attrs = getattr(t, "attributes", {})
        for name, value in node.attrib.items():
            if name in attrs:
                attr = attrs[name]
                hits.add(attr)
                used.update(types(attr.type, value))
        return False

    for document in documents:
        for error in schema.iter_errors(
            document, validation_hook=visit, use_defaults=False
        ):
            raise ValueError(f"{document}: {error.reason}")
    return hits, used


def as_type(decl, t):
    sample = copy(decl)
    sample.type = t
    sample.attributes = getattr(t, "attributes", {})
    return sample


def components(schema):
    elements, attrs = declarations(schema.elements["GAEB"])
    static = {t for d in elements | attrs for t in types(d.type)}
    dynamic = set()
    for decl, t in list(alternatives(schema, elements, attrs)):
        dynamic.add(t)
        if t.is_complex():
            sample = as_type(decl, t)
            children, extra = declarations(sample)
            elements.update(children - {sample})
            attrs.update(extra)
    return elements, attrs, static, dynamic


def measure(schema, minimal, expanded):
    elements, attrs, static, dynamic = components(schema)
    direct = {d.type for d in elements | attrs}
    before, _ = observe(schema, [minimal])
    after, used = observe(schema, expanded)
    missing = (elements | attrs) - after
    if missing:
        raise ValueError(
            f"{minimal.name}: unvisited declarations {sorted(str(d) for d in missing)}"
        )
    observed = {d.type for d in after}
    if not direct <= observed:
        raise ValueError(f"{minimal.name}: unvisited types {direct - observed}")
    named = set(schema.types.values())
    reachable = named & {b for t in direct | dynamic for b in types(t)}
    if missing := reachable - used:
        raise ValueError(f"{minimal.name}: unvisited named types {missing}")
    unused = sorted(t.local_name for t in named - reachable)
    return (
        len(expanded),
        len(elements & before),
        len(elements & after),
        len(elements),
        len(attrs & after),
        len(attrs),
        len({d.type for d in before} & direct),
        len(observed & direct),
        len(direct),
        len(unused),
        ",".join(unused),
        len(used & named),
        len(reachable),
        len(named),
        len(reachable - static),
    )


def report(root, records):
    with (root / "coverage.tsv").open("w", encoding="utf-8") as file:
        print(
            "archive",
            "version",
            "phase",
            "branch_files",
            "minimal_elements",
            "hit_elements",
            "elements",
            "hit_attributes",
            "attributes",
            "minimal_types",
            "hit_types",
            "types",
            "unused_count",
            "unused_named_types",
            "hit_named",
            "reachable_named",
            "named",
            "via_xsi_type",
            sep="\t",
            file=file,
        )
        for row in records:
            print(*row, sep="\t", file=file)
    print(
        "Schema coverage across", len(records), "release/phase combinations", flush=True
    )
    for name, i in [
        ("elements", 5),
        ("attributes", 7),
        ("direct types", 10),
        ("named types", 14),
    ]:
        print(
            name,
            sum(row[i] for row in records),
            "/",
            sum(row[i + 1] for row in records),
            flush=True,
        )
