//! What the versions say in different ways though they mean the same.
//!
//! The annotations of the model say where a value may be, but not how to say
//! it elsewhere. That is here, one function for each difference.

use std::mem;

use Piece::{Inside, Outside};

use crate::model::{
    ComponentKind, ComponentLabel, Description, Document, MasterAgreement, Phase, Span,
    SubDescription, Table, Text, TextComplement, TextNode, Version, YesNo,
};
use crate::xml::trim;

/// Whether the version has another place for a part of a text, to which
/// [`adapt`] moves it, or what it contains.
pub(super) fn moves(node: &TextNode) -> bool {
    match node {
        TextNode::Complement(_) => true,
        // The text itself has no place in a bid, but its complements have.
        TextNode::Text(text) => text.content.iter().any(has_complement),
        node => is_list(node),
    }
}

/// Simplifies what would have no place in the version of the document.
pub(super) fn simplify(document: &mut Document) {
    if document.version < Version::V3_2 {
        document.edit(remove_formatting);
        if document.phase != Phase::Bid {
            // A bid has neither of both.
            document.edit(free_quantity_only);
        }
    }
}

/// Says the content of a document as its version and phase do. The content has
/// a place there, or [`moves`] is true for it.
pub(super) fn adapt(document: &mut Document) {
    let (version, phase) = (document.version, document.phase);
    if phase == Phase::Bid {
        document.edit(answer_in_long_text);
    }
    if phase == Phase::Bid && version <= Version::V3_2 {
        document.edit(keep_only_complements);
    } else if version < Version::V3_2 {
        document.edit(separate_complements);
        document.edit(surround_complement);
    }
    if version < Version::V3_2 {
        document.edit(replace_lists_in_cells);
        document.edit(put_lists_between_items);
    } else {
        document.edit(put_lists_into_items);
        document.edit(remove_empty_lists);
        document.edit(name_component_kind);
        document.edit(free_quantity_as_request);
    }
}

/// A bid has long texts only, so there has to be one for the answers. It keeps
/// the identifier of the description, by which both sides find it.
fn answer_in_long_text(description: &mut Description) {
    description.detail.get_or_insert_default();
}

/// The bidder gets back only the text complements, without the text around.
fn keep_only_complements(description: &mut Description) {
    if let Some(text) = &mut description.detail {
        let nodes = mem::take(&mut text.content).into_iter();
        let pieces = nodes.flat_map(split_at_complements);
        text.content = pieces.filter(is_complement).collect();
    }
}

/// Text complements are between texts, not within them.
fn separate_complements(description: &mut Description) {
    if let Some(text) = &mut description.detail {
        let nodes = mem::take(&mut text.content).into_iter();
        text.content = nodes.flat_map(split_at_complements).collect();
    }
}

/// 3.1 has the same list in a cell only as paragraphs.
fn replace_lists_in_cells(node: &mut TextNode) {
    if let TextNode::Cell(text) | TextNode::HeaderCell(text) = node {
        text.content = without_lists(mem::take(&mut text.content));
    }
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

/// A list has at least one item.
fn remove_empty_lists(text: &mut Text) {
    text.content.retain(|node| match node {
        TextNode::List(list) | TextNode::OrderedList(list) => !list.content.is_empty(),
        _ => true,
    });
}

/// The name of a master agreement is plain text.
fn remove_formatting(agreement: &mut MasterAgreement) {
    if let Some(label) = &mut agreement.label {
        let text = plain(&label.content);
        *label = Text {
            content: vec![TextNode::Span(Span {
                text: trim(&text).to_owned(),
                ..Span::default()
            })],
            ..Text::default()
        };
    }
}

/// A text complement has a text before and after it, even if it is empty.
fn surround_complement(complement: &mut TextComplement) {
    complement.caption.get_or_insert_default();
    complement.tail.get_or_insert_default();
}

/// A free quantity is a request for the quantity: 3.1 has either of both.
fn free_quantity_only(sub: &mut SubDescription) {
    if sub.quantity_to_be_determined == Some(YesNo::Yes) {
        sub.quantity_requested = None;
    }
}

/// A free quantity is a request for the quantity: since 3.2 it is given too.
fn free_quantity_as_request(sub: &mut SubDescription) {
    if sub.quantity_to_be_determined == Some(YesNo::Yes) {
        sub.quantity_requested = Some(YesNo::Yes);
    }
}

/// 3.1 does not say what a unit price component holds; so it is unknown.
fn name_component_kind(label: &mut ComponentLabel) {
    label.kind.get_or_insert(ComponentKind::Unknown);
}

fn is_list(node: &TextNode) -> bool {
    matches!(node, TextNode::List(_) | TextNode::OrderedList(_))
}

fn is_complement(node: &TextNode) -> bool {
    matches!(node, TextNode::Complement(_))
}

fn has_complement(node: &TextNode) -> bool {
    let has = |text: &Text| text.content.iter().any(has_complement);
    match node {
        TextNode::Table(table) => table.rows.iter().any(has),
        node => is_complement(node) || text_of(node).is_some_and(has),
    }
}

/// The text of a node that is nothing but a text.
fn text_of(node: &TextNode) -> Option<&Text> {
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

/// Like [`text_of`], to change it.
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
#[allow(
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
