//! Conversion to another version or phase.
//!
//! [`fit`] leaves out what the target does not allow. It reads the rules
//! from the annotations of the model and needs no change for a new field,
//! version or phase. The annotations do not cover content that the versions
//! express in different ways; [`simplify`] and [`adapt`] convert that.

use std::any::Any;
use std::{fmt, mem};

use Piece::{Inside, Outside};

use super::Loss;
use crate::Error;
use crate::model::{
    ComponentKind, ComponentLabel, Content, CostElement, CostEntry, Description, Document, Entry,
    MasterAgreement, MasterAgreementItem, Phase, Span, SubDescription, Table, Text, TextComplement,
    TextNode, Version, YesNo,
};
use crate::node::{Node, Slot, edit, find};
use crate::rules::{self, Cx, Holds, LinkKind, Member, holds};

impl Document {
    /// Converts the document to another version, phase or both. `None` keeps the
    /// current one. Giving the current phase removes everything it does not allow.
    ///
    /// Content that the target does not allow is left out and reported as a
    /// [`Loss`]. This is also how one phase becomes another: a tender (83) made
    /// from a cost estimate (82) has no prices. A bid (84) made from a tender keeps
    /// the ordinal numbers, the quantities and the text complements to fill in, but
    /// not the short texts.
    ///
    /// Some content is only written differently in another version or phase. It is
    /// rewritten and not reported:
    ///
    /// - nested lists, lists in the long texts of a time contract, and text complements
    ///   within a paragraph
    /// - formatting that an older version lacks; the text stays
    /// - the bill of quantities, which is inside the cost determination in the phases
    ///   50 and 51. It is moved out of it only if it is the only one.
    /// - the numbers of cost elements, which are full numbers in 50.2 and 51.2 and
    ///   parts of them in 50.1 and 51.1
    /// - the reference of an individual order (86ZE) to the time contract: the
    ///   [`catalogue_number`](Description::catalogue_number) of each item becomes its
    ///   ordinal number in the converted bill, such as `10.0020`. It stays empty if the
    ///   ordinal number has an index or letters, which the reference cannot contain.
    ///
    /// # What the caller has to do
    ///
    /// Nothing is made up or shortened. If the target requires more, such as the bidder
    /// of a bid, or allows less, such as a shorter name, the caller has to change the
    /// document. The same applies to [`creation`](Self::creation), which says who wrote a
    /// file and when. An individual order, for example, needs the ordered quantities,
    /// which the time contract does not contain.
    ///
    /// A reference to an entry that was left out stays as well. This can happen to
    /// items for master agreements, which only the phases 50 to 52 and those of a time
    /// contract have.
    ///
    /// # Amounts
    ///
    /// Amounts are calculated from what the new document contains. If the target
    /// cannot mark an item as an alternative, for example, that item counts like
    /// any other.
    ///
    /// # Version 3.1
    ///
    /// Version 3.1 allows nearly the same content in all phases, even prices in a
    /// tender. When a phase other than the bid (84) is given, the rules of version 3.2
    /// decide what a document of 3.1 may contain. The bid has a schema of its own.
    /// Without a phase, everything that 3.1 allows stays.
    ///
    /// # Errors
    ///
    /// If the version does not have the phase.
    pub fn convert(
        &mut self,
        version: Option<Version>,
        phase: Option<Phase>,
    ) -> Result<Vec<Loss>, Error> {
        let is_given = phase.is_some();
        let version = version.unwrap_or(self.version);
        let phase = phase.unwrap_or(self.phase);
        let mut cx = Cx::new(version, phase.code());
        if !holds(phase.allowed(), &cx) {
            let reason = format!("{:?} is not in version {version}", phase.code());
            return Err(Error::new("phase", reason));
        }
        // Version 3.1 has a single schema for all phases but 84, so it does not
        // say what belongs to a phase. The schemas of 3.2 do.
        if is_given && phase != Phase::Bid {
            cx.phases_of = version.max(Version::V3_2);
        }
        let is_new_order = phase == Phase::TimeContractOrder && self.phase != phase;
        (self.version, self.phase) = (version, phase);
        move_bill(self);
        if is_new_order && let Some(bill) = &mut self.bill_of_quantities {
            refer_to_contract(&mut bill.content, Some(""));
        }
        if let (Some(numbers), Some(costs)) = (CostNumbers::of(phase), &mut self.cost_determination)
        {
            numbers.apply(&mut costs.content, "");
        }
        simplify(self);
        let mut losses = Vec::new();
        fit(self, &Path::Document, &cx, &mut losses);
        adapt(self);
        self.calculate();
        Ok(losses)
    }
}

