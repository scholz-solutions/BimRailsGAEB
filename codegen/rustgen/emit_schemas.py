"""Rust output: the list of the official XSDs."""

from __future__ import annotations

from collections import defaultdict

from rustgen.central import Variant
from rustgen.out import Out
from rustgen.shape import camel, rust_str
from rustgen.xsd import Schema, schema_ident


def emit_roots(o: Out, schemas: list[Schema], variant_of: dict[int, Variant]) -> None:
    """Reading and writing a document by the shape of its document element."""
    o()
    o("    // The shape of the document element.")
    o("    fn shape(self) -> &'static Shape {")
    o("        match self {")
    for s in schemas:
        v = variant_of[s.root.key]
        o(f"            Self::{schema_ident(s)} => &xsd::{v.central.module}::{v.rust},")
    o("        }")
    o("    }")
    by_root: dict[str, list[Schema]] = defaultdict(list)
    for s in schemas:
        by_root[s.root.name].append(s)
    o()
    o(
        "    pub(crate) fn read(self, r: &mut Reader, n: Node<'_, '_>) -> central::Root {"
    )
    o("        match self {")
    for root, group in by_root.items():
        listed = " | ".join(f"Self::{schema_ident(s)}" for s in group)
        o(f"            {listed} => {{")
        o(
            f"                central::Root::{camel(root)}(central::{camel(root)}::read(r, n, self.shape()))"
        )
        o("            }")
    o("        }")
    o("    }")
    o()
    o(
        "    pub(crate) fn write(self, root: &mut central::Root, to: &mut To, w: &mut Writer) {"
    )
    o("        match (self, root) {")
    for root, group in by_root.items():
        listed = " | ".join(f"Self::{schema_ident(s)}" for s in group)
        o(f"            ({listed}, central::Root::{camel(root)}(x)) => {{")
        o('                x.write(w, "GAEB", self.shape(), to);')
        o("            }")
    if len(by_root) > 1:
        o("            _ => to.lose_root(),")
    o("        }")
    o("    }")


def emit_schemas(schemas: list[Schema], variant_of: dict[int, Variant]) -> str:
    o = Out()
    o("//! The official XSDs the models are generated from.")
    o()
    o("use roxmltree::Node;")
    o()
    o("use super::central;")
    o("use super::xsd;")
    o("use crate::model::To;")
    o("use crate::shape::Shape;")
    o("use crate::xml::{Reader, Writer};")
    o()
    o("/// One official XSD file. A GAEB 3.1 XSD covers several phases.")
    o("#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]")
    o("pub enum Xsd {")
    for s in schemas:
        o(f"    /// `{s.xsd.name}`, GAEB {s.entries[0].version}.")
        o(f"    {schema_ident(s)},")
    o("}")
    o()
    o("impl Xsd {")
    o("    /// Every XSD the models are generated from.")
    o(f"    pub const ALL: [Self; {len(schemas)}] = [")
    for s in schemas:
        o(f"        Self::{schema_ident(s)},")
    o("    ];")
    for fn, doc, ty, val in [
        (
            "file",
            "The file name of the XSD.",
            "&'static str",
            lambda s: rust_str(s.xsd.name),
        ),
        (
            "version",
            "The GAEB DA XML version.",
            "&'static str",
            lambda s: rust_str(s.entries[0].version),
        ),
        (
            "namespace",
            "The target namespace.",
            "&'static str",
            lambda s: rust_str(s.namespace),
        ),
        (
            "phases",
            "The phases this XSD describes, such as `83`.",
            "&'static [&'static str]",
            lambda s: "&[" + ", ".join(rust_str(e.phase) for e in s.entries) + "]",
        ),
        (
            "family",
            "The child of `GAEB` that holds the phase, such as `Award`.",
            "&'static str",
            lambda s: rust_str(s.entries[0].family),
        ),
        (
            "date",
            "The value the XSD requires in `GAEBInfo/VersDate`, if it requires one.",
            "Option<&'static str>",
            lambda s: f"Some({rust_str(s.date)})" if s.date else "None",
        ),
    ]:
        o()
        o(f"    /// {doc}")
        o("    #[must_use]")
        o(f"    pub fn {fn}(self) -> {ty} {{")
        o("        match self {")
        for s in schemas:
            o(f"            Self::{schema_ident(s)} => {val(s)},")
        o("        }")
        o("    }")
    emit_roots(o, schemas, variant_of)
    o("}")
    return o.text()
