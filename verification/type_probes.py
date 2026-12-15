"""Independent XSD component probes. Their synthetic root is never a GAEB case."""

import csv
import os
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import bimrails_gaeb as gaeb
import branches
import reach
import xmlschema
from generate import Builder
from lxml import etree as ET
from profiles import entries

XS = "http://www.w3.org/2001/XMLSchema"


class Probe(Builder):
    def literal(self, decl):
        # An unused Order may occur in an Award schema with an unrelated DP.
        if decl.local_name == "DP" and not decl.type.is_valid(self.phase):
            return str(decl.type.enumeration[0])
        return super().literal(decl)


def wrapper(source, target, namespace, names):
    schema = ET.Element(
        f"{{{XS}}}schema",
        nsmap={"xs": XS, None: namespace},
        targetNamespace=namespace,
        elementFormDefault="qualified",
    )
    ref = Path(os.path.relpath(source, target.parent)).as_posix()
    ET.SubElement(schema, f"{{{XS}}}include", schemaLocation=ref)
    entry = ET.SubElement(schema, f"{{{XS}}}element", name="TypeTests")
    body = ET.SubElement(entry, f"{{{XS}}}complexType")
    group = ET.SubElement(body, f"{{{XS}}}choice", maxOccurs="unbounded")
    for name in names:
        ET.SubElement(group, f"{{{XS}}}element", name=name, type=name)
    # Isolated IDREFs need a target, including cases with no GAEB ID.
    ET.SubElement(
        body, f"{{{XS}}}attribute", name="anchor", type="xs:ID", use="required"
    )
    target.write_bytes(ET.tostring(schema))


def corrupt(schema, doc, names):
    doc.text = "\n"
    for node, name in zip(doc, names, strict=True):
        assert ET.QName(node).localname == name
        t = schema.types[name]
        value = t if t.is_simple() else t.content if t.has_simple_content() else None
        if value is None:
            ET.SubElement(node, f"{{{schema.target_namespace}}}Unexpected")
        elif value.is_valid("!invalid!"):
            node.set("Unexpected", "1")
        else:
            node.text = "!invalid!"
        node.tail = "\n"
    data = ET.tostring(doc)
    assert len(data.splitlines()) == len(names) + 2
    return data


def build(job):
    folder, source, version, phase, namespace, names = job
    stem = f"{source.parent.name}-{version}-{phase}"
    target = folder / f"{stem}.xsd"
    wrapper(source, target, namespace, names)
    schema = xmlschema.XMLSchema10(target, validation="lax", allow="local")
    entry = schema.elements["TypeTests"]
    docs = []
    for i, plan in enumerate(branches.plans(branches.paths(entry))):
        doc = branches.node(Probe(version, phase, namespace), plan, (entry,))
        path = folder / f"{stem}-{i}.xml"
        path.write_bytes(ET.tostring(doc))
        docs.append(path)
    observed, used = reach.observe(schema, docs)
    elements, attrs = reach.declarations(entry)
    assert elements | attrs <= observed
    assert {schema.types[name] for name in names} <= used
    original, attributes, _, _ = reach.components(schema)
    extra = elements - original - {entry, *entry.type.content.iter_elements()}
    new_attrs = attrs - attributes - set(entry.attributes.values())
    stats = source.parent.name, version, phase, len(names), len(extra), len(new_attrs)
    prefix = version, phase, len(names)
    cases = [(target, path, *prefix, "type") for path in docs]
    invalid = folder / f"{stem}-invalid.xml"
    invalid.write_bytes(corrupt(schema, ET.parse(docs[0]).getroot(), names))
    cases.append((target, invalid, *prefix, "type-invalid"))
    return stats, cases


def run(root, verdicts):
    folder = root / "type_probes"
    folder.mkdir(exist_ok=True)
    with (root / "coverage.tsv").open(encoding="utf-8") as stream:
        missing = {
            (r["archive"], r["version"], r["phase"]): r["unused_named_types"].split(",")
            for r in csv.DictReader(stream, delimiter="\t")
            if int(r["unused_count"])
        }
    jobs = []
    for path, version, phase, namespace, _ in entries(root / "files"):
        if names := missing.pop((path.parent.name, version, phase), None):
            jobs.append((folder, path, version, phase, namespace, names))
    assert jobs and not missing
    manifest = folder / "cases.tsv"
    totals = [0, 0, 0]
    with (
        ProcessPoolExecutor(max_workers=4) as pool,
        manifest.open("w", encoding="utf-8") as cases,
        (folder / "coverage.tsv").open("w", encoding="utf-8") as stats,
    ):
        print(
            "archive",
            "version",
            "phase",
            "types",
            "extra_elements",
            "extra_attributes",
            sep="\t",
            file=stats,
        )
        for counts, group in pool.map(build, jobs):
            print(*counts, sep="\t", file=stats)
            totals = [a + b for a, b in zip(totals, counts[3:], strict=True)]
            for case in group:
                print(*case, sep="\t", file=cases)
    lines = manifest.read_text(encoding="utf-8").splitlines()
    for line, result in zip(lines, verdicts(root, manifest), strict=True):
        assert result == ("invalid" if line.endswith("type-invalid") else "valid"), (
            line,
            result,
        )
    print("Separate XSD probes (types, extra elements, extra attributes)", *totals)


def check(root):
    manifest = root / "type_probes/cases.tsv"
    last = None
    for line in manifest.read_text(encoding="utf-8").splitlines():
        xsd, source, _, _, count, kind = line.split("\t")
        if xsd != last:
            schema, last = gaeb.Schema(Path(xsd)), xsd
        errors = schema.validate(gaeb.Document(Path(source).read_bytes()))
        expected = set(range(2, int(count) + 2)) if kind == "type-invalid" else set()
        assert {e.line for e in errors} == expected, source
        assert all(e.code and e.column > 0 for e in errors), source
