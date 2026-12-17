"""Rust output: the central model and the hand conversions it asks for."""

from __future__ import annotations

from collections import defaultdict

from rustgen.central import LEAF_RUST, Central, CentralField
from rustgen.out import Out
from rustgen.shape import camel, rust_str, snake
from rustgen.xsd import DECIMAL_FIELDS, HINTS


def complex_field(f: CentralField) -> bool:
    return f.open or f.target not in LEAF_RUST


def central_boxed(f: CentralField, *, as_member: bool) -> bool:
    """Single complex values are boxed, so that a struct does not hold its subtree."""
    return complex_field(f) and (as_member or not f.many)


def box(t: str, *, boxed: bool) -> str:
    return f"Box<{t}>" if boxed else t


def central_type(c: Central, f: CentralField) -> str:
    if f.open:
        return f"crate::model::{c.rust}{camel(f.name)}"
    t = f.target
    return LEAF_RUST.get(t) or f"{camel(t)}"


def emit_struct(o: Out, c: Central) -> None:
    o()
    o(f"/// The GAEB type `{c.name}`.")
    o("#[derive(Clone, Debug, Default, PartialEq)]")
    o(f"pub struct {c.rust} {{")
    for f in c.flat():
        t = box(central_type(c, f), boxed=central_boxed(f, as_member=False))
        kind = "attribute" if f.attr else "element"
        o(f"    /// The {kind} `{f.name}`.")
        o(f"    pub {f.rust}: {'Vec' if f.many else 'Option'}<{t}>,")
    if c.value:
        o("    /// The text content.")
        o(f"    pub value: Option<{LEAF_RUST[c.value]}>,")
    if c.has_items:
        o("    /// The child elements of the repeated group, in document order.")
        o(f"    pub items: Vec<{c.rust}Member>,")
    o("    /// The element as written, when it does not fit its XSD.")
    o("    pub(crate) kept: Option<Box<Kept>>,")
    o("    /// Where the element was read from.")
    o("    pub(crate) at: Origin,")
    o("}")


def emit_members(o: Out, c: Central) -> None:
    o()
    o(f"/// A child element of the repeated group of `{c.name}`.")
    o("#[derive(Clone, Debug, PartialEq)]")
    o(f"pub enum {c.rust}Member {{")
    for f in c.members():
        t = box(central_type(c, f), boxed=central_boxed(f, as_member=True))
        o(f"    /// The element `{f.name}`.")
        o(f"    {camel(f.name)}({t}),")
    o("}")
    o()
    o(f"impl {c.rust}Member {{")
    o("    /// The element name.")
    o("    #[must_use]")
    o("    pub fn name(&self) -> &'static str {")
    o("        match self {")
    for f in c.members():
        o(f"            Self::{camel(f.name)}(_) => {rust_str(f.name)},")
    o("        }")
    o("    }")
    o()
    o("    // The field of the central type that holds the element.")
    o("    pub(crate) fn field(&self) -> u32 {")
    o("        match self {")
    ids = {key: i for i, key in enumerate(c.fields)}
    for f in c.members():
        o(f"            Self::{camel(f.name)}(_) => {ids[f.key]},")
    o("        }")
    o("    }")
    o("}")


def emit_central(centrals: dict[str, Central], roots: list[str]) -> str:
    o = Out()
    o(
        "//! The central model: every GAEB type with the union of its fields over all XSDs."
    )
    o()
    o("use crate::Decimal;")
    o("use crate::model::{Kept, Origin};")
    o("use crate::xml::Xml;")
    o()
    o("/// The root element of a document, by the XSD type of its entry element.")
    o("#[derive(Clone, Debug, PartialEq)]")
    o("pub enum Root {")
    for r in roots:
        o(f"    /// The entry type `{r}`.")
        o(f"    {camel(r)}({camel(r)}),")
    o("}")
    for c in sorted(centrals.values(), key=lambda c: c.rust):
        emit_struct(o, c)
        if c.has_items:
            emit_members(o, c)
    emit_elements(o, centrals)
    emit_decimals(o, centrals, roots)
    return o.text()


