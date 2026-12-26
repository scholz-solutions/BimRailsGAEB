//! What a person should know about the content of a document: what a conversion left
//! out, and what is missing or wrong in the current version and phase.
//!
//! All rules are annotations of the model. This module only reads the document.

use std::any::Any;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::{fmt, iter};

use crate::format::{Fault, Format, is_xml_char};
use crate::model::{Document, Phase, Text};
use crate::node::{Node, Slot};
use crate::rules::{self, Cond, Cx, Holds, LinkKind, Member, Present, holds};

/// Something in a document that a person should look at.
///
/// [`Document::convert`] says with it what it changed, and [`Document::notices`] what is
/// still to be done.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Notice {
    /// The path of the field, e.g. `project.catalogue_assignments[1]`. Indices start at
    /// 0. From [`Document::convert`] it is the path in the old document.
    pub path: String,
    /// The identifier of the item, category or other part that contains the field, if
    /// there is one around it.
    pub id: Option<String>,
    /// What it is about.
    pub kind: NoticeKind,
    /// The notice for a person, e.g. `longer than 20 characters`.
    pub text: String,
    /// The value that a conversion put in place of the old one. A discount that became a
    /// percentage ends with ` %`.
    pub replacement: Option<String>,
}

/// The kinds of a [`Notice`]. The first two come from [`Document::convert`], all others
/// from [`Document::notices`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NoticeKind {
    /// The target of the conversion does not allow the value, so it was left out.
    LeftOut,
    /// Another value was put in its place.
    Replaced,
    /// The version and phase require the field.
    Missing,
    /// The bidder has not answered yet: a price, a percentage or a text complement. The
    /// file is valid without it.
    Unanswered,
    /// The text or number is longer than the version and phase allow.
    TooLong,
    /// The value is not written as it has to be, e.g. a number with a comma.
    Malformed,
    /// The version and phase do not allow the value here.
    NotAllowed,
}

impl NoticeKind {
    /// Returns the name of the kind, e.g. `too long`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::LeftOut => "left out",
            Self::Replaced => "replaced",
            Self::Missing => "missing",
            Self::Unanswered => "unanswered",
            Self::TooLong => "too long",
            Self::Malformed => "malformed",
            Self::NotAllowed => "not allowed",
        }
    }
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.text)
    }
}

impl Document {
    /// Returns what is missing or wrong in the document for its version and phase, in
    /// the order of the document.
    ///
    /// Apart from the kind [`NoticeKind::Unanswered`], there are no notices exactly if
    /// the file from [`to_xml`](Self::to_xml) is valid by the GAEB schema. Nothing
    /// depends on the notices: a document can be edited, converted and written with any
    /// of them, for example as a draft.
    ///
    /// They are found anew with each call, so they always fit the current state. Only
    /// the amounts are taken as they are: after assigning to a field directly, call
    /// [`calculate`](Self::calculate) first.
    ///
    /// Content without a place in the file of a bid (84) is no notice, because `to_xml`
    /// leaves it out.
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_gaeb::{Document, NoticeKind};
    ///
    /// /// Lists the items and other parts of a bid that the bidder has not answered yet.
    /// fn unanswered(bid: &Document) -> Vec<String> {
    ///     let notices = bid.notices().into_iter();
    ///     let open = notices.filter(|notice| notice.kind == NoticeKind::Unanswered);
    ///     open.filter_map(|notice| notice.id).collect()
    /// }
    /// ```
    #[must_use]
    pub fn notices(&self) -> Vec<Notice> {
        let cx = Cx::new(self.version, self.phase.code());
        let mut search = Search::default();
        search.node(self, &Path::Document, &cx);
        // Whether an identifier is unique and has a target is only known at the end.
        let Search { ids, targets, .. } = &search;
        let repeated = ids.iter().filter(|(_, count)| **count > 1);
        let wrong = repeated.map(|(id, _)| *id);
        let wrong = wrong.chain(targets.iter().copied().filter(|id| !ids.contains_key(id)));
        let wrong: HashSet<_> = wrong.collect();
        if !wrong.is_empty() {
            search = Search {
                wrong,
                ..Search::default()
            };
            search.node(self, &Path::Document, &cx);
        }
        search.notices
    }
}

/// The notices found so far, and what is needed for them.
#[derive(Default)]
struct Search<'a> {
    notices: Vec<Notice>,
    /// How often each identifier occurs.
    ids: HashMap<&'a str, usize>,
    /// The identifiers that references name.
    targets: Vec<&'a str>,
    /// Those that are not unique or that no part has.
    wrong: HashSet<&'a str>,
    /// The rules for each type and place, because most of them occur many times.
    rules: BTreeMap<Place, Rc<[Rule]>>,
}

