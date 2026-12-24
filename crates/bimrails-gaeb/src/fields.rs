//! Reading and writing the fields of the model by their annotations.
//!
//! `#[derive(Gaeb)]` implements [`Read`] and [`Write`] for each type from a
//! table of its [`Member`]s; the functions here interpret that table. So one
//! model serves all versions and phases, and what differs is data. Reading and
//! writing are together, because both follow the same paths.
//!
//! Reading takes elements by name in any order and checks no rule; writing
//! follows the order of the fields and checks all of them.

use crate::Error;
use crate::rules::{Cond, Cx, Rules, Valued, holds, value, value_not_allowed};
use crate::xml::{Element, is_xml_char, trim};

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
    /// [`Read::present`] of the type of the value.
    pub(crate) present: fn(&Element, &Cx<'_>) -> bool,
    /// [`Read::members`] of the type of the value.
    pub(crate) variants: fn() -> &'static [Member],
    pub(crate) holds: Holds,
    pub(crate) rules: Rules,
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

impl Member {
    /// A member without rules.
    pub(crate) const NEW: Self = Self {
        path: &[],
        role: &[],
        raw: false,
        wrapper: false,
        plain: &[],
        present: |_, _| true,
        variants: || &[],
        holds: Holds::One,
        rules: Rules::NONE,
    };

    pub(crate) fn path(&self, element: &Element, cx: &Cx<'_>) -> &'static [&'static str] {
        value(self.path, element, cx).unwrap_or_default()
    }

    /// The path as in the XML, for errors; with the number of one of several
    /// values. Elements with numbered names are named after the first one.
    pub(crate) fn label(&self, element: &Element, cx: &Cx<'_>, number: Option<usize>) -> String {
        let path = self.path(element, cx).join("/");
        if let Some(path) = path.strip_suffix('.') {
            return path.trim_end_matches('/').to_owned();
        }
        match (path.strip_suffix('#'), number) {
            // The children have names of their own.
            _ if path.is_empty() => path,
            (Some(path), number) => format!("{path}{}", number.unwrap_or_default() + 1),
            (None, None) => path,
            // Each of several attributes is in an element of its own.
            (None, Some(number)) => match path.rsplit_once("/@") {
                Some((own, attribute)) => format!("{own}[{}]/@{attribute}", number + 1),
                None => format!("{path}[{}]", number + 1),
            },
        }
    }

    /// The context of the values of this field in `element`. The role stays
    /// within an element and its variants; other elements lose it.
    pub(crate) fn cx<'a>(&self, element: &Element, cx: &Cx<'a>) -> Cx<'a> {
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

/// The name with the number of an array element, e.g. `UPComp1`.
pub(crate) fn numbered(name: &'static str, number: usize) -> std::borrow::Cow<'static, str> {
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
    for (i, member) in members.iter().enumerate() {
        let present = |i: usize| !values[i].is_empty();
        let name = |i: usize| members[i].label(element, cx, None);
        (member.rules)
            .check_links(i, present, name, element, cx)
            .map_err(|reason| Error::invalid(&name(i), reason))?;
    }
    for (member, values) in members.iter().zip(&values) {
        write_member(member, values, element, cx)?;
    }
    Ok(())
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
/// of a variant are without its name, which only [`write_variant`] can number.
fn write_member(
    member: &Member,
    values: &[(usize, &dyn Write)],
    element: &mut Element,
    cx: &Cx<'_>,
) -> Result<(), Error> {
    let named = |error: Error, element: &Element, number| match member.holds {
        Holds::Variant => error,
        _ => error.within(&member.label(element, cx, number)),
    };
    if let Err(reason) = member.rules.check_count(values.len(), element, cx) {
        let mut error = Error::invalid("", reason);
        let path = member.path(element, cx);
        if let ([above @ .., "."], Some((_, group))) = (path, values.first()) {
            // Fields of the same element: name the first that is present.
            let within = above.last().map_or(element.name.clone(), |n| (*n).into());
            let mut written = Element::new(within);
            let result = group.write(&mut written, &member.cx(element, cx));
            if let Some(first) = written.children.first() {
                error = error.within(&first.name);
            } else if let Err(Error::Invalid { path, .. }) = result {
                error = error.within(path.split('/').next().unwrap_or_default());
            }
        }
        return Err(named(error, element, None));
    }
    if member.wrapper
        && member.holds == Holds::One
        && holds(member.rules.only, element, cx)
        && let [above @ .., _] = member.path(element, cx)
    {
        element.descend(above);
    }
    for (number, value) in values {
        write_value(member, *number, *value, element, cx).map_err(|error| {
            let number = (member.holds == Holds::Many).then_some(*number);
            named(error, element, number)
        })?;
    }
    if !values.is_empty()
        && let (Holds::Many, [above @ .., "."]) = (member.holds, member.path(element, cx))
    {
        let found = groups((member.variants)(), element.descend(above), cx).len();
        if found != values.len() {
            let reason = "a group without its last field would continue in the next one";
            return Err(named(Error::invalid("", reason), element, None));
        }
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
    let inner = member.cx(element, cx);
    let Some((last, wrappers)) = member.path(element, cx).split_last() else {
        return value.write(element, &inner);
    };
    // Each of several attributes needs an element of its own.
    if member.holds != Holds::One
        && last.starts_with('@')
        && let Some((own, above)) = wrappers.split_last()
    {
        element.descend(above).children.push(Element::new(*own));
    }
    if *last == "." {
        let target = element.descend(wrappers);
        value.write(target, &inner)?;
        return member.rules.check_text(target, cx).map_err(refuse);
    }
    let mut child = Element::new(numbered(last, number));
    let plain = holds(member.plain, element, cx);
    value
        .write(&mut child, &inner)
        .map_err(|error| match error {
            // A plain text is not in a `span` in the XML.
            Error::Invalid { path, reason } if plain && !path.contains('/') => {
                Error::invalid(if path.starts_with("span") { "" } else { &path }, reason)
            }
            error => error,
        })?;
    if member.wrapper && member.holds == Holds::Variant && child.text.is_empty() {
        return Ok(());
    }
    if plain {
        make_plain(&mut child).map_err(refuse)?;
    }
    member.rules.check_text(&child, cx).map_err(refuse)?;
    element.descend(wrappers).children.push(child);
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
            element.text.clone()
        } else {
            trim(&element.text).to_owned()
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
        return Err(Error::invalid("", value_not_allowed(text)));
    }
    set_text(element, text)
}

/// Sets the text; some control characters cannot be written in XML at all.
fn set_text(element: &mut Element, text: &str) -> Result<(), Error> {
    if let Some(c) = text.chars().find(|c| !is_xml_char(*c)) {
        return Err(Error::invalid(
            "",
            format!("character {c:?} not allowed in XML"),
        ));
    }
    text.clone_into(&mut element.text);
    Ok(())
}
