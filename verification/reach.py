"""Measure declaration coverage by decoding serialized instances with xmlschema."""

from collections import deque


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


def bases(types):
    """Include base types used by restrictions and simple-content extensions."""
    result = set()
    for t in types:
        while t is not None and t not in result:
            result.add(t)
            t = t.base_type
    return result


def observe(schema, documents):
    hits = set()

    def visit(node, decl):
        hits.add(decl)
        hits.update(
            decl.attributes[name] for name in node.attrib if name in decl.attributes
        )
        return False

    for document in documents:
        # Only collect declaration identities from this traversal. Xerces
        # independently judges every document, including the branch suite.
        for _ in schema.iter_errors(
            document, validation_hook=visit, use_defaults=False
        ):
            pass
    return hits


def measure(schema, minimal, expanded):
    elements, attrs = declarations(schema.elements["GAEB"])
    direct = {d.type for d in elements | attrs}
    before = observe(schema, [minimal])
    after = observe(schema, expanded)
    missing = (elements | attrs) - after
    if missing:
        raise ValueError(
            f"{minimal.name}: unvisited declarations {sorted(str(d) for d in missing)}"
        )
    observed = {d.type for d in after}
    if not direct <= observed:
        raise ValueError(f"{minimal.name}: unvisited types {direct - observed}")
    # Report named definitions from the whole library separately. The same
    # library includes types used only by other profiles.
    unused = sorted(t.local_name for t in set(schema.types.values()) - bases(observed))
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
            sep="\t",
            file=file,
        )
        for row in records:
            print(*row, sep="\t", file=file)
    print(
        "Schema coverage across", len(records), "release/phase combinations", flush=True
    )
    for name, i in [("elements", 5), ("attributes", 7), ("direct types", 10)]:
        print(
            name,
            sum(row[i] for row in records),
            "/",
            sum(row[i + 1] for row in records),
            flush=True,
        )
