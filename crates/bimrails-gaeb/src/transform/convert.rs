//! Another version or phase: the document without what has no place there, and
//! the rest in the words of that version.
//!
//! The annotations of the model say what has a place; [`Fitting`] needs no
//! change for a new field, version or phase. They do not say how versions
//! write the same in different ways. That is in [`simplify`] and [`adapt`].

use std::any::Any;
use std::{fmt, mem};

use Piece::{Inside, Outside};

use super::{Loss, Transformation, Transformed};
use crate::Error;
use crate::model::{
    ComponentKind, ComponentLabel, Description, Document, MasterAgreement, Phase, Span,
    SubDescription, Table, Text, TextComplement, TextNode, Version, YesNo,
};
use crate::node::{Node, Slot, find};
use crate::rules::{Cx, Holds, LinkKind, Member, holds};

/// Takes a document to another version, phase or both.
///
/// Content that the version or phase has no place for is left out and
/// reported as [`Loss`]. This is what makes one phase out of another: a tender
/// (83) made from a cost estimate (82) has no prices, and a bid (84) made from
/// a tender has the ordinal numbers, quantities and text complements to
/// answer, but no short texts.
///
/// Version 3.1 allows nearly the same content in all phases, even prices in a
/// tender. So a document of 3.1 that is taken to a phase keeps only what 3.2
/// allows there, also if it is in that phase already: while someone works on it,
/// it may have more. Only [`Convert::to_version`] leaves the phase alone.
///
/// The amounts depend only on what is in the document. Without the marks of an
/// alternative, for one, an item counts like any other.
///
/// What versions say in different ways is not lost and not reported: e.g.
/// nested lists, or text complements within a paragraph. Formatting that an
/// older version lacks becomes simpler there; the text stays.
///
/// Content is never made up or cut off. What the new version or phase requires
/// in addition, such as the bidder of a bid, or limits more, such as the
/// length of a name, is left to the caller. The same goes for
/// [`Document::creation`], which says who wrote a file and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Convert {
    version: Option<Version>,
    phase: Option<Phase>,
}

impl Convert {
    /// To a version and phase.
    #[must_use]
    pub fn to(version: Version, phase: Phase) -> Self {
        Self {
            version: Some(version),
            phase: Some(phase),
        }
    }

    /// To a version. The phase stays, with all that the version allows in it.
    #[must_use]
    pub fn to_version(version: Version) -> Self {
        Self {
            version: Some(version),
            phase: None,
        }
    }

    /// To a phase, in the same version.
    #[must_use]
    pub fn to_phase(phase: Phase) -> Self {
        Self {
            version: None,
            phase: Some(phase),
        }
    }
}

impl Transformation for Convert {
    /// # Errors
    ///
    /// If the version does not have the phase.
    fn apply(&self, mut document: Document) -> Result<Transformed, Error> {
        let phase = self.phase.unwrap_or(document.phase);
        let version = self.version.unwrap_or(document.version);
        let mut cx = Cx::new(version, phase.code());
        if !holds(phase.allowed(), &cx) {
            let reason = format!("{:?} is not in version {}", phase.code(), version.number());
            return Err(Error::invalid("phase", reason));
        }
        // The schema of 3.1 is the same for all phases but 84. So it does not say
        // what belongs to a phase, but that of 3.2 does.
        if self.phase.is_some() && phase != Phase::Bid {
            cx.phases_of = version.max(Version::V3_2);
        }
        (document.version, document.phase) = (version, phase);
        simplify(&mut document);
        let mut fitting = Fitting::default();
        fitting.fit(&mut document, &Path::Document, &cx);
        adapt(&mut document);
        Ok(Transformed {
            document,
            losses: fitting.losses,
        })
    }
}

/// Fits the values of a document into a version and phase.
#[derive(Default)]
struct Fitting {
    losses: Vec<Loss>,
}

