"""Generate typed invalid values and check their individual error positions."""

from lxml import etree as ET


def corrupt(schema, source, rejected):
    doc = ET.parse(source, ET.XMLParser(no_network=True, resolve_entities=False))
    targets = []

    def visit(node, decl):
        if decl.local_name in {"Version", "DP"}:
            return False
        t = decl.type
        if t.is_complex():
            if not t.has_simple_content():
                return False
            t = t.content
        if t not in rejected:
            rejected[t] = not t.is_valid("!invalid!")
        if rejected[t]:
            targets.append(node)
        return False

    # Resolve each local declaration on the original, then mutate its text.
    for error in schema.iter_errors(doc, validation_hook=visit, use_defaults=False):
        raise ValueError(f"{source}: cannot traverse valid sample: {error.reason}")
    if not targets:
        raise ValueError(f"{source}: no restricted values found")
    for node in targets:
        node.text = "!invalid!"
    return ET.tostring(doc)


def check(errors, root, index):
    source = root / "locations" / f"{index}.tsv"
    expected = {
        tuple(map(int, line.split("\t")))
        for line in source.read_text(encoding="utf-8").splitlines()
    }
    actual = {(e.line, e.column) for e in errors}
    assert expected and actual == expected, (
        index,
        expected - actual,
        actual - expected,
    )
    return len(expected)
