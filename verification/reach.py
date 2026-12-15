"""Measure declaration coverage by decoding serialized instances with xmlschema."""

import os
from collections import deque
from collections.abc import Iterable, Iterator
from collections.abc import Set as AbstractSet
from copy import copy
from pathlib import Path
from urllib.parse import quote

import xmlschema
from branches import Component
from lxml import etree as ET

XS = "http://www.w3.org/2001/XMLSchema"
Declaration = Component
Type = Component


def declarations(root: Component) -> tuple[set[Declaration], set[Declaration]]:
    """Count local declarations by component identity, including anonymous types."""
    todo = deque([root])
    seen_types: set[Type] = set()
    elements: set[Declaration] = set()
    attributes: set[Declaration] = set()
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


def members(t: Type, text: str | None) -> Iterator[Type]:
    for member in getattr(t, "member_types", ()):
        if text is None or member.is_valid(text):
            yield from types(member, text)
            if text is not None:  # XSD 1.0 Datatypes §2.5.1.3: first match.
                break


def types(t: Type, text: str | None = None) -> Iterator[Type]:
    """Traverse all alternatives, or the ones used by a serialized value."""
    while t is not None:
        yield t
        yield from members(t, text)
        if item := getattr(t, "item_type", None):
            for token in [None] if text is None else text.split():
                yield from types(item, token)
        t = t.base_type


XSI_TYPE = "{http://www.w3.org/2001/XMLSchema-instance}type"


def alternatives(
    schema: xmlschema.XMLSchema10,
    elements: AbstractSet[Declaration],
    attrs: AbstractSet[Declaration],
) -> Iterator[tuple[Declaration, Type]]:
    named = set(schema.types.values())
    static = {t for d in elements | attrs for t in types(d.type)}
    origins: dict[Type, Declaration] = {}
    for decl in elements:
        if decl.fixed is None:
            origins.setdefault(decl.type, decl)
    any_types = [b for b in origins if b.name == schema.maps.any_type.name]
    for t in sorted(named - static, key=lambda t: t.name or ""):
        for base in (*types(t), *any_types):
            if (
                base in origins
                and t.is_derived(base)
                and not t.is_blocked(origins[base])
            ):
                yield origins[base], t
                break


def observe(
    schema: xmlschema.XMLSchema10, documents: Iterable[bytes]
) -> tuple[set[Declaration], set[Type]]:
    hits: set[Declaration] = set()
    used: set[Type] = set()

    def visit(node: Component, decl: Declaration) -> bool:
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
            raise ValueError(f"{document!r}: {error.reason}")
    return hits, used


def as_type(decl: Declaration, t: Type) -> Declaration:
    sample = copy(decl)
    sample.type = t
    sample.attributes = getattr(t, "attributes", {})
    return sample


def components(
    schema: xmlschema.XMLSchema10,
) -> tuple[set[Declaration], set[Declaration], set[Type], set[Type]]:
    elements, attrs = declarations(schema.elements["GAEB"])
    static = {t for d in elements | attrs for t in types(d.type)}
    dynamic: set[Type] = set()
    for decl, t in list(alternatives(schema, elements, attrs)):
        dynamic.add(t)
        if t.is_complex():
            sample = as_type(decl, t)
            children, extra = declarations(sample)
            elements.update(children - {sample})
            attrs.update(extra)
    return elements, attrs, static, dynamic


def wrapper(source: Path, target: Path, namespace: str, names: list[str]) -> None:
    schema = ET.Element(
        f"{{{XS}}}schema",
        nsmap={"xs": XS, None: namespace},
        targetNamespace=namespace,
        elementFormDefault="qualified",
    )
    ref = Path(os.path.relpath(source, target.parent)).as_posix()
    ET.SubElement(schema, f"{{{XS}}}include", schemaLocation=quote(ref))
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