impl Fitting {
    /// Leaves out the parts of the value at `path` that have no place.
    fn fit(&mut self, node: &mut dyn Node, path: &Path<'_>, cx: &Cx<'_>) {
        // The path says where a value is, not which variant it is.
        let is_choice = node.variant().is_some();
        let mut fields: Vec<_> = (node.parts_mut().into_iter())
            .map(|(member, slot)| Field {
                path: if is_choice {
                    *path
                } else {
                    Path::Field(path, member.name)
                },
                member,
                slot,
                is_lost: false,
            })
            .collect();
        let present = fields.iter().filter(|field| field.is_present());
        let present: Vec<_> = present.map(|field| field.member.name).collect();
        let cx = &Cx {
            fields: &present,
            ..*cx
        };
        for field in &mut fields {
            let was_present = field.is_present();
            let (member, path) = (field.member, &field.path);
            (field.slot).retain(&mut |number, value| {
                self.keep(member, value, &path.of_value(member, number), cx)
            });
            field.is_lost = was_present && !field.is_present();
        }
        while let Some(i) = conflict(&fields, cx) {
            self.leave_out(&mut fields[i]);
        }
    }

    /// Leaves out all values of a field, and what is known of their parts.
    fn leave_out(&mut self, field: &mut Field<'_>) {
        let (member, path) = (field.member, &field.path);
        let outer = path.to_string();
        let is_within = |loss: &Loss| {
            let rest = loss.path.strip_prefix(&outer);
            rest.is_some_and(|rest| rest.starts_with(['.', '[']))
        };
        self.losses.retain(|loss| !is_within(loss));
        (field.slot).retain(&mut |number, _| {
            self.lose(&path.of_value(member, number), None);
            false
        });
        field.is_lost = true;
    }

    fn lose(&mut self, path: &Path<'_>, replacement: Option<String>) {
        self.losses.push(Loss {
            path: path.to_string(),
            replacement,
        });
    }

    /// Fits a value of the field or variant `member`; false if it has no place.
    fn keep(
        &mut self,
        member: &Member,
        value: &mut dyn Node,
        path: &Path<'_>,
        cx: &Cx<'_>,
    ) -> bool {
        let mut inner = member.cx(cx);
        if member.holds == Holds::Variant {
            // Whether the variant has a place is known from the field it is in.
            inner.has_place = cx.has_place;
        } else if let Some(variant) = value.variant() {
            let node = (value as &dyn Any).downcast_ref::<TextNode>();
            let moves = inner.has_place && node.is_some_and(moves);
            inner.has_place = moves || variant.cx(&inner).has_place;
        }
        // Of a value that is always there, only the parts are left out.
        if !inner.has_place && !matches!(member.holds, Holds::Always | Holds::Variant) {
            self.lose(path, None);
            return false;
        }
        let suits = |value: &dyn Node| {
            holds(value.allowed(), &inner)
                && (value.text()).is_none_or(|text| member.lists(text, &inner))
        };
        if !suits(value) {
            let is_replaced = value.substitute() && suits(value);
            let text = value.text().filter(|_| is_replaced);
            self.lose(path, text.map(str::to_owned));
            return is_replaced;
        }
        self.fit(value, path, &inner);
        true
    }
}

/// A field of a value that is fitted.
struct Field<'a> {
    member: &'static Member,
    slot: &'a mut dyn Slot,
    path: Path<'a>,
    /// It had a value, which has no place.
    is_lost: bool,
}

impl Field<'_> {
    /// A value that is always there stays even if it is lost.
    fn is_present(&self) -> bool {
        !self.is_lost && !self.slot.is_empty()
    }
}

