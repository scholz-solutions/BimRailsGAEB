"""Generate instances from the schema component graph. Only Oracle.java judges validity."""

import sys
from concurrent.futures import ProcessPoolExecutor
from itertools import count, groupby
from pathlib import Path

import xmlschema
from lxml import etree as ET
from profiles import entries
from robustness import mutations


class Builder:
    def __init__(self, version, phase, namespace):
        self.version = version
        self.phase = phase
        self.ns = namespace
        self.ids = count(1)

    def literal(self, decl):
        name = decl.local_name
        if name == "DP":
            return self.phase
        if name == "Version":
            return self.version
        if decl.fixed is not None:
            return decl.fixed
        t = decl.type
        if t.is_complex():
            t = t.content
        if t.local_name == "ID":
            return f"id{next(self.ids)}"
        if t.enumeration:
            return str(t.enumeration[0])
        for token in (
            "1",
            "EUR",
            "2007-06",
            "2021-01-01",
            "12:00:00",
            "01",
            "001",
            "0",
            "A",
            "DE",
            "X1",
            "AA",
            "12345",
            "aGk=",
        ):
            if t.is_valid(token):
                return token
        raise ValueError((name, t))

    def children(self, group, ancestors):
        if not group.min_occurs:
            return []
        parts = list(group)
        if group.model == "choice":
            # Prefer terminating branches in the recursive BoQ/description types.
            parts.sort(
                key=lambda c: (
                    getattr(c, "type", None) in ancestors,
                    c.min_occurs,
                    getattr(c, "local_name", None) == "BoQCtgy",
                )
            )
            for part in parts:
                try:
                    return self.expand(part, ancestors) * group.min_occurs
                except ValueError:
                    pass
            raise ValueError(group)
        return [
            child
            for _ in range(group.min_occurs)
            for part in parts
            for child in self.expand(part, ancestors)
        ]

    def expand(self, part, ancestors):
        if isinstance(part, xmlschema.validators.XsdGroup):
            return self.children(part, ancestors)
        required = (
            part.local_name
            in {"Award", "Invoice", "QtyDeterm", "Order", "ElementalCosting"}
            and len(ancestors) == 1
        )
        return [
            self.node(part, ancestors)
            for _ in range(max(int(required), part.min_occurs))
        ]

    def node(self, decl, ancestors=()):
        if decl.type in ancestors:
            raise ValueError("recursive branch")
        node = ET.Element(decl.name, nsmap={None: self.ns})
        for name, attr in decl.attributes.items():
            if attr.use == "required":
                node.set(name, self.literal(attr))
        t = decl.type
        if t.is_simple() or t.has_simple_content():
            node.text = self.literal(decl)
        elif t.content is not None:
            node.extend(self.children(t.content, (*ancestors, t)))
        return node


def instance(root, family, ns, kind):
    doc = ET.fromstring(ET.tostring(root))
    if kind == "missing-header":
        doc.remove(doc.find("{*}GAEBInfo"))
    if kind in ("date", "multiple"):
        doc.find("{*}GAEBInfo/{*}Date").text = "2023-02-29"
    if kind in ("version", "multiple"):
        doc.find("{*}GAEBInfo/{*}Version").text = "0.0"
    if kind in ("phase", "multiple"):
        doc.find("{*}" + family + "/{*}DP").text = "00"
    data = ET.tostring(doc, pretty_print=True)
    if kind == "namespace":
        data = data.replace(ns.encode(), b"urn:invalid")
    return data


def build(job):
    path, rows, out = job
    # Some releases have derivations rejected by xmlschema. It is used only
    # for traversal. Xerces compiles the original XSD and judges every case.
    schema = xmlschema.XMLSchema10(path, validation="lax", allow="local")
    result = []
    for _, version, phase, ns, family in rows:
        try:
            root = Builder(version, phase, ns).node(schema.elements["GAEB"])
        except Exception as error:
            print("GENERATION ERROR", path, phase, repr(error), flush=True)
            raise
        for kind in (
            "valid",
            "missing-header",
            "version",
            "phase",
            "namespace",
            "date",
            "multiple",
        ):
            data = instance(root, family, ns, kind)
            dest = out / f"{path.parent.name}-{version}-{phase}-{kind}.xml"
            dest.write_bytes(data)
            result.append((path, dest, version, phase, family, kind))
        for kind, data in mutations(instance(root, family, ns, "valid"), phase):
            dest = out / f"{path.parent.name}-{version}-{phase}-{kind}.xml"
            dest.write_bytes(data)
            result.append((path, dest, version, phase, family, kind))
    return result


def generate(root):
    out = root / "generated"
    out.mkdir(exist_ok=True)
    jobs = [
        (p, list(items), out)
        for p, items in groupby(entries(root / "files"), lambda e: e[0])
    ]
    with ProcessPoolExecutor(max_workers=4) as pool:
        return [case for group in pool.map(build, jobs) for case in group]


if __name__ == "__main__":
    root = Path(sys.argv[1]).resolve()
    cases = generate(root)
    with (root / "generated.tsv").open("w") as stream:
        for case in cases:
            print(*case, sep="\t", file=stream)