def element_names(
    centrals: dict[str, Central], roots: list[str]
) -> dict[str, set[str]]:
    """The names of the elements of each GAEB type, in every version."""
    names: dict[str, set[str]] = defaultdict(set)
    for r in roots:
        names[r].add("GAEB")
    for c in centrals.values():
        # A version may spell an element differently, see hints.toml.
        spelled = defaultdict(set)
        for old, new in HINTS["names"].get(c.name, {}).items():
            spelled[new].add(old)
        for f in c.fields.values():
            if f.attr:
                continue
            for t in f.targets - set(LEAF_RUST):
                names[t] |= {f.name, *spelled[f.name]}
    return names


def emit_decimals(o: Out, centrals: dict[str, Central], roots: list[str]) -> None:
    """The decimal elements, by the name of the element that holds them."""
    names = element_names(centrals, roots)
    pairs = {
        (parent, f.name)
        for c in centrals.values()
        for f in c.fields.values()
        if not f.attr and (c.name, f.name) in DECIMAL_FIELDS
        for parent in names[c.name]
    }
    o()
    o("/// The elements whose XSD type is a decimal: the name of the element that")
    o("/// holds one, and its own name.")
    o("pub(crate) const DECIMALS: &[(&str, &str)] = &[")
    for parent, name in sorted(pairs):
        o(f"    ({rust_str(parent)}, {rust_str(name)}),")
    o("];")


def child_fields(c: Central) -> list[CentralField | None]:
    """The fields holding elements of a GAEB type, None for the repeated group."""
    out: list[CentralField | None] = []
    for f in c.fields.values():
        if f.member:
            if None not in out:
                out.append(None)
        elif not f.attr and not f.open and f.target not in LEAF_RUST:
            out.append(f)
    return out


def emit_elements(o: Out, centrals: dict[str, Central]) -> None:
    ordered = sorted(centrals.values(), key=lambda c: c.rust)
    o()
    o("/// An element of the central model, of any GAEB type.")
    o("#[derive(Clone, Copy, Debug)]")
    o("pub enum Element<'a> {")
    for c in ordered:
        o(f"    /// The GAEB type `{c.name}`.")
        o(f"    {c.rust}(&'a {c.rust}),")
    o("}")
    o()
    o("impl<'a> Element<'a> {")
    emit_method(
        o,
        ["Where the element was read from."],
        "#[must_use]\n    pub const fn at(self) -> Origin",
        [f"            Self::{c.rust}(x) => x.at," for c in ordered],
    )
    o()
    emit_method(
        o,
        ["The element as written, if it did not fit its XSD."],
        "#[must_use]\n    pub fn kept(self) -> Option<&'a Kept>",
        [f"            Self::{c.rust}(x) => x.kept.as_deref()," for c in ordered],
    )
    o()
    emit_method(
        o,
        [
            'Call `f` with the text of the element\'s simple content, named `""`,',
            "and the name and text of each child element with simple content.",
        ],
        "pub fn values(self, f: &mut dyn FnMut(&'static str, &'a str))",
        [line for c in ordered for line in arm(c, value_lines(c), "{}")],
    )
    o()
    emit_method(
        o,
        [
            "Call `f` with the name and value of each attribute, in the order of the XSD."
        ],
        "pub fn attributes(self, f: &mut dyn FnMut(&'static str, &'a str))",
        [line for c in ordered for line in arm(c, attribute_lines(c), "{}")],
    )
    o()
    emit_method(
        o,
        [
            "Call `f` with the name and value of each child element of a GAEB",
            "type, in the order of the XSD.",
        ],
        "pub fn children(self, f: &mut dyn FnMut(&'static str, Self))",
        [line for c in ordered for line in arm(c, child_lines(c, "&", "Self"), "{}")],
    )
    o("}")
    emit_elements_mut(o, ordered)


def emit_method(o: Out, doc: list[str], signature: str, arms: list[str]) -> None:
    """A method that matches on the element, one arm per GAEB type."""
    for line in doc:
        o(f"    /// {line}")
    o(f"    {signature} {{")
    o("        match self {")
    for line in arms:
        o(line)
    o("        }")
    o("    }")


