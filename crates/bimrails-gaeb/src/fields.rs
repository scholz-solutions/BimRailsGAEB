//! Reading and writing the fields of the model by their annotations.
//!
//! `#[derive(Gaeb)]` implements [`Read`] and [`Write`] for each type from a
//! table of its [`Member`]s; the functions here interpret that table. So one
//! model serves all versions and phases, and what differs is data.
//! Reading takes elements by name in any order and checks no rule; writing
//! follows the order of the fields and checks all of them.

use crate::Error;
use crate::rules::{
    self, Clause, Cond, Cx, Format, Valued, check_digits, check_max_len, check_range, check_values,
    holds, value,
};
use crate::xml::{self, Element, trim};

/// A type read from an element or attribute, or from a child if it is a
/// choice of elements.
pub(crate) trait Read: Sized {
    fn read(element: &Element, cx: &Cx<'_>) -> Result<Self, Error>;

    /// The fields of a struct or the variants of a choice.
    fn members() -> &'static [Member] {
        &[]
    }

    /// Whether the type has any content in the element.
    fn present(element: &Element, cx: &Cx<'_>) -> bool {
        let members = Self::members();
        members.is_empty()
            || members
                .iter()
                .any(|m| !m.find(element, None, cx).is_empty())
    }
}

/// A type written into an element; a choice adds its child to it.
pub(crate) trait Write {
    fn write(&self, element: &mut Element, cx: &Cx<'_>) -> Result<(), Error>;
}

/// The annotations of a field or of a variant of a choice.
pub(crate) struct Member {
    /// Names of the elements down to the value. The last is a name, `@` and
    /// the name of an attribute, or `.` for the element itself; `#` at its end
    /// is the number of the value. Without a path the values are children by
    /// the names of their variants.
    pub(crate) path: Valued<&'static [&'static str]>,
    pub(crate) role: Valued<&'static str>,
    pub(crate) raw: bool,
    /// Whether the elements above the value are written without it too; a
    /// variant has no value if its text is empty.
    pub(crate) wrapper: bool,
    /// Where a text is written without elements.
    pub(crate) plain: Cond,
    /// Where the field exists.
    pub(crate) only: Cond,
    pub(crate) required: Cond,
    pub(crate) forbidden: Cond,
    pub(crate) min: Valued<usize>,
    pub(crate) max: Valued<usize>,
    pub(crate) max_len: Valued<usize>,
    pub(crate) format: Valued<Format>,
    pub(crate) digits: Valued<(usize, usize)>,
    pub(crate) range: Valued<(i64, Option<i64>)>,
    pub(crate) values: Valued<&'static [&'static str]>,
    pub(crate) links: &'static [Link],
    /// [`Read::present`] of the type of the value.
    pub(crate) present: fn(&Element, &Cx<'_>) -> bool,
    /// [`Read::members`] of the type of the value.
    pub(crate) variants: fn() -> &'static [Member],
    pub(crate) holds: Holds,
}

/// What a member stands for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holds {
    /// A field with at most one value.
    One,
    /// A field with several values.
    Many,
    /// A variant of a choice.
    Variant,
}

/// How a field depends on other fields of its struct.
pub(crate) struct Link {
    pub(crate) kind: LinkKind,
    pub(crate) when: Cond,
    pub(crate) others: &'static [usize],
}

pub(crate) enum LinkKind {
    /// One of the others is present too.
    Requires,
    /// This or one of the others is present.
    Either,
    /// None of the others is present too.
    Excludes,
}

fn always_present(_: &Element, _: &Cx<'_>) -> bool {
    true
}

fn no_variants() -> &'static [Member] {
    &[]
}

impl Member {
    /// A member without rules.
    pub(crate) const NEW: Self = Self {
        path: &[],
        role: &[],
        raw: false,
        wrapper: false,
        plain: &[],
        only: &[Clause::ALWAYS],
        required: &[],
        forbidden: &[],
        min: &[],
        max: &[],
        max_len: &[],
        format: &[],
        digits: &[],
        range: &[],
        values: &[],
        links: &[],
        present: always_present,
        variants: no_variants,
        holds: Holds::One,
    };