/// The first field or the variant that rules are for, and the context they depend on.
type Place = (*const Member, &'static str, &'static str);

/// What the annotations of a field or variant mean in one place of the model.
struct Rule {
    /// The context of the values.
    inner: Cx<'static>,
    required: Test,
    expected: Test,
    values: Option<&'static [&'static str]>,
    format: Option<Format>,
    is_plain: bool,
    most: usize,
}

/// A condition of which only the part about other fields is open.
enum Test {
    Never,
    Open(Cond),
}

impl Test {
    fn new(cond: Cond, cx: &Cx<'_>) -> Self {
        let can_hold = cond.iter().any(|clause| clause.can_hold(cx));
        if can_hold {
            Self::Open(cond)
        } else {
            Self::Never
        }
    }

    fn holds(&self, cx: &Cx<'_>) -> bool {
        matches!(self, Self::Open(cond) if holds(cond, cx))
    }
}

impl Rule {
    fn new(member: &'static Member, cx: &Cx<'_>) -> Self {
        let inner = member.cx(cx);
        // Nothing is required where it is not allowed.
        let test = |cond| {
            if inner.has_place {
                Test::new(cond, cx)
            } else {
                Test::Never
            }
        };
        Self {
            inner,
            required: test(member.required),
            expected: test(member.expected),
            values: rules::value(member.values, cx),
            format: rules::value(member.format, cx),
            is_plain: holds(member.plain, cx),
            most: rules::value(member.most, cx).unwrap_or(usize::MAX),
        }
    }
}

/// A field, or the value of a variant.
struct Part<'a, 'r> {
    member: &'static Member,
    rule: &'r Rule,
    slot: &'a dyn Slot,
    /// The values that have a place, with their indices.
    values: Vec<(usize, &'a dyn Node)>,
}

impl<'a> Search<'a> {
    fn rules(
        &mut self,
        members: impl Iterator<Item = &'static Member>,
        cx: &Cx<'static>,
    ) -> Rc<[Rule]> {
        let mut members = members.peekable();
        let Some(first) = members.peek() else {
            return Rc::default();
        };
        let place = (std::ptr::from_ref(*first), cx.within, cx.role);
        let rules = self.rules.entry(place);
        Rc::clone(rules.or_insert_with(|| members.map(|member| Rule::new(member, cx)).collect()))
    }

    /// Searches the parts of `node`, which is at `path` and has a place there.
    fn node(&mut self, node: &'a dyn Node, path: &Path<'_>, cx: &Cx<'static>) {
        let is_choice = node.variant().is_some();
        let before = self.notices.len();
        let parts = node.parts();
        let rules = self.rules(parts.iter().map(|(member, _)| *member), cx);
        let parts: Vec<_> = (parts.into_iter().zip(&*rules))
            .map(|((member, slot), rule)| {
                let values = if slot.is_empty() {
                    Vec::new()
                } else {
                    self.with_place(member, rule, slot, &path.of_member(member, is_choice), cx)
                };
                Part {
                    member,
                    rule,
                    slot,
                    values,
                }
            })
            .collect();
        let mut present = Vec::new();
        for part in &parts {
            part.add_present(&mut present);
        }
        let own = &Cx {
            fields: &present,
            ..*cx
        };
        for part in &parts {
            let path = path.of_member(part.member, is_choice);
            if !part.is_present() && part.rule.required.holds(own) {
                self.missing(part, &path);
                continue;
            }
            self.values(part, &path);
            let mut values = part.values.iter().map(|(_, value)| *value);
            if part.rule.expected.holds(own) && values.all(is_blank) {
                self.add(&path, NoticeKind::Unanswered, "not answered yet");
            }
        }
        self.links(&parts, path, own);
        assign_id(&mut self.notices[before..], node);
    }

    /// Returns the values that have a place in the version and phase, and reports the
    /// others.
    fn with_place(
        &mut self,
        member: &'static Member,
        rule: &Rule,
        slot: &'a dyn Slot,
        path: &Path<'_>,
        cx: &Cx<'_>,
    ) -> Vec<(usize, &'a dyn Node)> {
        let mut values = slot.numbered().collect::<Vec<_>>();
        values.retain(|(number, value)| {
            // For a variant, this was already decided for the field that holds the choice.
            let has_place = member.holds == Holds::Variant
                || rule.inner.has_place
                    && (value.variant()).is_none_or(|variant| {
                        let rules = self.rules(iter::once(variant), &rule.inner);
                        rules.iter().all(|rule| rule.inner.has_place)
                    });
            if has_place {
                // In a list, even a struct without content is a mistake.
                return member.holds == Holds::Many || !is_nothing(member, *value, cx);
            }
            if cx.phase != Phase::Bid.code() && !is_empty(*value) {
                let path = path.of_value(member, *number);
                let text = format!(
                    "not allowed in phase {} of version {}",
                    cx.phase, cx.version
                );
                self.add(&path, NoticeKind::NotAllowed, text);
                assign_id(self.notices.last_mut(), *value);
            }
            false
        });
        values
    }