def arm(c: Central, lines: list[str], empty: str) -> list[str]:
    """The match arm of one GAEB type: a block of lines, or `empty` without."""
    if not lines:
        comma = "" if empty == "{}" else ","
        return [f"            Self::{c.rust}(_) => {empty}{comma}"]
    return [f"            Self::{c.rust}(x) => {{", *lines, "            }"]


def lexical(target: str) -> str:
    return "y.lexical()" if target == "number" else "y"


def present(cf: CentralField, call: str, ref: str = "&") -> list[str]:
    """Call for each value of a field: a loop for a list, else an `if let`."""
    if cf.many:
        head = f"                for y in {ref}x.{cf.rust} {{"
    else:
        head = f"                if let Some(y) = {ref}x.{cf.rust} {{"
    return [head, f"                    {call}", "                }"]


def value_lines(c: Central) -> list[str]:
    lines = []
    if c.value in ("text", "number"):
        lines += [
            "                if let Some(y) = &x.value {",
            f'                    f("", {lexical(c.value)});',
            "                }",
        ]
    leaves = [
        cf
        for cf in c.fields.values()
        if not cf.attr and not cf.open and cf.target in ("text", "number")
    ]
    for cf in leaves:
        if not cf.member:
            lines += present(cf, f"f({rust_str(cf.name)}, {lexical(cf.target)});")
    members = [cf for cf in leaves if cf.member]
    if members:
        lines += [
            "                for m in &x.items {",
            "                    match m {",
        ]
        lines += [
            f"                        {c.rust}Member::{camel(cf.name)}(y) => f({rust_str(cf.name)}, {lexical(cf.target)}),"
            for cf in members
        ]
        lines += [
            "                        _ => {}",
            "                    }",
            "                }",
        ]
    return lines


def attribute_lines(c: Central) -> list[str]:
    return [
        line
        for cf in c.fields.values()
        if cf.attr and not cf.open
        for line in present(cf, f"f({rust_str(cf.name)}, {lexical(cf.target)});")
    ]


def child_lines(c: Central, ref: str, kind: str) -> list[str]:
    """Call `f` for each child element of a GAEB type, as `kind`."""
    lines = []
    for cf in child_fields(c):
        if cf is not None:
            lines += present(
                cf, f"f({rust_str(cf.name)}, {kind}::{camel(cf.target)}(y));", ref
            )
            continue
        lines += [
            f"                for m in {ref}x.items {{",
            "                    match m {",
        ]
        for m in c.members():
            member = f"                        {c.rust}Member::{camel(m.name)}"
            if m.open or m.target in LEAF_RUST:
                lines.append(f"{member}(_) => {{}}")
            else:
                lines.append(
                    f"{member}(y) => f({rust_str(m.name)}, {kind}::{camel(m.target)}(y)),"
                )
        lines += ["                    }", "                }"]
    return lines


