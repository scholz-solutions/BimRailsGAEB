"""Independent XML edit scripts for unambiguous changes to validated inputs."""

from collections import defaultdict
from pathlib import Path

from lxml import etree as ET


def witnesses(rows):
    valid = [path for _, path, *_, ok in rows if ok]
    files = {path.name: path for path in valid}
    bid = next(path for path in valid if path.parent.name == "72")
    for field in ("swap", "comment", "oz", "label", "project", "structure"):
        yield bid, files[f"3.2-pair-{field}.xml"]
    yield files["pair-Qty.xml"], files["3.2-pair-quantity.xml"]
    yield files["scale-83-28.xml"], files["scale-change-83-28.xml"]
    for source in ("52", "71"):
        yield files[f"{source}-0.X84"], files[f"{source}-1.X84"]
    yield files["sortsys.x80"], files["sortsys.x82"]
    yield files["41-3.1-93-valid.xml"], files["41-3.1-93-branch-4.xml"]
    for name in ("12-3.3-83-hint.xml", "22-3.2-83-valid.xml", "2-3.4-83-valid.xml"):
        yield files["12-3.3-83-valid.xml"], files[name]


def read(path):
    parser = ET.XMLParser(
        no_network=True,
        resolve_entities=False,
        remove_blank_text=True,
        remove_comments=True,
        remove_pis=True,
    )
    tree = ET.parse(path, parser)
    root = tree.getroot()
    # xmldiff rejects URI changes. Compare the GAEB URI separately.
    uri = ET.QName(root).namespace
    for node in root.iter():
        if ET.QName(node).namespace == uri:
            node.tag = ET.QName(node).localname
    ET.cleanup_namespaces(root)
    return tree, uri


def indexed(xpath):
    return "/".join(
        part if not part or part.endswith("]") else part + "[1]"
        for part in xpath.split("/")
    )


def reference(first, second):
    from xmldiff import actions
    from xmldiff.main import diff_trees, patch_tree

    left, old = read(first)
    right, new = read(second)
    if old != new:
        yield "/GAEB[1]/namespace-uri()", old, new
    edits = diff_trees(left, right, diff_options={"fast_match": True, "F": 0.2})
    assert ET.tostring(patch_tree(edits, left), method="c14n2") == ET.tostring(
        right, method="c14n2"
    ), (first, second)
    for op in edits:
        if isinstance(op, actions.UpdateTextIn):
            previous = left.xpath(op.node + "/text()")
            yield indexed(op.node) + "/text()[1]", next(iter(previous), None), op.text
        elif isinstance(op, (actions.UpdateAttrib, actions.InsertAttrib)):
            (node,) = left.xpath(op.node)
            yield indexed(op.node) + "/@" + op.name, node.get(op.name), op.value
        elif isinstance(op, actions.InsertNode):
            node = right.xpath(op.target)[0][op.position]
            assert node.tag == op.tag
            if not len(node) and node.text is None:
                yield indexed(right.getpath(node)), None, ""
        else:
            assert isinstance(op, actions.InsertNamespace), op


def references(root, rows):
    with (root / "differences.tsv").open("w", encoding="utf-8") as out:
        for first, second in witnesses(rows):
            changes = list(reference(first, second))
            assert changes, (first, second)
            for path, before, after in changes:
                old, new = ("-" if v is None else "+" + v for v in (before, after))
                assert not set("\r\n\t").intersection(old + new)
                print(first, second, path, old, new, file=out, sep="\t")
                print(second, first, path, new, old, file=out, sep="\t")


def check(root):
    import bimrails_gaeb as gaeb

    cases = defaultdict(list)
    for line in (root / "differences.tsv").read_text(encoding="utf-8").splitlines():
        first, second, path, *values = line.split("\t")
        cases[first, second].append(
            (path, *(None if v == "-" else v[1:] for v in values))
        )
    assert cases
    for (first, second), expected in cases.items():
        left = gaeb.Document(Path(first).read_bytes())
        right = gaeb.Document(Path(second).read_bytes())
        assert not left.differences(left), first
        actual = [(d.path, d.before, d.after) for d in left.differences(right)]
        assert sorted(actual) == sorted(expected), (first, second, expected, actual)
    print(len(cases), "document comparisons checked against xmldiff and lxml")
