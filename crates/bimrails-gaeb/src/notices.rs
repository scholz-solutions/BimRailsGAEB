//! What a person should know about the content of a document: what a conversion left
//! out, and what is missing or wrong in the current version and kind.
//!
//! The rules for the fields are annotations of the model. This module only reads the document.

use std::any::Any;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::{fmt, iter};

use crate::calc::Figure;
use crate::format::{Fault, Format, is_xml_char};
use crate::model::{BillOfQuantities, Document, DocumentKind, Text};
use crate::node::{Node, Slot, id};
use crate::rules::{self, Cond, Cx, Holds, LinkKind, Member, Present, holds};

/// Something in a document that a person should look at.
///
/// [`Document::convert`] and the methods `create_…` of a [`WorkPackage`](crate::WorkPackage)
/// say with it what they changed, and [`Document::notices`] what is still to be done.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Notice {
    /// The path of the field, e.g. `project.catalogue_assignments[1]`. Indices start at
    /// 0. For a change it is the path in the old document.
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

/// The kinds of a [`Notice`]. The first two are for changes, all others come from
/// [`Document::notices`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NoticeKind {
    /// The new version or kind does not allow the value, so it was left out.
    LeftOut,
    /// Another value was put in its place.
    Replaced,
    /// The version and kind require the field.
    Missing,
    /// The bidder has not answered yet: a price, a percentage, a requested quantity
    /// or a text complement. The file is valid without it.
    Unanswered,
    /// The text or number is longer than the version and kind allow.
    TooLong,
    /// The value is not written as it has to be, e.g. a number with a comma, or a number is
    /// out of range.
    Malformed,
    /// The version and kind do not allow the value here, or it has to be unique.
    NotAllowed,
    /// The file states something else than what the library has calculated, e.g. as the total
    /// of an item. The document contains the calculated value, and only this one is written.
    Deviating,
}

impl NoticeKind {
    /// Returns the name of the kind, e.g. `too long`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::LeftOut => "left out",
            Self::Replaced => "replaced",
            Self::Missing => "missing",
            Self::Unanswered => "unanswered",
            Self::TooLong => "too long",
            Self::Malformed => "malformed",
            Self::NotAllowed => "not allowed",
            Self::Deviating => "deviating",
        }
    }
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.text)
    }
}

impl Document {
    /// Returns what is missing or wrong in the document for its version and kind, in
    /// the order of the document.
    ///
    /// If there are none, or only those of the kinds [`NoticeKind::Unanswered`] and
    /// [`NoticeKind::Deviating`], the file from [`to_xml`](Self::to_xml) is valid by the GAEB
    /// schema. There is also a notice for
    /// each ordinal number that occurs twice, which GAEB forbids but its schemas allow. A
    /// document with notices can still be edited, converted and written, for example as a
    /// draft.
    ///
    /// They are found anew with each call, so they always fit the current state. Only
    /// the amounts and full numbers are taken as they are: after assigning to a field
    /// directly, call [`calculate`](Self::calculate) first.
    ///
    /// Content without a place in the file of a bid is no notice, because `to_xml`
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
        let cx = Cx::new(self.version, self.phase());
        let document = format!("{}, version {}", self.kind, self.version);
        let mut search = Search {
            document: document.clone(),
            ..Search::default()
        };
        search.node(self, &Path::Document, &cx);
        // Whether a name is unique and a reference has a target is only known at the end.
        let Search { names, targets, .. } = &search;
        let repeated = names.iter().filter(|(_, count)| **count > 1);
        let wrong = repeated.map(|(name, _)| *name);
        let targets = targets.iter().map(|id| Name::Id(id));
        let wrong = wrong.chain(targets.filter(|id| !names.contains_key(id)));
        let wrong: HashSet<_> = wrong.collect();
        if !wrong.is_empty() {
            search = Search {
                document,
                wrong,
                ..Search::default()
            };
            search.node(self, &Path::Document, &cx);
        }
        search.notices
    }
}

/// What only one part may have.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Name<'a> {
    /// An identifier in the document.
    Id(&'a str),
    /// A value in the bill of quantities with this serial number.
    InBill(usize, &'a str),
}

/// The notices found so far, and what is needed for them.
#[derive(Default)]
struct Search<'a> {
    /// Kind and version of the document, for the texts.
    document: String,
    notices: Vec<Notice>,
    /// How many bills of quantities were reached.
    bills: usize,
    /// How often each name occurs.
    names: HashMap<Name<'a>, usize>,
    /// The identifiers that references name.
    targets: Vec<&'a str>,
    /// The names that are not unique or that no part has.
    wrong: HashSet<Name<'a>>,
    /// The rules that were already worked out, because the same ones apply to all items.
    rules: BTreeMap<RulesKey, Rc<[Rule]>>,
}