def emit_elements_mut(o: Out, ordered: list[Central]) -> None:
    o()
    o("/// An element of the central model that can be changed.")
    o("#[derive(Debug)]")
    o("pub enum ElementMut<'a> {")
    for c in ordered:
        o(f"    /// The GAEB type `{c.name}`.")
        o(f"    {c.rust}(&'a mut {c.rust}),")
    o("}")
    o()
    o("impl<'a> ElementMut<'a> {")
    emit_method(
        o,
        ["The element, to read."],
        "#[must_use]\n    pub fn shared(&self) -> Element<'_>",
        [f"            Self::{c.rust}(x) => Element::{c.rust}(x)," for c in ordered],
    )
    o()
    emit_method(
        o,
        ["The element, to change it again."],
        "pub fn reborrow(&mut self) -> ElementMut<'_>",
        [f"            Self::{c.rust}(x) => ElementMut::{c.rust}(x)," for c in ordered],
    )
    o()
    emit_method(
        o,
        [
            "Call `f` with the name of each child element of a GAEB type and the",
            "element, in the order of the XSD.",
        ],
        "pub fn children_mut(self, f: &mut dyn FnMut(&'static str, ElementMut<'_>))",
        [
            line
            for c in ordered
            for line in arm(c, child_lines(c, "&mut ", "ElementMut"), "{}")
        ],
    )
    o()
    emit_method(
        o,
        [
            "Forget where the element was read from: it now belongs to another",
            "document.",
        ],
        "pub fn forget_origin(self)",
        [
            f"            Self::{c.rust}(x) => x.at = Origin::default(),"
            for c in ordered
        ],
    )
    o()
    emit_method(
        o,
        [
            "The single child element of a GAEB type with this name, created",
            "empty if absent.",
        ],
        "pub fn child(self, name: &str) -> Option<ElementMut<'a>>",
        [line for c in ordered for line in single_arm(c)],
    )
    o()
    emit_method(
        o,
        [
            "Set or, with `None`, remove a child element with simple content, or",
            "an attribute named with a leading `@`. Returns false if the type",
            "has no such child or the value is no decimal where one is required.",
        ],
        "pub fn set(self, name: &str, value: Option<&str>) -> bool",
        [line for c in ordered for line in set_arm(c)],
    )
    o()
    emit_copy(o, ordered)
    o()
    emit_method(
        o,
        [
            "Remove the child elements for which `keep` is false. `keep` gets the",
            "name and, for an element of a GAEB type, the element.",
        ],
        "pub fn retain(self, keep: &mut dyn FnMut(&'static str, Option<Element<'_>>) -> bool)",
        [line for c in ordered for line in arm(c, retain_lines(c), "{}")],
    )
    o("}")


def name_arm(c: Central, cases: list[str], empty: str) -> list[str]:
    """A match arm of one GAEB type that matches the name of a child."""
    if not cases:
        return [f"            Self::{c.rust}(_) => {empty},"]
    return [
        f"            Self::{c.rust}(x) => match name {{",
        *cases,
        f"                _ => {empty},",
        "            },",
    ]


def single_arm(c: Central) -> list[str]:
    singles = [
        cf
        for cf in c.flat()
        if not cf.attr and not cf.many and not cf.open and cf.target not in LEAF_RUST
    ]
    cases = [
        f"                {rust_str(cf.name)} => Some(ElementMut::{camel(cf.target)}(x.{cf.rust}.get_or_insert_default())),"
        for cf in singles
    ]
    return name_arm(c, cases, "None")


def set_arm(c: Central) -> list[str]:
    cases = []
    for cf in c.flat():
        if cf.many or cf.open or cf.target not in ("text", "number"):
            continue
        key = rust_str(("@" if cf.attr else "") + cf.name)
        if cf.target == "number":
            cases += [
                f"                {key} => match value {{",
                "                    None => {",
                f"                        x.{cf.rust} = None;",
                "                        true",
                "                    }",
                f"                    Some(v) => {{ x.{cf.rust} = Decimal::parse(v); x.{cf.rust}.is_some() }}",
                "                },",
            ]
        else:
            cases += [
                f"                {key} => {{",
                f"                    x.{cf.rust} = value.map(str::to_owned);",
                "                    true",
                "                }",
            ]
    return name_arm(c, cases, "false")


def emit_copy(o: Out, ordered: list[Central]) -> None:
    o("    /// Take the child elements of one name from an element of the same type.")
    o("    /// Returns false if the types differ or have no such child.")
    o("    pub fn copy(self, from: Element<'_>, name: &str) -> bool {")
    o("        match (self, from) {")
    for c in ordered:
        fields = [cf for cf in c.flat() if not cf.attr]
        if not fields:
            continue
        o(f"            (Self::{c.rust}(x), Element::{c.rust}(y)) => match name {{")
        for cf in fields:
            o(f"                {rust_str(cf.name)} => {{")
            o(f"                    x.{cf.rust}.clone_from(&y.{cf.rust});")
            o("                    true")
            o("                }")
        o("                _ => false,")
        o("            },")
    o("            _ => false,")
    o("        }")
    o("    }")