    fn path(&self, element: &Element, cx: &Cx<'_>) -> &'static [&'static str] {
        value(self.path, element, cx).unwrap_or_default()
    }

    /// The path as in the XML, for errors; with the number of one of several
    /// values.
    fn label(&self, element: &Element, cx: &Cx<'_>, number: Option<usize>) -> String {
        let path = self.path(element, cx).join("/");
        if let Some(path) = path.strip_suffix('.') {
            return path.trim_end_matches('/').to_owned();
        }
        match (path.strip_suffix('#'), number) {
            // The children have names of their own.
            _ if path.is_empty() => path,
            (_, None) => path,
            (Some(path), Some(number)) => format!("{path}{}", number + 1),
            (None, Some(number)) => format!("{path}[{}]", number + 1),
        }
    }

    /// The context of the values of this field in `element`. The role stays
    /// within an element and its variants; other elements lose it.
    fn cx<'a>(&self, element: &Element, cx: &Cx<'a>) -> Cx<'a> {
        let inherits =
            self.holds == Holds::Variant || matches!(self.path(element, cx), [] | [.., "."]);
        let inherited = if inherits { cx.role } else { "" };
        Cx {
            role: value(self.role, element, cx).unwrap_or(inherited),
            raw: self.raw,
            ..*cx
        }
    }

    /// The elements with the values of this field in `element`, or with the
    /// one of this number of an array.
    fn find<'e>(
        &self,
        element: &'e Element,
        number: Option<usize>,
        cx: &Cx<'_>,
    ) -> Vec<&'e Element> {
        for (clause, path) in self.path.iter().filter(|(c, _)| c.holds(element, cx)) {
            let found = self.find_at(path, element, number, cx);
            // Where a value is may depend on what else is there; without
            // the right order it may be in the other place too.
            if !found.is_empty() || clause.present.is_empty() {
                return found;
            }
        }
        if self.path.is_empty() {
            return self.find_at(&[], element, number, cx);
        }
        Vec::new()
    }

    fn find_at<'e>(
        &self,
        path: &[&'static str],
        element: &'e Element,
        number: Option<usize>,
        cx: &Cx<'_>,
    ) -> Vec<&'e Element> {
        let Some((last, wrappers)) = path.split_last() else {
            let variants = (self.variants)();
            return element
                .elements()
                .filter(|c| variant(variants, c, cx).is_some())
                .collect();
        };
        let mut found = vec![element];
        for name in wrappers {
            found = found
                .iter()
                .flat_map(|e| e.elements().filter(|c| c.name == *name))
                .collect();
        }
        if *last == "." {
            let inner = self.cx(element, cx);
            found.retain(|e| (self.present)(e, &inner.at(&e.name)));
            return found;
        }
        let matches = |name: &str| match (last.strip_suffix('#'), number) {
            (None, _) => name == *last,
            (Some(_), Some(number)) => name == numbered(last, number),
            (Some(start), None) => name
                .strip_prefix(start)
                .is_some_and(|n| n.parse::<usize>().is_ok()),
        };
        found
            .iter()
            .flat_map(|e| e.children.iter().filter(|c| matches(&c.name)))
            .collect()
    }
}

impl<'a> Cx<'a> {
    pub(crate) fn at<'b>(&self, within: &'b str) -> Cx<'b>
    where
        'a: 'b,
    {
        Cx { within, ..*self }
    }
}