    /// Reports a required field without a value, or what is required in it.
    fn missing(&mut self, part: &Part<'a, '_>, path: &Path<'_>) {
        match (part.member.holds, part.slot.values().next()) {
            (Holds::Always, Some(value)) => self.node(value, path, &part.rule.inner),
            (Holds::Computed, _) => {
                self.add(path, NoticeKind::Missing, "cannot be calculated");
            }
            _ => self.add(path, NoticeKind::Missing, "missing"),
        }
    }

    fn values(&mut self, part: &Part<'a, '_>, path: &Path<'_>) {
        let Part { member, rule, .. } = part;
        for (count, (number, value)) in part.values.iter().enumerate() {
            let path = path.of_value(member, *number);
            if count >= rule.most {
                let text = format!("only {} allowed", rule.most);
                self.add(&path, NoticeKind::NotAllowed, text);
            }
            if rule.is_plain
                && let Some(text) = (*value as &dyn Any).downcast_ref::<Text>()
                && *text != text.unformatted()
            {
                self.add(
                    &path,
                    NoticeKind::Malformed,
                    "must be one line without formatting",
                );
            }
            let Some(text) = value.text() else {
                self.node(*value, &path, &rule.inner);
                continue;
            };
            self.text(text, part, &path);
            if !holds(value.allowed(), &rule.inner) {
                self.add(
                    &path,
                    NoticeKind::NotAllowed,
                    format!("{text:?} is not allowed here"),
                );
            }
        }
    }

    fn text(&mut self, text: &'a str, part: &Part<'_, '_>, path: &Path<'_>) {
        if let Some(allowed) = part.rule.values
            && !allowed.contains(&text)
        {
            let allowed = allowed.join("`, `");
            self.add(
                path,
                NoticeKind::NotAllowed,
                format!("must be one of `{allowed}`"),
            );
        }
        if let Some(wrong) = text.chars().find(|c| !is_xml_char(*c)) {
            let text = format!("XML cannot contain the character {wrong:?}");
            self.add(path, NoticeKind::Malformed, text);
        }
        let is_open = part.member.holds == Holds::Variant && part.member.required.is_empty();
        let Some(format) = part.rule.format.filter(|_| !(is_open && text.is_empty())) else {
            return;
        };
        match format.check(text) {
            Ok(()) => {}
            Err(Fault::TooLong(text)) => self.add(path, NoticeKind::TooLong, text),
            Err(Fault::Malformed(name)) => {
                self.add(path, NoticeKind::Malformed, format!("must be {name}"));
            }
        }
        let id = text.trim_ascii();
        match format {
            Format::Id => {
                *self.ids.entry(id).or_default() += 1;
                if self.wrong.contains(id) {
                    self.add(
                        path,
                        NoticeKind::NotAllowed,
                        format!("{id:?} is not unique"),
                    );
                }
            }
            Format::Reference => {
                self.targets.push(id);
                if self.wrong.contains(id) {
                    self.add(
                        path,
                        NoticeKind::NotAllowed,
                        format!("nothing has the identifier {id:?}"),
                    );
                }
            }
            _ => {}
        }
    }

    /// Checks the dependencies between the fields of a struct.
    fn links(&mut self, parts: &[Part<'_, '_>], path: &Path<'_>, cx: &Cx<'_>) {
        for own in parts.iter().filter(|part| part.is_present()) {
            for link in own.member.links.iter().filter(|link| holds(link.when, cx)) {
                let mut others = link.others.iter().map(|i| &parts[*i]);
                let path = |part: &Part<'_, '_>| Path::Field(path, part.member.name);
                let name = own.member.name;
                match link.kind {
                    LinkKind::Requires => {
                        if let Some(first) = others.clone().next()
                            && !others.any(Part::is_present)
                        {
                            let text = format!("missing, because there is a `{name}`");
                            self.add(&path(first), NoticeKind::Missing, text);
                        }
                    }
                    LinkKind::Excludes => {
                        for other in others.filter(|other| other.is_present()) {
                            let text = format!("not allowed together with `{name}`");
                            self.add(&path(other), NoticeKind::NotAllowed, text);
                        }
                    }
                }
            }
        }
    }