/// Leaves out the parts of `node`, which is at `path`, that the version and phase
/// do not allow, and adds them to `losses`. Returns false if it lost a part
/// without which it makes no sense.
fn fit(node: &mut dyn Node, path: &Path<'_>, cx: &Cx<'_>, losses: &mut Vec<Loss>) -> bool {
    // Variants do not appear in paths.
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
            losses: Vec::new(),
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
        let (member, path, losses) = (field.member, &field.path, &mut field.losses);
        let mut free = rules::value(member.most, cx).unwrap_or(usize::MAX);
        let mut is_refused = false;
        (field.slot).retain(&mut |number, value| {
            let path = path.of_value(member, number);
            if free == 0 {
                losses.push(path.lost(None));
                return false;
            }
            let is_kept = keep(member, value, &path, cx, losses);
            free -= usize::from(is_kept);
            is_refused |= !is_kept;
            is_kept
        });
        // The value of a variant cannot be removed here, only the whole choice.
        let is_variant = member.holds == Holds::Variant;
        field.is_lost = was_present && (!field.is_present() || is_variant && is_refused);
    }
    while let Some(i) = conflict(&fields, cx) {
        fields[i].leave_out();
    }
    let mut lost = fields.iter().filter(|field| field.is_lost);
    // A choice makes no sense without the value of its variant.
    let is_whole =
        !lost.any(|it| it.member.holds == Holds::Variant || holds(it.member.essential, cx));
    losses.extend(fields.into_iter().flat_map(|field| field.losses));
    is_whole
}

/// Fits a value of the field or variant `member`. Returns false if the
/// value has to be left out.
fn keep(
    member: &Member,
    value: &mut dyn Node,
    path: &Path<'_>,
    cx: &Cx<'_>,
    losses: &mut Vec<Loss>,
) -> bool {
    let mut inner = member.cx(cx);
    if member.holds == Holds::Variant {
        // Already decided for the field that holds the choice, see below.
        inner.has_place = cx.has_place;
    } else if let Some(variant) = value.variant() {
        let node = (value as &dyn Any).downcast_ref::<TextNode>();
        // A complement in a short text stays where it is or is left out.
        let is_short = inner.within == "outline";
        let moves = inner.has_place && !is_short && node.is_some_and(moves);
        inner.has_place = moves || variant.cx(&inner).has_place;
    }
    // A value that always exists cannot be left out; only its parts can.
    if !inner.has_place && !matches!(member.holds, Holds::Always | Holds::Variant) {
        losses.push(path.lost(None));
        return false;
    }
    let suits = |value: &dyn Node| {
        holds(value.allowed(), &inner) && (value.text()).is_none_or(|text| member.lists(text, cx))
    };
    if !suits(value) {
        let is_replaced = value.substitute() && suits(value);
        let text = value.text().filter(|_| is_replaced);
        losses.push(path.lost(text.map(str::to_owned)));
        return is_replaced;
    }
    let before = losses.len();
    if !fit(value, path, &inner, losses) {
        // The loss of a variant is that of the choice, which has the same path.
        if member.holds != Holds::Variant {
            losses.truncate(before);
            losses.push(path.lost(None));
        }
        return false;
    }
    // Without an element of its own, a struct only exists with content.
    let is_struct = value.text().is_none() && value.variant().is_none();
    let is_nothing = member.holds == Holds::One
        && member.is_inline(cx)
        && is_struct
        && value.parts().into_iter().all(Slot::is_empty);
    !is_nothing
}