def retain_field(cf: CentralField) -> list[str]:
    name = rust_str(cf.name)
    typed = not (cf.open or cf.target in LEAF_RUST)
    if cf.many:
        arg = f"Some(Element::{camel(cf.target)}(y))" if typed else "None"
        var = "y" if typed else "_"
        return [f"                x.{cf.rust}.retain(|{var}| keep({name}, {arg}));"]
    if typed:
        test = f"x.{cf.rust}.as_deref().is_some_and(|y| !keep({name}, Some(Element::{camel(cf.target)}(y))))"
    else:
        test = f"x.{cf.rust}.is_some() && !keep({name}, None)"
    return [
        f"                if {test} {{",
        f"                    x.{cf.rust} = None;",
        "                }",
    ]


def retain_lines(c: Central) -> list[str]:
    lines = [line for cf in c.flat() if not cf.attr for line in retain_field(cf)]
    if c.has_items:
        lines.append("                x.items.retain(|m| match m {")
        for m in c.members():
            member = f"                    {c.rust}Member::{camel(m.name)}"
            name = rust_str(m.name)
            if m.open or m.target in LEAF_RUST:
                lines.append(f"{member}(_) => keep({name}, None),")
            else:
                lines.append(
                    f"{member}(y) => keep({name}, Some(Element::{camel(m.target)}(y))),"
                )
        lines.append("                });")
    return lines


def emit_open(centrals: dict[str, Central]) -> tuple[str, list[str]]:
    """Functions without a body for the fields whose XSD types differ."""
    o = Out()
    o("//! Conversions the generator cannot write: the same child element has")
    o("//! types in different XSDs that cannot be copied into each other.")
    o("//! `crate::model` implements them.")
    o()
    o("use super::central;")
    o("use crate::Decimal;")
    o("use crate::model::To;")
    o("use crate::xml::Xml;")
    o()
    o("/// One function per field and XSD type, in both directions.")
    o("pub(crate) trait Open {")
    names = []
    for c in sorted(centrals.values(), key=lambda c: c.rust):
        for f in c.fields.values():
            if not f.open:
                continue
            for t in sorted(f.targets):
                source = LEAF_RUST.get(t) or f"central::{camel(t)}"
                fn = f"{c.module}_{snake(f.name)}_{snake(t)}"
                hand = f"crate::model::{c.rust}{camel(f.name)}"
                o(f"    /// `{c.name}/{f.name}` from the XSD type `{t}`.")
                o(f"    fn {fn}_in(value: {source}) -> {hand};")
                o(f"    /// `{c.name}/{f.name}` for an XSD whose type is `{t}`.")
                o(f"    fn {fn}_out(value: &{hand}, to: &mut To) -> Option<{source}>;")
                names.append(fn)
    o("}")
    return o.text(), names


def value_only(c: Central) -> list[str]:
    """For a type with text that some XSDs hold as plain text."""
    t = LEAF_RUST[c.value or "text"]
    lines = [
        f"impl {c.rust} {{",
        "    /// The text alone, for an XSD where the element has no attributes.",
        f"    pub(crate) fn value_only(&self, name: &'static str, to: &mut crate::model::To) -> Option<{t}> {{",
        "        to.enter(name, 0);",
    ]
    for f in c.flat():
        if f.many:
            lines.append(
                f"        to.lose_all(self.{f.rust}.len(), {rust_str(f.name)});"
            )
        elif f.attr:
            lines.append(
                f"        to.lose_attribute(self.{f.rust}.is_some(), {rust_str(f.name)});"
            )
        else:
            lines.append(
                f"        to.lose_all(usize::from(self.{f.rust}.is_some()), {rust_str(f.name)});"
            )
    lines += [
        "        to.leave();",
        "        self.value.clone()",
        "    }",
        "",
        "    /// Leave the text alone, as such an XSD holds the element that",
        "    /// starts at `at` in the written text.",
        f"    pub(crate) fn keep_only(&mut self, value: {t}, at: usize) {{",
        "        *self = Self {",
        "            at: crate::model::Origin(Some(at)),",
        "            value: Some(value),",
        "            ..Self::default()",
        "        };",
        "    }",
        "}",
    ]
    return lines