/// The first field or the variant that rules are for, and what they depend on besides the
/// version and kind: `within` and `role`.
type RulesKey = (*const Member, &'static str, &'static str);

/// What the annotations of a field or variant mean in one place of the model.
struct Rule {
    /// The context of the values.
    inner: Cx<'static>,
    required: Cond,
    expected: Cond,
    values: Option<&'static [&'static str]>,
    format: Option<Format>,
    is_plain: bool,
    most: usize,
}

impl Rule {
    fn new(member: &'static Member, cx: &Cx<'_>) -> Self {
        let inner = member.cx(cx);
        // Most conditions can be ruled out here, before it is known which fields have a
        // value. Nothing is required where it is not allowed.
        let test = |cond: Cond| {
            let can_hold = inner.has_place && cond.iter().any(|clause| clause.can_hold(cx));
            if can_hold { cond } else { &[] }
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
struct Field<'a, 'r> {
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
        let key = (std::ptr::from_ref(*first), cx.within, cx.role);
        let rules = self.rules.entry(key);
        Rc::clone(rules.or_insert_with(|| members.map(|member| Rule::new(member, cx)).collect()))
    }

    /// Searches the fields of `node`, which is at `path` and has a place there.
    fn node(&mut self, node: &'a dyn Node, path: &Path<'_>, cx: &Cx<'static>) {
        if (node as &dyn Any).is::<BillOfQuantities>() {
            self.bills += 1;
        }
        let is_choice = node.variant().is_some();
        let before = self.notices.len();
        let parts = node.parts();
        let rules = self.rules(parts.iter().map(|(member, _)| *member), cx);
        let fields: Vec<_> = (parts.into_iter().zip(&*rules))
            .map(|((member, slot), rule)| {
                let values = if slot.is_empty() {
                    Vec::new()
                } else {
                    self.with_place(member, rule, slot, &path.of_member(member, is_choice), cx)
                };
                Field {
                    member,
                    rule,
                    slot,
                    values,
                }
            })
            .collect();
        let mut present = Vec::new();
        for field in &fields {
            field.add_present(&mut present);
        }
        let own = &Cx {
            fields: &present,
            ..*cx
        };
        for field in &fields {
            let path = path.of_member(field.member, is_choice);
            self.deviation(field.slot.deviation(), &path);
            if !field.is_present() && holds(field.rule.required, own) {
                self.missing(field, &path);
                continue;
            }
            self.values(field, &path);
            let result = field.slot.result().filter(|_| field.member.unique);
            if let Some(Some(text)) = result.and_then(|it| it.downcast_ref::<Option<String>>()) {
                self.name(Name::InBill(self.bills, text), text, &path);
            }
            let mut values = field.values.iter().map(|(_, value)| *value);
            if holds(field.rule.expected, own) && values.all(is_blank) {
                self.add(&path, NoticeKind::Unanswered, "not answered yet");
            }
        }
        self.links(&fields, path, own);
        assign_id(&mut self.notices[before..], node);
    }

    /// Returns the values that have a place in the version and kind, and reports the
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
            if cx.phase != DocumentKind::Bid.code() && !is_empty(*value) {
                let path = path.of_value(member, *number);
                let text = format!("not allowed here ({})", self.document);
                self.add(&path, NoticeKind::NotAllowed, text);
                assign_id(self.notices.last_mut(), *value);
            }
            false
        });
        values
    }

    fn deviation(&mut self, deviation: Option<(String, String)>, path: &Path<'_>) {
        if let Some((stated, result)) = deviation {
            let text = format!("{stated} in the file, but {result} calculated");
            self.add(path, NoticeKind::Deviating, text);
        }
    }

    /// Reports a required field without a value, or what is required in it.
    fn missing(&mut self, field: &Field<'a, '_>, path: &Path<'_>) {
        if field.member.holds == Holds::Computed {
            return self.add(path, NoticeKind::Missing, "cannot be calculated");
        }
        let before = self.notices.len();
        // A struct without content is not in the file, but says what it needs.
        if let Some(value) = field.slot.values().next() {
            self.node(value, path, &field.rule.inner);
        }
        if self.notices.len() == before {
            self.add(path, NoticeKind::Missing, "missing");
        }
    }

    fn values(&mut self, field: &Field<'a, '_>, path: &Path<'_>) {
        let Field { member, rule, .. } = field;
        for (count, (number, value)) in field.values.iter().enumerate() {
            let path = path.of_value(member, *number);
            if count >= rule.most {
                let text = format!("only {} allowed", rule.most);
                self.add(&path, NoticeKind::NotAllowed, text);
            }
            if rule.is_plain
                && let Some(text) = (*value as &dyn Any).downcast_ref::<Text>()
            {
                if *text != text.unformatted() {
                    let text = "must be one line without formatting";
                    self.add(&path, NoticeKind::Malformed, text);
                }
                self.format(&text.to_string(), rule.format, &path);
            }
            let Some(text) = value.text() else {
                self.node(*value, &path, &rule.inner);
                continue;
            };
            let figure = (*value as &dyn Any).downcast_ref::<Figure>();
            self.deviation(figure.and_then(|it| Slot::deviation(&it.0)), &path);
            let allowed = match rule.values.filter(|values| !values.contains(&text)) {
                Some(values) => Some(values.to_vec()),
                None if holds(value.allowed(), &rule.inner) => None,
                None => {
                    let options = value.options().iter();
                    let options = options.filter(|(when, _)| holds(when, &rule.inner));
                    Some(options.map(|(_, text)| *text).collect())
                }
            };
            if let Some(allowed) = allowed {
                let text = format!("must be one of `{}`", allowed.join("`, `"));
                self.add(&path, NoticeKind::NotAllowed, text);
            }
            self.text(text, field, &path);
        }
    }

    fn text(&mut self, text: &'a str, field: &Field<'_, '_>, path: &Path<'_>) {
        if let Some(wrong) = text.chars().find(|c| !is_xml_char(*c)) {
            let text = format!("XML cannot contain the character {wrong:?}");
            self.add(path, NoticeKind::Malformed, text);
        }
        // A variant may have an annotation that its text can be missing.
        let is_open = field.member.holds == Holds::Variant && field.member.required.is_empty();
        let format = field.rule.format.filter(|_| !(is_open && text.is_empty()));
        self.format(text, format, path);
        let id = text.trim_ascii();
        match format {
            Some(Format::Id) => self.name(Name::Id(id), id, path),
            Some(Format::Reference) => {
                self.targets.push(id);
                if self.wrong.contains(&Name::Id(id)) {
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

    fn name(&mut self, name: Name<'a>, text: &str, path: &Path<'_>) {
        *self.names.entry(name).or_default() += 1;
        if self.wrong.contains(&name) {
            let text = format!("{text:?} is not unique");
            self.add(path, NoticeKind::NotAllowed, text);
        }
    }

    fn format(&mut self, text: &str, format: Option<Format>, path: &Path<'_>) {
        match format.map(|format| format.check(text)) {
            None | Some(Ok(())) => {}
            Some(Err(Fault::TooLong(text))) => self.add(path, NoticeKind::TooLong, text),
            Some(Err(Fault::Malformed(name))) => {
                self.add(path, NoticeKind::Malformed, format!("must be {name}"));
            }
        }
    }

    /// Checks the dependencies between the fields of a struct.
    fn links(&mut self, fields: &[Field<'_, '_>], path: &Path<'_>, cx: &Cx<'_>) {
        for own in fields.iter().filter(|field| field.is_present()) {
            for link in own.member.links.iter().filter(|link| holds(link.when, cx)) {
                let mut others = link.others.iter().map(|i| &fields[*i]);
                let path = |field: &Field<'_, '_>| Path::Field(path, field.member.name);
                let name = own.member.name;
                match link.kind {
                    LinkKind::Requires => {
                        if let Some(first) = others.clone().next()
                            && !others.any(Field::is_present)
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

impl<'a> Field<'a, '_> {
    fn is_present(&self) -> bool {
        !self.values.is_empty() || self.slot.result().is_some()
    }

    /// Adds the names of the fields that have a value, also of one without a place: a bid
    /// keeps what the tender asks for. Those of a struct that has no element of its
    /// own and always exists belong to the same element, e.g. the flags of an item.
    fn add_present(&self, present: &mut Vec<Present<'a>>) {
        let first = self.slot.values().next();
        if self.is_present() || first.is_some_and(|value| !is_empty(value)) {
            present.push((self.member.name, first.and_then(Node::text)));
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
    let is_empty = |(_, slot): (_, &dyn Slot)| slot.is_empty() && slot.result().is_none();
    member.is_inline(cx) && is_struct && value.parts().into_iter().all(is_empty)
}

/// Whether the value is a struct without content. Calculated fields do not count, because
/// they are only written where they have a place.
fn is_empty(value: &dyn Node) -> bool {
    let mut slots = value.parts().into_iter().map(|(_, slot)| slot);
    value.text().is_none() && value.variant().is_none() && slots.all(<dyn Slot>::is_empty)
}

/// Whether the bidder has not filled in the value. Dots or a line only mark its place.
fn is_blank(value: &dyn Node) -> bool {
    let is_open = |text: &str| {
        let mut chars = text.chars();
        chars.all(|c| c.is_whitespace() || matches!(c, '.' | '…' | '_'))
    };
    if let Some(text) = (value as &dyn Any).downcast_ref::<Text>() {
        return is_open(&text.to_string());
    }
    let mut inner = value
        .parts()
        .into_iter()
        .flat_map(|(_, slot)| slot.values());
    value.text().is_none_or(is_open) && inner.all(is_blank)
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
