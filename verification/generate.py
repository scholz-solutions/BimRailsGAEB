"""Generate instances from the schema component graph. Only Oracle.java judges validity."""

import sys
from concurrent.futures import ProcessPoolExecutor
from itertools import count, groupby
from pathlib import Path
from types import SimpleNamespace

import branches
import lexical
import reach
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
        self.overrides = {}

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
        if t.local_name == "IDREF":
            return "id1"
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
            "2",
            "",
            "DE00A",
            " " * 11 + "1" * 69,
        ):
            if t.is_valid(token):
                return token
        raise ValueError((name, t))

    def children(self, group, ancestors):
        if not group.min_occurs:
            return []
        parts = [part for part in group if part.max_occurs != 0]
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
        node = self.element(decl)
        t = decl.type
        if t.is_simple() or t.has_simple_content():
            node.text = self.literal(decl)
        elif t.content is not None:
            node.extend(self.children(t.content, (*ancestors, t)))
        return node

    def alternate(self, decl, ancestors):
        t, dynamic = self.overrides[decl]
        sample = SimpleNamespace(
            name=decl.name,
            local_name=decl.local_name,
            type=t,
            attributes=getattr(t, "attributes", {}),
            fixed=None,
        )
        result = self.node(sample, ancestors)
        if dynamic:
            result.set(reach.XSI_TYPE, t.local_name)
        return result

    def element(self, decl):
        node = ET.Element(decl.name, nsmap={None: self.ns})
        for name, attr in decl.attributes.items():
            if attr.use == "required":
                node.set(name, self.literal(attr))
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


def plans(schema, entry):
    paths = list(branches.paths(entry))
    complete = branches.plans(paths)
    for plan in complete:
        yield plan, {}
    by_decl = {path[-1]: path for path in paths}
    seen = set()
    for decl, path in by_decl.items():
        for member in getattr(decl.type, "member_types", ()):
            if member.enumeration and member not in seen:
                seen.add(member)
                yield branches.plans([path])[0], {decl: (member, False)}
    _, attrs = reach.declarations(entry)
    for decl, t in reach.alternatives(schema, by_decl.keys(), attrs):
        yield (
            next(plan for plan in complete if by_decl[decl] in plan),
            {decl: (t, True)},
        )


def build(job):
    path, rows, out = job
    # Some releases have derivations rejected by xmlschema. It is used only
    # for traversal. Xerces compiles the original XSD and judges every case.
    schema = xmlschema.XMLSchema10(path, validation="lax", allow="local")
    result = []
    measurements = []
    entry = schema.elements["GAEB"]
    rejected = {}
    samples = list(plans(schema, entry))
    for _, version, phase, ns, family in rows:
        try:
            root = Builder(version, phase, ns).node(schema.elements["GAEB"])
        except Exception as error:
            print("GENERATION ERROR", path, phase, repr(error), flush=True)
            raise
        stem = f"{path.parent.name}-{version}-{phase}"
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
            dest = out / f"{stem}-{kind}.xml"
            dest.write_bytes(data)
            result.append((path, dest, version, phase, family, kind))
        for kind, data in mutations(instance(root, family, ns, "valid"), phase):
            dest = out / f"{stem}-{kind}.xml"
            dest.write_bytes(data)
            result.append((path, dest, version, phase, family, kind))
        expanded = []
        for number, (plan, overrides) in enumerate(samples):
            builder = Builder(version, phase, ns)
            builder.overrides = overrides
            doc = branches.node(builder, plan, (entry,))
            dest = out / f"{stem}-branch-{number}.xml"
            dest.write_bytes(ET.tostring(doc))
            expanded.append(dest)
            result.append((path, dest, version, phase, family, "branch"))
            if any(explicit for _, explicit in overrides.values()):
                continue
            invalid = out / f"{stem}-lexical-{number}.xml"
            invalid.write_bytes(lexical.corrupt(schema, dest, rejected))
            result.append((path, invalid, version, phase, family, "lexical"))
        counts = reach.measure(schema, out / f"{stem}-valid.xml", expanded)
        measurements.append((path.parent.name, version, phase, *counts))
    return result, measurements


def generate(root):
    out = root / "generated"
    out.mkdir(exist_ok=True)
    jobs = [
        (p, list(items), out)
        for p, items in groupby(entries(root / "files"), lambda e: e[0])
    ]
    with ProcessPoolExecutor(max_workers=4) as pool:
        cases, counts = zip(*pool.map(build, jobs), strict=True)
    reach.report(root, [row for group in counts for row in group])
    return [case for group in cases for case in group]


if __name__ == "__main__":
    root = Path(sys.argv[1]).resolve()
    cases = generate(root)
    with (root / "generated.tsv").open("w") as stream:
        for case in cases:
            print(*case, sep="\t", file=stream)