/// A field that has no place because of another one: it needs one that was
/// lost, or comes after one that excludes it.
fn conflict(fields: &[Field<'_>], cx: &Cx<'_>) -> Option<usize> {
    let present = |i: &usize| fields[*i].is_present();
    (0..fields.len()).filter(present).find_map(|own| {
        let links = fields[own].member.links.iter();
        let mut links = links.filter(|link| holds(link.when, cx));
        links.find_map(|link| match link.kind {
            LinkKind::Requires => {
                let is_lost = link.others.iter().any(|i| fields[*i].is_lost);
                (is_lost && !link.others.iter().any(present)).then_some(own)
            }
            LinkKind::Excludes => link.others.iter().copied().find(present),
        })
    })
}

/// The way from the document to a value.
#[derive(Clone, Copy)]
enum Path<'a> {
    Document,
    Field(&'a Self, &'static str),
    /// One of several values of a field.
    Number(&'a Self, usize),
}

impl Path<'_> {
    /// The path of a value of the field `member`, which is at this path.
    fn of_value(&self, member: &Member, number: usize) -> Path<'_> {
        match member.holds {
            Holds::Many => Path::Number(self, number),
            _ => *self,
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

/// Whether the version has another place for a part of a text, to which
/// [`adapt`] moves it, or what it contains.
fn moves(node: &TextNode) -> bool {
    // A text itself has no place in a bid, but its complements have.
    let may_answer = matches!(node, TextNode::Complement(_) | TextNode::Text(_));
    is_list(node) || (may_answer && !find::<TextComplement>(node).is_empty())
}

/// Simplifies what would have no place in the version of the document, before
/// it is left out.
fn simplify(document: &mut Document) {
    if document.version >= Version::V3_2 {
        return;
    }
    // The name of a master agreement is plain text.
    document.edit(|agreement: &mut MasterAgreement| {
        if let Some(label) = &mut agreement.label {
            let text = plain(&label.content);
            *label = Text {
                content: vec![TextNode::Span(Span {
                    text: text.trim_ascii().to_owned(),
                    ..Span::default()
                })],
                ..Text::default()
            };
        }
    });
    // A free quantity is a request for the quantity: 3.1 has either of both, and
    // a bid neither.
    if document.phase != Phase::Bid {
        document.edit(|sub: &mut SubDescription| {
            if sub.quantity_to_be_determined == Some(YesNo::Yes) {
                sub.quantity_requested = None;
            }
        });
    }
}

/// Says the content of a document as its version and phase do. The content has
/// a place there, or [`moves`] is true for it.
fn adapt(document: &mut Document) {
    let (version, phase) = (document.version, document.phase);
    if phase == Phase::Bid {
        // A bid has long texts only, so there has to be one for the answers. It
        // keeps the identifier of the description, by which both sides find it.
        document.edit(|description: &mut Description| {
            description.detail.get_or_insert_default();
        });
    }
    // The bidder gets back only the text complements, without the text around.
    let only_complements = phase == Phase::Bid && version <= Version::V3_2;
    if only_complements || version < Version::V3_2 {
        // Text complements are between texts, not within them.
        document.edit(|description: &mut Description| {
            if let Some(text) = &mut description.detail {
                let nodes = mem::take(&mut text.content).into_iter();
                let mut nodes: Vec<_> = nodes.flat_map(split_at_complements).collect();
                nodes.retain(|n| !only_complements || matches!(n, TextNode::Complement(_)));
                text.content = nodes;
            }
        });
    }
    if version < Version::V3_2 {
        if !only_complements {
            // There is a text before and after a complement, even if it is empty.
            document.edit(|complement: &mut TextComplement| {
                complement.caption.get_or_insert_default();
                complement.tail.get_or_insert_default();
            });
        }
        // A cell has the same list only as paragraphs.
        document.edit(|node: &mut TextNode| {
            if let TextNode::Cell(text) | TextNode::HeaderCell(text) = node {
                text.content = without_lists(mem::take(&mut text.content));
            }
        });
        document.edit(put_lists_between_items);
        return;
    }
    document.edit(put_lists_into_items);
    // A list has at least one item.
    document.edit(|text: &mut Text| {
        text.content.retain(|node| match node {
            TextNode::List(list) | TextNode::OrderedList(list) => !list.content.is_empty(),
            _ => true,
        });
    });
    // 3.1 does not say what a unit price component holds; so it is unknown.
    document.edit(|label: &mut ComponentLabel| {
        label.kind.get_or_insert(ComponentKind::Unknown);
    });
    // A free quantity is a request for the quantity, and both are given.
    document.edit(|sub: &mut SubDescription| {
        if sub.quantity_to_be_determined == Some(YesNo::Yes) {
            sub.quantity_requested = Some(YesNo::Yes);
        }
    });
}

/// A list in a list item comes after the item.
fn put_lists_between_items(node: &mut TextNode) {
    if let TextNode::List(list) | TextNode::OrderedList(list) = node {
        let items = mem::take(&mut list.content).into_iter();
        list.content = items
            .flat_map(|item| match item {
                TextNode::ListItem(mut text) => {
                    let content = mem::take(&mut text.content).into_iter();
                    let parts = content.map(|n| if is_list(&n) { Outside(n) } else { Inside(n) });
                    around(parts, |content| {
                        TextNode::ListItem(Text {
                            content,
                            ..text.clone()
                        })
                    })
                }
                other => vec![other],
            })
            .collect();
    }
}

/// A list after a list item belongs into the item.
fn put_lists_into_items(node: &mut TextNode) {
    if let TextNode::List(list) | TextNode::OrderedList(list) = node {
        for inner in mem::take(&mut list.content) {
            match list.content.last_mut() {
                Some(TextNode::ListItem(item)) if is_list(&inner) => item.content.push(inner),
                _ if is_list(&inner) => list.content.push(TextNode::ListItem(Text {
                    content: vec![inner],
                    ..Text::default()
                })),
                _ => list.content.push(inner),
            }
        }
    }
}

fn is_list(node: &TextNode) -> bool {
    matches!(node, TextNode::List(_) | TextNode::OrderedList(_))
}

/// The text of a node that is nothing but a text.
fn text_of_mut(node: &mut TextNode) -> Option<&mut Text> {
    match node {
        TextNode::Text(text)
        | TextNode::Paragraph(text)
        | TextNode::Division(text)
        | TextNode::List(text)
        | TextNode::OrderedList(text)
        | TextNode::ListItem(text)
        | TextNode::HeaderCell(text)
        | TextNode::Cell(text) => Some(text),
        _ => None,
    }
}

/// A part of the content of a node that is split.
#[expect(
    clippy::large_enum_variant,
    reason = "short-lived, and most parts are nodes too"
)]
enum Piece<T> {
    /// Stays in the node.
    Inside(T),
    /// Has to be outside of it.
    Outside(TextNode),
}

