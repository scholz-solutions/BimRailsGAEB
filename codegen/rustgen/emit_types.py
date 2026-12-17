"""Rust output: per GAEB type its shape in every XSD and the functions that
read and write the central type by a shape."""

from __future__ import annotations

import re
from collections.abc import Callable, Iterable

from rustgen.central import LEAF_RUST, Central, CentralField, Variant, open_choice
from rustgen.emit_central import central_boxed
from rustgen.out import Out
from rustgen.shape import camel, choices, least, rust_str, snake, target
from rustgen.xsd import XML_NAMESPACE, Child, Group, Node


class TypeWriter:
    """Writes, per GAEB type, the shape of every variant and the functions
    that read and write the central type by a shape."""

    def __init__(
        self, centrals: dict[str, Central], variant_of: dict[int, Variant]
    ) -> None:
        self.centrals = centrals
        self.variant_of = variant_of

    def module(self, c: Central, variants: list[Variant]) -> str:
        ids = {key: i for i, key in enumerate(c.fields)}
        if len(ids) > 64:
            raise ValueError(f"{c.name}: more than 64 fields")
        body = Out()
        for v in variants:
            self.shape(body, c, v, ids)
        body()
        body(f"impl central::{c.rust} {{")
        self.read(body, c, ids)
        body()
        self.write(body, c, ids, variants)
        if c.has_items:
            self.write_items(body, c)
        self.present(body, c, ids, variants)
        body("}")
        text = "\n".join(body.lines)
        o = Out()
        o(f"//! The GAEB type `{c.name}`: its shape in the XSDs, reading and writing.")
        o()
        uses = [
            (r"Node<", "use roxmltree::Node;"),
            (r"central::", "use super::super::central;"),
            (r"Hand::", "use super::super::open::Open as _;"),
            (r"Decimal::", "use crate::Decimal;"),
            (r"Hand::", "use crate::model::Hand;"),
            (r"Origin::", "use crate::model::Origin;"),
            (r"Seen::", "use crate::model::Seen;"),
            (r"&mut To\b", "use crate::model::To;"),
            (r"Attribute::", "use crate::shape::Attribute;"),
            (r"Choice::", "use crate::shape::Choice;"),
            (r"Content::", "use crate::shape::Content;"),
            (r"Kind::", "use crate::shape::Kind;"),
            (r"Particle::", "use crate::shape::Particle;"),
            (r"Shape\b", "use crate::shape::Shape;"),
            (r"&'static Slot\b", "use crate::shape::Slot;"),
            (r"Step::", "use crate::shape::Step;"),
            (r"UNBOUNDED\b", "use crate::shape::UNBOUNDED;"),
            (r"bit\(", "use crate::shape::bit;"),
            (r"fields\(&\[", "use crate::shape::fields;"),
            (r"Xml::", "use crate::xml::Xml;"),
            (r"&mut Reader\b", "use crate::xml::Reader;"),
            (r"&mut Writer\b", "use crate::xml::Writer;"),
            (r"elements\(n", "use crate::xml::elements;"),
        ]
        for needle, line in uses:
            if re.search(r"(?<![\w:.])" + needle, text):
                o(line)
        o.lines += body.lines
        return o.text()

    # The shapes.

    def shape(self, o: Out, c: Central, v: Variant, ids: dict[str, int]) -> None:
        sh, n = v.shape, v.node
        o()
        o(f"/// A shape of `{c.name}`.")
        o(f"pub(crate) static {v.rust}: Shape = Shape::new(")
        o("    &[")
        for f in sh.attrs:
            if not f.namespace:
                o(f"        Attribute::new({ids[f.key]}, {rust_str(f.name)}),")
            elif f.namespace == XML_NAMESPACE:
                o(
                    f"        Attribute::within({ids[f.key]}, {rust_str(f.name)}, {rust_str(f.namespace)}),"
                )
            else:
                raise ValueError(f"attribute {f.name} in namespace {f.namespace}")
        o("    ],")
        if sh.value:
            o("    Content::Text,")
        elif n.content is None:
            o("    Content::Empty,")
        else:
            o("    Content::Elements(&[")
            for row in self.particles(c, v, n.content, ids):
                o(f"        {row},")
            o("    ]),")
        o("    &[")
        for group in choices(n.content) if n.content else []:
            if open_choice(c, v, group):
                fields = [sh.flat[k] for k in group]
                name = " or ".join(dict.fromkeys(f.name for f in fields))
                listed = ", ".join(str(ids[k]) for k in group)
                o(f"        Choice::new(&[{listed}], {rust_str(name)}),")
        o("    ],")
        o(");")

    def particles(
        self, c: Central, v: Variant, p: Group | Child, ids: dict[str, int]
    ) -> list[str]:
        lo = p.min
        hi = "UNBOUNDED" if p.max is None else str(p.max)
        if isinstance(p, Group):
            if p.model not in {"sequence", "choice"}:
                raise ValueError(f"{c.name}: a group of the model {p.model}")
            inside = [r for i in p.items for r in self.particles(c, v, i, ids)]
            return [f"Particle::{p.model}({lo}, {hi}, {len(inside)})", *inside]
        sh = v.shape
        key = p.field_key
        f = sh.flat.get(key) or (sh.items or {})[key]
        head = f"{ids[key]}, {rust_str(p.name)}, {lo}, {hi}"
        kind = target(p)
        if isinstance(p.node, Node):
            child = self.variant_of[p.node.key]
            row = (
                f"Particle::child({head}, &super::{child.central.module}::{child.rust})"
            )
        else:
            row = f"Particle::{kind}({head})"
        assert v.node.content is not None
        calls = [
            (".many()", f.many),
            (
                ".required()",
                key in sh.flat
                and not c.fields[key].member
                and least(v.node.content, key) > 0,
            ),
            (f".namespace({rust_str(p.namespace or '')})", bool(p.namespace)),
        ]
        facets = f.facets if kind != "xml" else ()
        return [row + modifiers(calls, facets)]

    # Reading.

    def read(self, o: Out, c: Central, ids: dict[str, int]) -> None:
        o(
            "    pub(crate) fn read(r: &mut Reader, n: Node<'_, '_>, s: &'static Shape) -> Self {"
        )
        o("        let mut c = Self { at: Origin::of(n), ..Self::default() };")
        o("        r.open(n);")
        unexpected = "r.unexpected_attribute(n, a.name(), a.namespace(), a.value())"
        attributes = [cf for cf in c.fields.values() if cf.attr]
        o("        for a in n.attributes() {")
        if attributes:
            o(
                "            match s.attribute(a.namespace(), a.name()).map(|x| x.field) {"
            )
            for cf in attributes:
                (kind,) = cf.targets
                value = (
                    "Some(a.value().to_owned())"
                    if kind == "text"
                    else "r.decimal(a.value())"
                )
                o(f"                Some({ids[cf.key]}) => c.{cf.rust} = {value},")
            o(f"                _ => {unexpected},")
            o("            }")
        else:
            o(f"            {unexpected};")
        o("        }")
        if c.value:
            value = {"text": "Some(r.content(n))", "number": "r.content_decimal(n)"}
            o("        if s.text() {")
            o(f"            c.value = {value[c.value]};")
            o("        }")
        o("        let mark = r.begin(n, s);")
        fields = [cf for cf in c.fields.values() if not cf.attr]
        if fields:
            o("        for e in elements(n, s) {")
            o("            let Some(slot) = r.slot(e, s) else {")
            o("                continue;")
            o("            };")
            o("            match slot.field {")
            for cf in fields:
                simple = {"text": "text_into", "number": "decimal_into"}
                (kind, *more) = sorted(cf.targets)
                if kind in simple and not more and not cf.many and not cf.open:
                    read = f"r.{simple[kind]}(e, &mut c.{cf.rust}, slot)"
                    o(f"                {ids[cf.key]} => {read},")
                    continue
                o(f"                {ids[cf.key]} => {{")
                o(f"                    let x = {self.read_value(c, cf)};")
                o(f"                    {self.store(c, cf)};")
                o("                }")
            o("                _ => {}")
            o("            }")
            o("        }")
        o("        c.kept = r.close(n, s, mark);")
        o("        c")
        o("    }")

    def read_value(self, c: Central, cf: CentralField) -> str:
        """An expression giving Option<central value> of the element `e`."""
        dst_box = central_boxed(cf, as_member=cf.member)

        def one(t: str) -> str:
            leaves = {
                "text": "r.text(e)",
                "number": "r.text_decimal(e)",
                "xml": "Some(Xml::of(e))",
            }
            if t not in leaves and not cf.open:
                value = f"central::{camel(t)}::read(r, e, slot.shape())"
                return f"Some(Box::new({value}))" if dst_box else f"Some({value})"
            value = (
                leaves.get(t) or f"Some(central::{camel(t)}::read(r, e, slot.shape()))"
            )
            if cf.open:
                value += f".map(Hand::{c.module}_{snake(cf.name)}_{snake(t)}_in)"
            elif cf.promoted:
                value += f".map(|v| central::{camel(cf.target)} {{ at: Origin::of(e), value: Some(v), ..Default::default() }})"
            return f"{value}.map(Box::new)" if dst_box else value

        return self.by_kind(cf, one)

    def by_kind(self, cf: CentralField, one: Callable[[str], str]) -> str:
        """`one(target)`, or a match on the slot's kind where the XSDs differ."""
        targets = sorted(cf.targets)
        if len(targets) == 1:
            return one(targets[0])
        kinds = {"text": "Text", "number": "Number", "xml": "Xml"}
        leaves = [t for t in targets if t in kinds]
        types = [t for t in targets if t not in kinds]
        if len(types) > 1:
            raise ValueError(f"{cf.name}: two GAEB types")
        rest = types or leaves[-1:]
        arms = [f"Kind::{kinds[t]} => {one(t)}," for t in leaves if t not in rest]
        arms.append(f"_ => {one(rest[0])},")
        return "match slot.kind { " + " ".join(arms) + " }"

    def store(self, c: Central, cf: CentralField) -> str:
        """A statement that stores the read value `x` in the central field."""
        once = any(cf.key in sh.flat and not sh.flat[cf.key].many for sh in c.shapes)
        if cf.member:
            member = f"central::{c.rust}Member::{camel(cf.name)}"
            if once:
                raise ValueError(
                    f"{c.name}/{cf.name}: a member that an XSD allows once"
                )
            return f"c.items.extend(x.map({member}))"
        if cf.many:
            return (
                f"r.put(&mut c.{cf.rust}, x, slot)"
                if once
                else f"c.{cf.rust}.extend(x)"
            )
        return f"r.set(&mut c.{cf.rust}, x, slot.name)"

    # Writing.

    def write(
        self, o: Out, c: Central, ids: dict[str, int], variants: list[Variant]
    ) -> None:
        o("    pub(crate) fn write(")
        o("        &mut self,")
        o("        w: &mut Writer,")
        o("        name: &'static str,")
        o("        s: &'static Shape,")
        o("        to: &mut To,")
        o("    ) {")
        o("        if let Some(xml) = to.kept(self.kept.as_deref(), self.at) {")
        o("            to.require(s, self.present());")
        o("            w.xml(xml);")
        o("            return;")
        o("        }")
        o("        to.unkeep(&mut self.kept);")
        o("        to.start(w, name, &mut self.at);")
        self.write_head(o, c, ids)
        arms = Out()
        for cf in c.flat():
            if not cf.attr:
                arms(
                    f"                {ids[cf.key]} => {self.write_field(c, cf, ids)},"
                )
        placed = [cf for cf in c.members() if any(cf.key in sh.flat for sh in c.shapes)]
        if placed:
            listed = " | ".join(str(ids[cf.key]) for cf in placed)
            arms(f"                {listed} => self.write_placed(w, slot, to),")
        fallible = any("have &=" in line for line in arms.lines)
        o(f"        let {'mut ' if fallible else ''}have = self.present();")
        if c.has_items and arms.lines:
            o("        if !s.has_group() {")
            o("            self.write_items(w, s, to);")
            o("        }")
        if arms.lines:
            o("        for step in s.steps() {")
            o("            let Step::Element(slot) = step else {")
            if c.has_items:
                o("                self.write_items(w, s, to);")
            o("                continue;")
            o("            };")
            o("            match slot.field {")
            o.lines += arms.lines
            o("                _ => {}")
            o("            }")
            o("        }")
        elif c.has_items:
            o("        self.write_items(w, s, to);")
        if c.has_items:
            o(f"        to.settle(&mut self.items, s, central::{c.rust}Member::field);")
        o("        to.end(w, name, s, have, &mut self.kept);")
        o("    }")
        if placed:
            self.write_placed(o)

    def write_head(self, o: Out, c: Central, ids: dict[str, int]) -> None:
        """The attributes and the text, and what the XSD has no place for."""
        for cf in c.fields.values():
            if cf.attr:
                (kind,) = cf.targets
                value = (
                    f"self.{cf.rust}.as_deref()"
                    if kind == "text"
                    else f"self.{cf.rust}.as_ref().map(Decimal::lexical)"
                )
                o(f"        w.field(s, {ids[cf.key]}, {value});")
        if c.value:
            write = "value" if c.value == "text" else "decimal"
            o(f"        to.{write}(w, s, &mut self.value);")
        for cf in c.flat():
            name = rust_str(cf.name)
            absent = "absent_attribute" if cf.attr else "absent"
            o(f"        to.{absent}(s, {ids[cf.key]}, &mut self.{cf.rust}, {name});")

    def write_leaf(self, kind: str, x: str, *, checked: bool) -> str:
        """Write the simple value `x` as the element of `slot`."""
        if kind == "xml":
            return f"w.any(slot, {x})"
        if checked:
            return f"to.{kind}(w, slot, {x})"
        element = {"text": "text_element", "number": "decimal_element"}[kind]
        return f"w.{element}(slot.name, {x})"

    def write_value(self, c: Central, cf: CentralField, lost: str, place: str) -> str:
        """Write the central value `x` in the place of `slot` and leave it as
        this XSD holds it; `lost` is what to do when the value has no form in
        this XSD, and `place` is the value to assign to."""

        def one(t: str) -> str:
            if cf.open:
                hand = f"Hand::{c.module}_{snake(cf.name)}_{snake(t)}"
                if t in LEAF_RUST:
                    y, written = "y", self.write_leaf(t, "&y", checked=False)
                else:
                    y, written = "mut y", "y.write(w, slot.name, slot.shape(), to)"
                kept = f"{{ {written}; if to.settles() {{ {place} = {hand}_in(y); }} }}"
                return (
                    f"match {hand}_out(x, to) {{ Some({y}) => {kept}, None => {lost} }}"
                )
            if cf.promoted and t in LEAF_RUST:
                written = self.write_leaf(t, "&y", checked=False)
                kept = f"{{ let at = {written}; if to.settles() {{ x.keep_only(y, at); }} }}"
                return f"match x.value_only(slot.name, to) {{ Some(y) => {kept}, None => {lost} }}"
            if t in LEAF_RUST:
                return self.write_leaf(t, "x", checked=True)
            return "x.write(w, slot.name, slot.shape(), to)"

        return self.by_kind(cf, one)

    def write_field(self, c: Central, cf: CentralField, ids: dict[str, int]) -> str:
        """Write a field outside the repeated group, in the place of `slot`."""
        lost = f"{{ have &= !bit({ids[cf.key]}); to.read_instead(); }}"
        body = self.write_value(c, cf, lost, "*x")
        to = "to" if re.search(r"\bto\b", body) else "_"
        if cf.many:
            return f"to.all(slot, &mut self.{cf.rust}, |x, {to}| {body})"
        ref = "as_deref_mut" if central_boxed(cf, as_member=False) else "as_mut"
        return f"to.one(slot, self.{cf.rust}.{ref}(), |x, {to}| {body})"

    def write_items(self, o: Out, c: Central) -> None:
        member = f"central::{c.rust}Member"
        o()
        o("    // The repeated group, and what the XSD has no place for.")
        o(
            "    fn write_items(&mut self, w: &mut Writer, s: &'static Shape, to: &mut To) {"
        )
        o("        let mut seen = Seen::default();")
        o("        for m in &mut self.items {")
        o("            let index = seen.next(m.field());")
        o("            match s.slot(m.field()) {")
        o("                Some((slot, true)) => {")
        o("                    to.enter(m.name(), index);")
        o("                    Self::write_member(m, w, slot, to);")
        o("                    to.leave();")
        o("                }")
        o("                Some((_, false)) => {}")
        o("                None => {")
        o("                    to.enter(m.name(), index);")
        o("                    to.lose_here();")
        o("                    to.leave();")
        o("                }")
        o("            }")
        o("        }")
        o("    }")
        o()
        o(
            f"    fn write_member(m: &mut {member}, w: &mut Writer, slot: &'static Slot, to: &mut To) {{"
        )
        o("        to.wrote(slot.field);")
        o("        match m {")
        for cf in c.members():
            place = "**x" if central_boxed(cf, as_member=True) else "*x"
            written = self.write_value(c, cf, "to.read_instead()", place)
            o(f"            {member}::{camel(cf.name)}(x) => {written},")
        o("        }")
        o("    }")

    def write_placed(self, o: Out) -> None:
        o()
        o("    // Members of the repeated group that this XSD holds outside a group:")
        o("    // the first one, or all of them where the XSD allows several.")
        o(
            "    fn write_placed(&mut self, w: &mut Writer, slot: &'static Slot, to: &mut To) {"
        )
        o(
            "        let members = self.items.iter_mut().filter(|m| m.field() == slot.field);"
        )
        o("        for (i, m) in members.enumerate() {")
        o("            to.enter(m.name(), i + 1);")
        o("            if i == 0 || slot.many {")
        o("                Self::write_member(m, w, slot, to);")
        o("            } else {")
        o("                to.lose_here();")
        o("            }")
        o("            to.leave();")
        o("        }")
        o("    }")

    def present(
        self, o: Out, c: Central, ids: dict[str, int], variants: list[Variant]
    ) -> None:
        """The fields an XSD can require: which of them the value has."""
        asked: set[str] = set()
        for v in variants:
            content = v.node.content
            if content is None:
                continue
            asked |= {
                k for k in v.shape.flat if least(content, k) and not c.fields[k].member
            }
            for group in choices(content):
                if open_choice(c, v, group):
                    asked |= set(group)
        o()
        o("    // The fields that an XSD requires and that this value has.")
        o("    fn present(&self) -> u64 {")
        o("        fields(&[")
        for cf in c.flat():
            if cf.key in asked:
                has = (
                    f"!self.{cf.rust}.is_empty()"
                    if cf.many
                    else f"self.{cf.rust}.is_some()"
                )
                o(f"            ({ids[cf.key]}, {has}),")
        o("        ])")
        o("    }")


FACETS = {"maxLength": "length", "totalDigits": "digits", "fractionDigits": "fraction"}


def modifiers(
    calls: Iterable[tuple[str, bool]], facets: Iterable[tuple[str, int]]
) -> str:
    """The calls that follow a particle of a shape table."""
    row = "".join(call for call, wanted in calls if wanted)
    return row + "".join(f".{FACETS[facet]}({value})" for facet, value in facets)