/// The name with the number of an array element, e.g. `UPComp1`.
fn numbered(name: &'static str, number: usize) -> std::borrow::Cow<'static, str> {
    match name.strip_suffix('#') {
        Some(name) => format!("{name}{}", number + 1).into(),
        None => name.into(),
    }
}

/// The variant of a choice that the element `child` of `cx.within` is. Text
/// without an element is read as a `span`.
pub(crate) fn variant(variants: &[Member], child: &Element, cx: &Cx<'_>) -> Option<usize> {
    let name = if child.name.is_empty() {
        "span"
    } else {
        &child.name
    };
    variants
        .iter()
        .position(|m| m.path(child, cx).first().is_some_and(|n| name == *n))
}

/// Reads the value of the variant `member` from its element `child`.
pub(crate) fn read_variant<T: Read>(
    member: &Member,
    child: &Element,
    cx: &Cx<'_>,
) -> Result<T, Error> {
    let mut found = Some(child);
    for name in member.path(child, cx).iter().skip(1) {
        found = found.and_then(|e| e.children.iter().find(|c| c.name == *name));
    }
    T::read(found.unwrap_or(&Element::default()), &member.cx(child, cx))
}

/// The type of a field: one value or a container of values.
pub(crate) trait ReadField: Sized {
    type Value: Read;
    const HOLDS: Holds = Holds::One;
    fn read_field(member: &Member, element: &Element, cx: &Cx<'_>) -> Result<Self, Error>;
}

impl<T: Read> ReadField for T {
    type Value = T;
    fn read_field(member: &Member, element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let inner = member.cx(element, cx);
        match member.find(element, None, cx).first() {
            Some(found) => T::read(found, &inner),
            None => T::read(&Element::default(), &inner)
                .map_err(|_| Error::Missing(member.label(element, cx, None))),
        }
    }
}

impl<T: Read> ReadField for Option<T> {
    type Value = T;
    fn read_field(member: &Member, element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let found = member.find(element, None, cx);
        let inner = member.cx(element, cx);
        found.first().map(|e| T::read(e, &inner)).transpose()
    }
}

impl<T: Read> ReadField for Vec<T> {
    type Value = T;
    const HOLDS: Holds = Holds::Many;
    fn read_field(member: &Member, element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let inner = member.cx(element, cx);
        let found = member.find(element, None, cx);
        let path = member.path(element, cx);
        if path.is_empty() && found.is_empty() && !trim(&element.text).is_empty() {
            let mut text = Element::default();
            trim(&element.text).clone_into(&mut text.text);
            let known = variant(T::members(), &text, cx).is_some();
            return known.then(|| T::read(&text, &inner)).into_iter().collect();
        }
        if matches!(path, [.., "."]) {
            let groups = found.iter().flat_map(|e| groups(T::members(), e, cx));
            return groups.map(|group| T::read(&group, &inner)).collect();
        }
        found.iter().map(|e| T::read(e, &inner)).collect()
    }
}

impl<T: Read, const N: usize> ReadField for [Option<T>; N] {
    type Value = T;
    const HOLDS: Holds = Holds::Many;
    fn read_field(member: &Member, element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let inner = member.cx(element, cx);
        let mut out = [const { None }; N];
        for (number, value) in out.iter_mut().enumerate() {
            let found = member.find(element, Some(number), cx);
            let read = |e: &&Element| T::read(e, &inner);
            *value = found.first().map(read).transpose()?;
        }
        Ok(out)
    }
}

/// Splits the children of `element` into repeated groups of `members`. A new
/// group starts where an element comes before the previous one in the
/// struct, or repeats though it is single.
fn groups(members: &[Member], element: &Element, cx: &Cx<'_>) -> Vec<Element> {
    let cx = cx.at(&element.name);
    let mut groups: Vec<Element> = Vec::new();
    let mut last = None;
    for child in element.elements() {
        let position = members.iter().position(|m| match m.path(element, &cx) {
            [] => variant((m.variants)(), child, &cx).is_some(),
            path => child.name == path[0],
        });
        let Some(at) = position else { continue };
        if last.is_none_or(|last| at < last || (at == last && members[at].holds != Holds::Many)) {
            groups.push(Element::new(element.name.clone()));
        }
        last = Some(at);
        if let Some(group) = groups.last_mut() {
            group.children.push(child.clone());
        }
    }
    groups
}

/// The values of a field to write.
pub(crate) trait WriteField {
    /// The values with their numbers.
    fn values(&self) -> Vec<(usize, &dyn Write)>;
}

impl<T: Write> WriteField for T {
    fn values(&self) -> Vec<(usize, &dyn Write)> {
        vec![(0, self)]
    }
}

impl<T: Write> WriteField for Option<T> {
    fn values(&self) -> Vec<(usize, &dyn Write)> {
        self.iter().map(|x| (0, x as &dyn Write)).collect()
    }
}

impl<T: Write> WriteField for Vec<T> {
    fn values(&self) -> Vec<(usize, &dyn Write)> {
        let values = self.iter().enumerate();
        values.map(|(i, x)| (i, x as &dyn Write)).collect()
    }
}

impl<T: Write, const N: usize> WriteField for [Option<T>; N] {
    fn values(&self) -> Vec<(usize, &dyn Write)> {
        let values = self.iter().enumerate();
        values
            .filter_map(|(i, x)| Some((i, x.as_ref()? as &dyn Write)))
            .collect()
    }
}

/// Writes the fields of a struct into `element`.
pub(crate) fn write_struct(
    members: &[Member],
    fields: &[&dyn WriteField],
    element: &mut Element,
    cx: &Cx<'_>,
) -> Result<(), Error> {
    let within = element.name.clone();
    let cx = &cx.at(&within);
    let values: Vec<_> = fields.iter().map(|f| f.values()).collect();
    for (member, own) in members.iter().zip(&values) {
        for link in member.links {
            check_link(link, members, own.len(), &values, element, cx)
                .map_err(|reason| Error::invalid(&member.label(element, cx, None), reason))?;
        }
    }
    for (member, values) in members.iter().zip(&values) {
        write_member(member, values, element, cx)?;
    }
    Ok(())
}

fn check_link(
    link: &Link,
    members: &[Member],
    own: usize,
    values: &[Vec<(usize, &dyn Write)>],
    element: &Element,
    cx: &Cx<'_>,
) -> Result<(), String> {
    let other = link.others.iter().any(|i| !values[*i].is_empty());
    let names = || {
        let names = link
            .others
            .iter()
            .map(|i| members[*i].label(element, cx, None));
        names.collect::<Vec<_>>().join(" or ")
    };
    if !holds(link.when, element, cx) {
        return Ok(());
    }
    match link.kind {
        LinkKind::Requires if own > 0 && !other => Err(format!("requires {}", names())),
        LinkKind::Either if own == 0 && !other => Err(format!("missing, or {}", names())),
        LinkKind::Excludes if own > 0 && other => Err(format!("not together with {}", names())),
        _ => Ok(()),
    }
}

/// Writes the value of a variant as a new child of `element`.
pub(crate) fn write_variant(
    member: &Member,
    value: &dyn Write,
    element: &mut Element,
    cx: &Cx<'_>,
) -> Result<(), Error> {
    let before = element.children.len();
    write_member(member, &[(0, value)], element, cx).map_err(|error| {
        element.children.truncate(before);
        let name = member.path(element, cx).first();
        let number = name.map_or(0, |n| element.elements().filter(|c| c.name == *n).count());
        error.within(&member.label(element, cx, Some(number)))
    })
}

/// Checks the rules of a member and writes its values into `element`. Errors
/// of a variant are without its name.
fn write_member(
    member: &Member,
    values: &[(usize, &dyn Write)],
    element: &mut Element,
    cx: &Cx<'_>,
) -> Result<(), Error> {
    if let Err(reason) = check_count(member, values.len(), element, cx) {
        let mut error = Error::invalid("", reason);
        let path = member.path(element, cx);
        if let ([above @ .., "."], Some((_, group))) = (path, values.first()) {
            // Fields of the same element: name the first that is present.
            let within = above.last().map_or(element.name.clone(), |n| (*n).into());
            let mut written = Element::new(within);
            let _ = group.write(&mut written, &member.cx(element, cx));
            if let Some(first) = written.children.first() {
                error = error.within(&first.name);
            }
        }
        return Err(if member.holds == Holds::Variant {
            error
        } else {
            error.within(&member.label(element, cx, None))
        });
    }
    if member.wrapper && member.holds == Holds::One && holds(member.only, element, cx) {
        let path = member.path(element, cx);
        path[..path.len() - 1]
            .iter()
            .fold(&mut *element, |e, name| e.wrapper(name));
    }
    for (number, value) in values {
        write_value(member, *number, *value, element, cx).map_err(|error| match member.holds {
            Holds::Variant => error,
            Holds::One => error.within(&member.label(element, cx, None)),
            Holds::Many => error.within(&member.label(element, cx, Some(*number))),
        })?;
    }
    Ok(())
}

fn check_count(
    member: &Member,
    count: usize,
    element: &Element,
    cx: &Cx<'_>,
) -> Result<(), String> {
    if count > 0 && !holds(member.only, element, cx) {
        return Err("not available in this version or element".to_owned());
    }
    if count > 0 && holds(member.forbidden, element, cx) {
        return Err("not allowed in this version and phase".to_owned());
    }
    if count == 0 && holds(member.required, element, cx) {
        return Err("missing".to_owned());
    }
    if let Some(min) = value(member.min, element, cx).filter(|min| count < *min) {
        return Err(format!("{count} present, at least {min} needed"));
    }
    if let Some(max) = value(member.max, element, cx).filter(|max| count > *max) {
        return Err(format!("{count} present, at most {max} allowed"));
    }
    Ok(())
}

/// Writes one value of a member; errors are without its name.
fn write_value(
    member: &Member,
    number: usize,
    value: &dyn Write,
    element: &mut Element,
    cx: &Cx<'_>,
) -> Result<(), Error> {
    let refuse = |reason| Error::invalid("", reason);
    let mut inner = member.cx(element, cx);
    let path = member.path(element, cx);
    let Some((last, wrappers)) = path.split_last() else {
        return value.write(element, &inner);
    };
    let attribute = last.starts_with('@');
    inner.depth += wrappers.len() + usize::from(!attribute && *last != ".");
    if inner.depth > xml::MAX_DEPTH {
        return Err(refuse(xml::too_deep()));
    }
    // Each of several attributes needs an element of its own.
    if let (true, true, Some((own, above))) =
        (member.holds != Holds::One, attribute, wrappers.split_last())
    {
        let target = above.iter().fold(&mut *element, |e, name| e.wrapper(name));
        target.children.push(Element::new(*own));
    }
    if *last == "." {
        let target = wrappers.iter().fold(element, |e, name| e.wrapper(name));
        value.write(target, &inner)?;
        return check_text(member, target, cx).map_err(refuse);
    }
    let mut child = Element::new(numbered(last, number));
    value.write(&mut child, &inner)?;
    if member.wrapper && member.holds == Holds::Variant && child.text.is_empty() {
        return Ok(());
    }
    if holds(member.plain, element, cx) {
        make_plain(&mut child).map_err(refuse)?;
    }
    check_text(member, &child, cx).map_err(refuse)?;
    let target = wrappers.iter().fold(element, |e, name| e.wrapper(name));
    target.children.push(child);
    Ok(())
}

/// Length, format, digits, range and list of values of the written text.
fn check_text(member: &Member, written: &Element, cx: &Cx<'_>) -> Result<(), String> {
    let text = &written.text;
    if let Some(max) = value(member.max_len, written, cx) {
        check_max_len(text, max)?;
    }
    if let Some(format) = value(member.format, written, cx) {
        format.check(text, cx)?;
    }
    if let Some(values) = value(member.values, written, cx) {
        check_values(text, values)?;
    }
    if let Some(digits) = value(member.digits, written, cx) {
        check_digits(text, Some(digits))?;
    }
    if let Some(range) = value(member.range, written, cx) {
        check_range(text, range)?;
    }
    Ok(())
}

/// Turns an element of `span`s without attributes into its text.
fn make_plain(element: &mut Element) -> Result<(), String> {
    let plain = |c: &Element| c.name == "span" && c.children.is_empty();
    if !element.children.iter().all(plain) {
        return Err("only plain text allowed in this version".to_owned());
    }
    element.text = element.children.drain(..).map(|c| c.text).collect();
    Ok(())
}

impl Read for String {
    fn read(element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        Ok(if cx.raw {
            element.content().into_owned()
        } else {
            trim(&element.content()).to_owned()
        })
    }
}

impl Write for String {
    fn write(&self, element: &mut Element, _: &Cx<'_>) -> Result<(), Error> {
        set_text(element, self)
    }
}

/// The content of an empty element, e.g. a line break.
impl Read for () {
    fn read(_: &Element, _: &Cx<'_>) -> Result<Self, Error> {
        Ok(())
    }
}

impl Write for () {
    fn write(&self, _: &mut Element, _: &Cx<'_>) -> Result<(), Error> {
        Ok(())
    }
}

/// Writes a value of a value list, if `allowed` holds.
pub(crate) fn write_code(
    text: &str,
    allowed: Cond,
    element: &mut Element,
    cx: &Cx<'_>,
) -> Result<(), Error> {
    if !holds(allowed, element, cx) {
        return Err(Error::invalid("", rules::value_not_allowed(text)));
    }
    set_text(element, text)
}

/// Sets the text; some control characters cannot be written in XML at all.
fn set_text(element: &mut Element, text: &str) -> Result<(), Error> {
    let allowed = |c| matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..);
    if let Some(c) = text.chars().find(|c| !allowed(*c)) {
        return Err(Error::invalid(
            "",
            format!("character {c:?} not allowed in XML"),
        ));
    }
    text.clone_into(&mut element.text);
    Ok(())
}