    fn add(&mut self, path: &Path<'_>, kind: NoticeKind, text: impl Into<String>) {
        self.notices.push(path.notice(kind, text));
    }
}

impl<'a> Part<'a, '_> {
    fn is_present(&self) -> bool {
        !self.values.is_empty() || self.slot.is_calculated()
    }

    /// Adds the names of the fields that have a value. Those of a struct that has no
    /// element of its own and always exists belong to the same element, e.g. the flags of
    /// an item.
    fn add_present(&self, present: &mut Vec<Present<'a>>) {
        if self.is_present() {
            let text = self.values.first().and_then(|(_, value)| value.text());
            present.push((self.member.name, text));
        }
        if self.member.holds == Holds::Always {
            for (_, value) in &self.values {
                let inner = value
                    .parts()
                    .into_iter()
                    .filter(|(_, slot)| !slot.is_empty());
                present.extend(inner.map(|(member, _)| (member.name, None)));
            }
        }
    }
}

/// Whether the value is not in the file: without an element of its own, a struct only
/// exists with content.
pub(crate) fn is_nothing(member: &Member, value: &dyn Node, cx: &Cx<'_>) -> bool {
    let is_struct = value.text().is_none() && value.variant().is_none();
    let is_empty = |(_, slot): (_, &dyn Slot)| slot.is_empty() && !slot.is_calculated();
    member.is_inline(cx) && is_struct && value.parts().into_iter().all(is_empty)
}

/// Whether the value is a struct without content. Calculated fields do not count, because
/// they are only written where they have a place.
fn is_empty(value: &dyn Node) -> bool {
    let mut slots = value.parts().into_iter().map(|(_, slot)| slot);
    value.text().is_none() && value.variant().is_none() && slots.all(<dyn Slot>::is_empty)
}

/// Whether the value contains no text.
fn is_blank(value: &dyn Node) -> bool {
    let mut inner = value
        .parts()
        .into_iter()
        .flat_map(|(_, slot)| slot.values());
    value.text().is_none_or(|text| text.trim_ascii().is_empty()) && inner.all(is_blank)
}

/// Gives the notices about the parts of `node` its identifier, unless they already have
/// that of a part in it.
pub(crate) fn assign_id<'n>(notices: impl IntoIterator<Item = &'n mut Notice>, node: &dyn Node) {
    let mut open = notices
        .into_iter()
        .filter(|notice| notice.id.is_none())
        .peekable();
    // Most parts have no notice.
    if open.peek().is_some()
        && let Some(id) = id(node)
    {
        open.for_each(|notice| notice.id = Some(id.to_owned()));
    }
}

/// The identifier of a part of the document, or of the value of a choice.
fn id(node: &dyn Node) -> Option<&str> {
    let mut values = (node.parts().into_iter())
        .flat_map(|(member, slot)| slot.values().map(move |value| (member, value)));
    if node.variant().is_some() {
        return id(values.next()?.1);
    }
    let is_id = |member: &Member| matches!(member.format, [(_, Format::Id), ..]);
    let (_, value) = values.find(|(member, _)| is_id(member))?;
    value.text()
}

/// The path from the document to a value.
#[derive(Clone, Copy)]
pub(crate) enum Path<'a> {
    Document,
    Field(&'a Self, &'static str),
    /// One of several values of a field.
    Number(&'a Self, usize),
}

impl Path<'_> {
    /// The path of a field, or of the variant of a choice. Variants do not appear in
    /// paths.
    pub(crate) fn of_member(&self, member: &Member, is_choice: bool) -> Path<'_> {
        if is_choice {
            *self
        } else {
            Path::Field(self, member.name)
        }
    }

    /// The path of one value of `member`, whose own path this is.
    pub(crate) fn of_value(&self, member: &Member, number: usize) -> Path<'_> {
        match member.holds {
            Holds::Many => Path::Number(self, number),
            _ => *self,
        }
    }

    fn notice(&self, kind: NoticeKind, text: impl Into<String>) -> Notice {
        Notice {
            path: self.to_string(),
            id: None,
            kind,
            text: text.into(),
            replacement: None,
        }
    }

    /// Says that a conversion left out the value.
    pub(crate) fn left_out(&self) -> Notice {
        self.notice(NoticeKind::LeftOut, "left out")
    }

    /// Says that a conversion replaced the value.
    pub(crate) fn replaced(&self, replacement: String) -> Notice {
        Notice {
            text: format!("replaced by {replacement:?}"),
            replacement: Some(replacement),
            ..self.notice(NoticeKind::Replaced, "")
        }
    }
}

impl fmt::Display for Path<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document => Ok(()),
            Self::Field(Self::Document, name) => f.write_str(name),
            Self::Field(above, name) => write!(f, "{above}.{name}"),
            Self::Number(above, number) => write!(f, "{above}[{number}]"),
        }
    }
}