/// A field of the value being fitted.
struct Field<'a> {
    member: &'static Member,
    slot: &'a mut dyn Slot,
    path: Path<'a>,
    /// The field had a value, which was left out.
    is_lost: bool,
    /// What was left out of the field.
    losses: Vec<Loss>,
}

impl Field<'_> {
    /// A field that always has a value keeps it even if it is lost.
    fn is_present(&self) -> bool {
        !self.is_lost && !self.slot.is_empty()
    }

    /// Leaves out the whole field, which replaces the losses in it.
    fn leave_out(&mut self) {
        let Self {
            member,
            path,
            losses,
            ..
        } = self;
        losses.clear();
        self.slot.retain(&mut |number, _| {
            losses.push(path.of_value(member, number).lost(None));
            false
        });
        self.is_lost = true;
    }
}

/// Finds a field that has to be left out because of another one: it requires a
/// field that was lost, or another field excludes it.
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

/// The path from the document to a value.
#[derive(Clone, Copy)]
enum Path<'a> {
    Document,
    Field(&'a Self, &'static str),
    /// One of several values of a field.
    Number(&'a Self, usize),
}

impl Path<'_> {
    /// The path of one value of `member`, whose own path this is.
    fn of_value(&self, member: &Member, number: usize) -> Path<'_> {
        match member.holds {
            Holds::Many => Path::Number(self, number),
            _ => *self,
        }
    }

    fn lost(&self, replacement: Option<String>) -> Loss {
        Loss {
            path: self.to_string(),
            replacement,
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

/// Whether [`adapt`] moves the node, or text complements in it, to a place that
/// the version allows. Such a node must not be left out.
fn moves(node: &TextNode) -> bool {
    // A bid does not allow the text itself, but the complements in it.
    let may_answer = matches!(node, TextNode::Complement(_) | TextNode::Text(_));
    is_list(node) || (may_answer && !find::<TextComplement>(node).is_empty())
}

/// How the phases of a cost determination number the sections and elements.
#[derive(Clone, Copy)]
enum CostNumbers {
    /// Only the part for the own level (50.1 and 51.1).
    Part,
    /// The full number (50.2 and 51.2).
    Full,
}

impl CostNumbers {
    /// `None` for a phase without a cost determination.
    fn of(phase: Phase) -> Option<Self> {
        match phase {
            Phase::CostCatalogue1 | Phase::CostDetermination1 => Some(Self::Part),
            Phase::CostCatalogue2 | Phase::CostDetermination2 => Some(Self::Full),
            _ => None,
        }
    }

    /// Changes the numbers of the entries. `above` is the full number of the
    /// level that contains them.
    fn apply(self, entries: &mut [CostEntry], above: &str) {
        for entry in entries {
            match entry {
                CostEntry::Section(it) => {
                    let own = self.change(&mut it.number, &mut it.full_number, above);
                    self.apply(&mut it.content, &own);
                }
                CostEntry::Element(it) | CostEntry::Dimension(it) | CostEntry::Category(it) => {
                    self.apply_to_element(it, above);
                }
            }
        }
    }

    fn apply_to_element(self, it: &mut CostElement, above: &str) {
        let own = self.change(&mut it.number, &mut it.full_number, above);
        for element in &mut it.elements {
            self.apply_to_element(element, &own);
        }
    }

    /// Changes the numbers of one entry and returns its full number, which
    /// consists of the parts of all levels, separated by dots. A part that
    /// contradicts the full number is kept next to it, so that the conversion
    /// reports the loss.
    fn change(self, part: &mut Option<String>, full: &mut Option<String>, above: &str) -> String {
        let joined = |part: &str| match above {
            "" => part.to_owned(),
            _ => format!("{above}.{part}"),
        };
        let calculated = part.as_deref().map(joined);
        let number = full.clone().or_else(|| calculated.clone());
        match self {
            Self::Full => full.clone_from(&number),
            Self::Part if part.is_none() => {
                *part = full.take().map(|own| {
                    let rest = (own.strip_prefix(above).filter(|_| !above.is_empty()))
                        .and_then(|rest| rest.strip_prefix('.'));
                    rest.map_or_else(|| own.clone(), str::to_owned)
                });
            }
            Self::Part if *full == calculated => *full = None,
            Self::Part => {}
        }
        number.unwrap_or_else(|| above.to_owned())
    }
}

/// Moves the bill of quantities to where the phase has it: into the cost
/// determination or out of it.
fn move_bill(document: &mut Document) {
    let has_costs = CostNumbers::of(document.phase).is_some();
    if has_costs && document.bill_of_quantities.is_some() {
        let costs = document.cost_determination.get_or_insert_default();
        costs
            .bills_of_quantities
            .extend(document.bill_of_quantities.take());
    } else if !has_costs
        && document.bill_of_quantities.is_none()
        && let Some(costs) = &mut document.cost_determination
        && costs.bills_of_quantities.len() == 1
    {
        document.bill_of_quantities = costs.bills_of_quantities.pop();
    }
}

/// Gives the items their ordinal numbers as references to the time contract.
/// `above` is the number of the category that contains them, with a dot at the end,
/// or `None` if a reference cannot contain it.
fn refer_to_contract(content: &mut Content, above: Option<&str>) {
    let full = |number: &Option<String>| {
        let own = number.as_deref()?.trim_ascii();
        let is_number = !own.is_empty() && own.bytes().all(|c| c.is_ascii_digit());
        is_number.then_some(format!("{}{own}", above?))
    };
    let refer = |description: &mut Option<Description>, number, index: &Option<String>| {
        let reference = full(number).filter(|_| index.is_none());
        if reference.is_some() || description.is_some() {
            description.get_or_insert_default().catalogue_number = reference;
        }
    };
    for entry in content.entries_mut() {
        match entry {
            Entry::Category(it) => {
                let above = full(&it.number).map(|number| number + ".");
                if let Some(content) = &mut it.content {
                    refer_to_contract(content, above.as_deref());
                }
            }
            Entry::Item(it) => refer(&mut it.description, &it.number, &it.index),
            Entry::MasterAgreementItems(group) => {
                for item in &mut group.items {
                    match item {
                        MasterAgreementItem::Hourly(it) => {
                            refer(&mut it.description, &it.number, &it.index);
                        }
                        MasterAgreementItem::Material(it) => {
                            refer(&mut it.description, &it.number, &it.index);
                        }
                        MasterAgreementItem::ClientMarkup(it)
                        | MasterAgreementItem::ContractorMarkup(it) => {
                            refer(&mut it.description, &it.number, &it.index);
                        }
                    }
                }
            }
            // An individual order has no other entries.
            Entry::MarkupItem(_) | Entry::Remark(_) | Entry::PerformanceDescription(_) => {}
        }
    }
}

/// Simplifies content that would otherwise be left out in versions before 3.2.
fn simplify(document: &mut Document) {
    if document.version >= Version::V3_2 {
        return;
    }
    // Before 3.2 the name of a master agreement is plain text.
    edit(document, &mut |agreement: &mut MasterAgreement| {
        if let Some(label) = &mut agreement.label {
            let text = plain(&label.content).trim_ascii().to_owned();
            let span = (!text.is_empty()).then(|| {
                TextNode::Span(Span {
                    text,
                    ..Span::default()
                })
            });
            *label = Text {
                content: span.into_iter().collect(),
                ..Text::default()
            };
        }
    });
    // A free quantity (freie Menge) is always a requested quantity. 3.1 allows
    // only one of the two marks, and a bid neither.
    if document.phase != Phase::Bid {
        edit(document, &mut |sub: &mut SubDescription| {
            if sub.quantity_to_be_determined == Some(YesNo::Yes) {
                sub.quantity_requested = None;
            }
        });
    }
}

/// Rewrites content the way its version and phase write it. Everything still in
/// the document is allowed there, or [`moves`] is true for it.
fn adapt(document: &mut Document) {
    let (version, phase) = (document.version, document.phase);
    if phase == Phase::Bid {
        // A bid has only long texts, so one is needed to hold the answers. The
        // description keeps its identifier, which links tender and bid.
        edit(document, &mut |description: &mut Description| {
            description.detail.get_or_insert_default();
        });
    }
    // Up to 3.2, a bid contains only the text complements and not the text
    // around them.
    let only_complements = phase == Phase::Bid && version <= Version::V3_2;
    if only_complements || version < Version::V3_2 {
        // Here text complements stand between texts, not inside them.
        edit(document, &mut |description: &mut Description| {
            if let Some(text) = &mut description.detail {
                let nodes = mem::take(&mut text.content).into_iter();
                let mut nodes: Vec<_> = nodes.flat_map(split_at_complements).collect();
                nodes.retain(|n| !only_complements || matches!(n, TextNode::Complement(_)));
                text.content = nodes;
            }
        });
    }
    if matches!(phase, Phase::TimeContractRequest | Phase::TimeContractAward) {
        edit(document, &mut simplify_long_text);
    }
    if version < Version::V3_2 {
        if !only_complements {
            // A complement needs a text before and after it, even an empty one.
            edit(document, &mut |complement: &mut TextComplement| {
                complement.caption.get_or_insert_default();
                complement.tail.get_or_insert_default();
            });
        }
        // Cells cannot contain lists, so list items become paragraphs.
        edit(document, &mut |node: &mut TextNode| {
            if let TextNode::Cell(text) | TextNode::HeaderCell(text) = node {
                text.content = without_lists(mem::take(&mut text.content));
            }
        });
        edit(document, &mut put_lists_between_items);
        return;
    }
    edit(document, &mut put_lists_into_items);
    // A list needs at least one item.
    edit(document, &mut |text: &mut Text| {
        text.content.retain(|node| match node {
            TextNode::List(list) | TextNode::OrderedList(list) => !list.content.is_empty(),
            _ => true,
        });
    });
    // 3.1 does not record the kind of a unit price component.
    edit(document, &mut |label: &mut ComponentLabel| {
        label.kind.get_or_insert(ComponentKind::Unknown);
    });
    // Since 3.2 a free quantity is also marked as requested.
    edit(document, &mut |sub: &mut SubDescription| {
        if sub.quantity_to_be_determined == Some(YesNo::Yes) {
            sub.quantity_requested = Some(YesNo::Yes);
        }
    });
}

/// Rewrites a long text for a time contract, which has neither lists nor text
/// complements within a paragraph or outside of a text.
fn simplify_long_text(description: &mut Description) {
    let Some(detail) = &mut description.detail else {
        return;
    };
    for node in &mut detail.content {
        if let TextNode::Complement(_) = node {
            let content = vec![mem::replace(node, TextNode::LineBreak)];
            *node = TextNode::Text(Text {
                content,
                ..Text::default()
            });
        } else if let TextNode::Text(text) = node {
            let nodes = without_lists(mem::take(&mut text.content)).into_iter();
            text.content = nodes.flat_map(split_at_complements).collect();
        }
    }
}

/// Moves lists out of list items: before 3.2 a nested list follows the item.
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

/// Moves nested lists into the list item before them, as required since 3.2.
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

/// The text of a node that consists of nothing else.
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

/// A part of the content of a node that is being split.
#[expect(
    clippy::large_enum_variant,
    reason = "short-lived, and most parts are nodes too"
)]
enum Piece<T> {
    /// Stays in the node.
    Inside(T),
    /// Has to be placed outside the node.
    Outside(TextNode),
}

/// Splits a node at the parts that have to be outside of it. Each run of parts
/// in between goes into a copy of the node, made by `node`.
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

/// Splits a node at the text complements in it, which are placed between the
/// pieces.
fn split_at_complements(mut node: TextNode) -> Vec<TextNode> {
    if let TextNode::Table(table) = &mut node {
        let rows = mem::take(&mut table.rows).into_iter();
        // A row is not a node, so a `Division` stands in for it.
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

/// Replaces lists by one paragraph per list item.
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

/// The plain text of the nodes, with a space wherever a new line starts.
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
