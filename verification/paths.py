"""Element paths as the library reports them in Diagnostic.path.

A path names the elements from the root, each with its position among the
equally named siblings where there is more than one:
``/GAEB/Award/BoQ/BoQBody/Itemlist/Item[3]/Qty``.
"""

from lxml import etree as ET


def local(node: ET._Element) -> str:
    return ET.QName(node).localname


def step(node: ET._Element) -> str:
    parent = node.getparent()
    if parent is None:
        return local(node)
    same = [c for c in parent if isinstance(c.tag, str) and c.tag == node.tag]
    if len(same) == 1:
        return local(node)
    return f"{local(node)}[{same.index(node) + 1}]"


def path(node: ET._Element) -> str:
    steps = [step(n) for n in (node, *node.iterancestors())]
    return "/" + "/".join(reversed(steps))


XML = "{http://www.w3.org/XML/1998/namespace}"


def attribute(key: str) -> str:
    """An attribute name as a path step spells it, without the ``@``."""
    if key.startswith(XML):
        return "xml:" + key.removeprefix(XML)
    return ET.QName(key).localname


def place(node: ET._Element) -> str:
    """The path of an element, attribute-free, or of a processing instruction."""
    if isinstance(node, ET._ProcessingInstruction):
        parent = node.getparent()
        prefix = "" if parent is None else path(parent)
        return f"{prefix}/processing-instruction('{node.target}')"
    return path(node)


def named(root: ET._Element, where: str) -> list[tuple[ET._Element, str | None]]:
    """The element, attribute or instructions a path names: the element with
    the attribute's key, or with None."""
    owner, _, last = where.rpartition("/")
    if last.startswith("@"):
        if (node := element(root, owner)) is None:
            return []
        return [(node, str(k)) for k in node.attrib if attribute(str(k)) == last[1:]]
    if last.startswith("processing-instruction("):
        node = element(root, owner) if owner else None
        target = last.removeprefix("processing-instruction('").removesuffix("')")
        children = [] if node is None else node.iterchildren(ET.ProcessingInstruction)
        return [
            (pi, None)
            for pi in children
            if isinstance(pi, ET._ProcessingInstruction) and pi.target == target
        ]
    node = element(root, where)
    return [] if node is None else [(node, None)]


def remove(root: ET._Element, paths: list[str]) -> None:
    """Remove the elements, attributes and instructions that paths name."""
    found = [hit for where in paths for hit in named(root, where)]
    for node, key in found:
        if key is not None:
            node.attrib.pop(key, None)
        elif (parent := node.getparent()) is not None:
            parent.remove(node)


def element(root: ET._Element, where: str | None) -> ET._Element | None:
    """The element at a path, or None."""
    if not where:
        return None
    node = root
    first, *rest = where.strip("/").split("/")
    if first != local(root):
        return None
    for part in rest:
        name, _, index = part.partition("[")
        position = int(index.rstrip("]")) if index else 1
        matches = [c for c in node if isinstance(c.tag, str) and local(c) == name]
        if len(matches) < position:
            return None
        node = matches[position - 1]
    return node


def within(where: str | None, node: ET._Element) -> bool:
    """Whether a path names the element or one of its descendants."""
    if not where:
        return False
    own = path(node)
    return where == own or where.startswith(own + "/")