/// Splits the content of a node: consecutive parts that stay go into a copy of
/// it, made by `node`, and the others between these copies.
fn around<T>(
    parts: impl Iterator<Item = Piece<T>>,
    node: impl Fn(Vec<T>) -> TextNode,
) -> Vec<TextNode> {
    let (mut nodes, mut open) = (Vec::new(), Vec::new());
    for part in parts {
        match part {
            Inside(part) => open.push(part),
            Outside(other) => {
                if !open.is_empty() {
                    nodes.push(node(mem::take(&mut open)));
                }
                nodes.push(other);
            }
        }
    }
    if !open.is_empty() || nodes.is_empty() {
        nodes.push(node(open));
    }
    nodes
}

/// The node without the text complements in it, which are between its pieces.
fn split_at_complements(mut node: TextNode) -> Vec<TextNode> {
    if let TextNode::Table(table) = &mut node {
        let rows = mem::take(&mut table.rows).into_iter();
        // A row is no node of its own; any node of a text stands for it.
        let pieces = rows.flat_map(|row| split_at_complements(TextNode::Division(row)));
        let pieces = pieces.map(|piece| match piece {
            TextNode::Division(row) => Inside(row),
            complement => Outside(complement),
        });
        return around(pieces, |rows| {
            TextNode::Table(Table {
                rows,
                ..table.clone()
            })
        });
    }
    let Some(text) = text_of_mut(&mut node) else {
        return vec![node];
    };
    let content = mem::take(&mut text.content).into_iter();
    let parts = content.flat_map(split_at_complements).map(|n| match n {
        TextNode::Complement(_) => Outside(n),
        _ => Inside(n),
    });
    around(parts, |content| {
        let mut piece = node.clone();
        if let Some(text) = text_of_mut(&mut piece) {
            text.content = content;
        }
        piece
    })
}

/// The nodes with a paragraph for each list item.
fn without_lists(nodes: Vec<TextNode>) -> Vec<TextNode> {
    let paragraphs = |node| match node {
        TextNode::List(list) | TextNode::OrderedList(list) => {
            let items = list.content.into_iter().flat_map(|item| match item {
                TextNode::ListItem(item) => {
                    let parts = without_lists(item.content).into_iter().map(|n| match n {
                        TextNode::Span(_) | TextNode::LineBreak => Inside(n),
                        _ => Outside(n),
                    });
                    around(parts, |content| {
                        TextNode::Paragraph(Text {
                            content,
                            ..Text::default()
                        })
                    })
                }
                other => without_lists(vec![other]),
            });
            items.collect()
        }
        other => vec![other],
    };
    nodes.into_iter().flat_map(paragraphs).collect()
}

/// The text of the nodes, with a space where a new line starts.
fn plain(nodes: &[TextNode]) -> String {
    let mut text = String::new();
    for node in nodes {
        match node {
            TextNode::Span(span) => text += &span.text,
            TextNode::Paragraph(inner) | TextNode::Division(inner) => {
                text += " ";
                text += &plain(&inner.content);
            }
            _ => text += " ",
        }
    }
    text
}
