//! Conversion to another version or phase.
//!
//! [`fit`] leaves out what the target does not allow. It reads the rules
//! from the annotations of the model and needs no change for a new field,
//! version or phase. The annotations do not cover content that the versions
//! express in different ways; [`simplify`] and [`adapt`] convert that.

use std::any::Any;
use std::collections::HashMap;
use std::{fmt, mem};

use Piece::{Inside, Outside};

use super::Loss;
use super::structure::{drop_references, ids};
use crate::Error;
use crate::calc::{Known, Number};
use crate::model::{
    AwardInfo, BillOfQuantities, CatalogueAssignment, Category, ComponentKind, ComponentLabel,
    Content, CostElement, CostEntry, Creation, Description, Document, Entry, Item, MarkedQuantity,
    MarkupKind, MasterAgreement, Phase, Span, SubDescription, Table, Text, TextComplement,
    TextNode, Totals, Version, YesNo, markup_or,
};
use crate::node::{Node, Slot, edit, find};
use crate::rules::{self, Cx, Holds, LinkKind, Member, holds};

impl Document {
    /// Converts the document to another version, phase or both. `None` keeps the
    /// current one. Giving the current phase removes everything it does not allow.
    ///
    /// Content that the target does not allow is left out and reported as a
    /// [`Loss`]. This is also how one phase becomes another: a tender (83) made
    /// from a cost estimate (82) has no prices.
    ///
    /// The file of a bid (84) contains the ordinal numbers, the quantities and the
    /// answers of the bidder, but not, for example, the short texts and which items are
    /// alternatives. The document keeps what has no place in the file, because its amounts
    /// depend on it. It is reported here, but only [`to_xml`](Self::to_xml) leaves it out.
    ///
    /// GAEB has special rules for these losses:
    ///
    /// - An entry that is marked as dropped (entfällt) is left out as a whole if the
    ///   target does not allow the mark, for example in a tender (items) or an invoice.
    ///   Otherwise it would count again. Only a bid (84) keeps it, because it has the
    ///   structure of the tender.
    /// - In an invoice (89 and 89B) made from another phase, a discount that is an amount
    ///   becomes a percentage of the total, with six decimals. A partial invoice then
    ///   contains only a part of the discount. An agreed lump sum stays. The quantities to
    ///   which a markup item applies are reduced to the part that is billed.
    /// - If the version or phase changes, the names and the certificate of the programs
    ///   in [`creation`](Self::creation) are left out, because they belong to the old
    ///   file. The date and time stay, and so do the names in a time contract, whose
    ///   schema requires them.
    ///
    /// Some content is only written differently in another version or phase. It is
    /// rewritten and not reported:
    ///
    /// - nested lists, lists in the long texts of a time contract, and text complements
    ///   within a paragraph
    /// - formatting that an older version lacks; the text stays
    /// - the bill of quantities, which is inside the cost determination in the phases
    ///   50 and 51. It is moved out of it only if it is the only one. It takes the
    ///   currency along and, out of the costs, the catalogues of the cost determination
    ///   that it uses.
    /// - the numbers of cost elements, which are full numbers in 50.2 and 51.2 and
    ///   parts of them in 50.1 and 51.1. A full number that does not start with the
    ///   number above it, such as 310 below 300, cannot be restored from the parts and
    ///   is reported.
    /// - hourly paid work and markups of a master agreement, which only the phases 50 to
    ///   52 and those of a time contract have. They become an [`Entry::Item`] with the
    ///   mark for hourly work and an [`Entry::MarkupItem`] with a list of items.
    /// - the markup of the bidder on the prices of a time contract, which becomes part of
    ///   the discount of each item: a markup of 20 % is a discount of -20 %
    /// - the reference of an individual order (86ZE) to the time contract: the
    ///   [`catalogue_number`](Description::catalogue_number) of each item becomes its
    ///   [full ordinal number](Item::full_number) in the converted bill, such as
    ///   `10.0020`. It stays empty if that contains letters or underscores, which the
    ///   reference cannot contain.
    ///
    /// # What the caller has to do
    ///
    /// Nothing is made up or shortened. If the target requires more, such as the bidder
    /// of a bid, or allows less, such as a shorter name, the caller has to change the
    /// document. The same applies to [`creation`](Self::creation), which says who wrote a
    /// file and when. An individual order, for example, needs the ordered quantities,
    /// which the time contract does not contain.
    ///
    /// The references to an entry that was left out disappear with it, as in
    /// [`remove_entry`](Self::remove_entry). Only a text that has it as its source keeps the
    /// reference.
    ///
    /// # Amounts
    ///
    /// Amounts are calculated from what the new document contains.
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
        let mut losses = Vec::new();
        if (version, phase) != (self.version, self.phase) {
            forget_program(&mut self.creation, phase, &mut losses);
        }
        let is_new_phase = self.phase != phase;
        let is_new_invoice = is_invoice(phase) && !is_invoice(self.phase);
        if is_new_invoice || !is_new_phase {
            // The user may have assigned to a field since the last calculation.
            self.calculate();
        }
        (self.version, self.phase) = (version, phase);
        move_bill(self);
        if is_new_invoice && let Some(bill) = &mut self.bill_of_quantities {
            let path = Path::Field(&Path::Document, "bill_of_quantities");
            discounts_to_percent(bill, &path, &mut losses);
            bill_marked_quantities(bill);
        }
        if is_new_phase && phase == Phase::TimeContractOrder {
            refer_to_contract(self);
        }
        if let (Some(numbers), Some(costs)) = (CostNumbers::of(phase), &mut self.cost_determination)
        {
            numbers.apply(&mut costs.content, "");
        }
        // First, because these markups do not apply to hourly work.
        if !is_time_contract(phase) {
            edit(self, &mut |bill: &mut BillOfQuantities| {
                markups_to_discounts(&mut bill.content, Ok(None));
            });
        }
        if !has_master_agreements(&cx) {
            edit(self, &mut replace_agreement_item);
        }
        simplify(self);
        let count = |document: &Self| Some(document.bill_of_quantities.as_ref()?.sums().len());
        let (before, ids_before) = (count(self), ids(self));
        fit(self, &Path::Document, &cx, &mut losses);
        drop_references(self, &ids_before);
        adapt(self);
        if phase == Phase::Bid {
            // The recipient does not know these markups, so no later price may include them.
            edit(self, &mut |it: &mut Category| it.markup = None);
            edit(self, &mut |it: &mut Item| it.markup = None);
        }
        if is_new_phase || count(self) != before {
            self.recalculate();
        } else {
            self.complete();
        }
        Ok(losses)
    }
}

/// Leaves out the parts of `node`, which is at `path`, that the version and phase
/// do not allow, and adds them to `losses`. Returns false if it lost a part
/// without which it makes no sense.
///
/// A bid (84) keeps what has no place in its file, because its amounts depend on it. The
/// writer leaves it out.
fn fit(node: &mut dyn Node, path: &Path<'_>, cx: &Cx<'_>, losses: &mut Vec<Loss>) -> bool {
    let is_choice = node.variant().is_some();
    let mut fields: Vec<_> = (node.parts_mut().into_iter())
        .map(|(member, slot)| Field {
            path: path.of_member(member, is_choice),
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
        let (mut is_kept, mut is_refused, mut is_misplaced) = (false, false, false);
        (field.slot).retain(&mut |number, value| {
            let path = path.of_value(member, number);
            if free == 0 {
                losses.push(path.lost(None));
                return false;
            }
            let inner = place(member, value, cx);
            // A value that always exists cannot be left out; only its parts can.
            if !inner.has_place && !matches!(member.holds, Holds::Always | Holds::Variant) {
                losses.push(path.lost(None));
                is_misplaced = true;
                return cx.phase == Phase::Bid.code();
            }
            let fits = keep(member, value, &path, &inner, cx, losses);
            free -= usize::from(fits);
            is_kept |= fits;
            is_refused |= !fits;
            fits
        });
        // The value of a variant cannot be removed here, only the whole choice.
        let is_variant = member.holds == Holds::Variant;
        let is_left_out = !field.is_present() || is_misplaced && !is_kept;
        field.is_lost = was_present && (is_left_out || is_variant && is_refused);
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

/// The context of a value of the field or variant `member`, which says whether it has a
/// place in the version and phase.
fn place(member: &Member, value: &dyn Node, cx: &Cx<'_>) -> Cx<'static> {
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
    inner
}

/// Fits a value of the field or variant `member`, whose context is `inner`. Returns false
/// if the value has to be left out.
fn keep(
    member: &Member,
    value: &mut dyn Node,
    path: &Path<'_>,
    inner: &Cx<'_>,
    cx: &Cx<'_>,
    losses: &mut Vec<Loss>,
) -> bool {
    let suits = |value: &dyn Node| {
        holds(value.allowed(), inner) && (value.text()).is_none_or(|text| member.lists(text, cx))
    };
    if !suits(value) {
        let is_replaced = value.substitute() && suits(value);
        let text = value.text().filter(|_| is_replaced);
        losses.push(path.lost(text.map(str::to_owned)));
        return is_replaced;
    }
    let before = losses.len();
    let was_dropped = is_dropped(value);
    let mut is_whole = fit(value, path, inner, losses);
    // Without its mark, a dropped entry would count again. Only a bid keeps it,
    // because a bid has the entries of the tender.
    is_whole &= !was_dropped || is_dropped(value) || cx.phase == Phase::Bid.code();
    if !is_whole {
        // The loss of a variant is that of the choice, which has the same path.
        if member.holds != Holds::Variant {
            losses.truncate(before);
            losses.push(path.lost(None));
        }
        return false;
    }
    // Without an element of its own, a struct only exists with content.
    let is_struct = value.text().is_none() && value.variant().is_none();
    let is_nothing = matches!(member.holds, Holds::One | Holds::Many)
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
    /// The path of a field, or of the variant of a choice. Variants do not appear in
    /// paths.
    fn of_member(&self, member: &Member, is_choice: bool) -> Path<'_> {
        if is_choice {
            *self
        } else {
            Path::Field(self, member.name)
        }
    }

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
    /// consists of the parts of all levels, separated by dots. A full number that
    /// does not follow from the parts is kept, so that the conversion reports the
    /// loss.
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
                let own = full.as_deref();
                let rest = own.and_then(|own| match above {
                    "" => Some(own),
                    _ => own.strip_prefix(above)?.strip_prefix('.'),
                });
                let is_whole = rest.is_some();
                *part = rest.or(own).map(str::to_owned);
                if is_whole {
                    *full = None;
                }
            }
            Self::Part if *full == calculated => *full = None,
            Self::Part => {}
        }
        number.unwrap_or_else(|| above.to_owned())
    }
}

/// Moves the bill of quantities to where the phase has it: into the cost
/// determination or out of it. The bill takes along what it needs and does not
/// contain: its currency and, out of the costs, the catalogues it uses.
fn move_bill(document: &mut Document) {
    let has_costs = CostNumbers::of(document.phase).is_some();
    if has_costs && let Some(bill) = document.bill_of_quantities.take() {
        let costs = document.cost_determination.get_or_insert_default();
        costs.bills_of_quantities.push(bill);
        if costs.currency.is_none()
            && let Some(award) = &mut document.award
        {
            costs.currency = award.currency.take();
        }
        document.award.take_if(|it| *it == AwardInfo::default());
    } else if !has_costs
        && document.bill_of_quantities.is_none()
        && let Some(costs) = &mut document.cost_determination
        && costs.bills_of_quantities.len() == 1
        && let Some(mut bill) = costs.bills_of_quantities.pop()
    {
        if let Some(currency) = &costs.currency {
            let award = document.award.get_or_insert_default();
            award.currency.get_or_insert_with(|| currency.clone());
        }
        let assignments = find::<CatalogueAssignment>(&bill).into_iter();
        let used: Vec<_> = assignments.map(|it| it.catalogue_id.clone()).collect();
        let own: Vec<_> = bill.catalogues.iter().map(|it| it.id.clone()).collect();
        let is_needed = |id| used.contains(id) && !own.contains(id);
        let catalogues = costs.catalogues.iter().filter(|it| is_needed(&it.id));
        bill.catalogues.extend(catalogues.cloned());
        document.bill_of_quantities = Some(bill);
    }
}

/// Leaves out what another program says about itself. What the schema requires stays:
/// the date and, in a time contract, the names of the programs.
fn forget_program(creation: &mut Creation, phase: Phase, losses: &mut Vec<Loss>) {
    let programs = [
        ("software", &mut creation.software),
        ("converter", &mut creation.converter),
    ];
    let optional = (programs.into_iter().filter(|_| !is_time_contract(phase)))
        .chain([("certificate", &mut creation.certificate)]);
    let path = Path::Field(&Path::Document, "creation");
    for (name, value) in optional {
        if value.take().is_some() {
            losses.push(Path::Field(&path, name).lost(None));
        }
    }
}

fn is_time_contract(phase: Phase) -> bool {
    phase.code().contains('Z')
}

fn is_invoice(phase: Phase) -> bool {
    matches!(phase, Phase::Invoice | Phase::InvoiceSupplement)
}

/// Whether the node is an entry of a bill that is marked as dropped (entfällt).
fn is_dropped(node: &dyn Node) -> bool {
    let node: &dyn Any = node;
    let mark = match node.downcast_ref() {
        Some(Entry::Category(it)) => &it.not_applicable,
        Some(Entry::Item(it) | Entry::Hourly(it)) => &it.flags.not_applicable,
        Some(Entry::MarkupItem(it) | Entry::ClientMarkup(it) | Entry::ContractorMarkup(it)) => {
            &it.flags.not_applicable
        }
        _ => return false,
    };
    *mark == Some(YesNo::Yes)
}

/// Replaces the discounts that are amounts by percentages of the totals, as GAEB
/// requires for an invoice: an invoice for a part of the work gets only a part of the
/// discount. Adds them to `losses`.
fn discounts_to_percent(node: &mut dyn Node, path: &Path<'_>, losses: &mut Vec<Loss>) {
    // Such an entry is left out as a whole.
    if is_dropped(node) {
        return;
    }
    let is_choice = node.variant().is_some();
    for (member, slot) in node.parts_mut() {
        let path = path.of_member(member, is_choice);
        slot.retain(&mut |number, value| {
            discounts_to_percent(value, &path.of_value(member, number), losses);
            true
        });
    }
    let node: &mut dyn Any = node;
    if let Some(totals) = node.downcast_mut::<Totals>()
        && let Some(percent) = totals.discount_amount_in_percent()
    {
        let replacement = format!("{percent} %");
        losses.push(Path::Field(path, "discount_amount").lost(Some(replacement)));
        totals.discount_amount = None;
        totals.discount_percent = Some(percent);
    }
}

/// Reduces the quantities to which a markup item applies as far as the items are billed,
/// because an invoice contains a markup only in proportion. The whole quantity of an item
/// is left out, which means that the billed one counts.
fn bill_marked_quantities(bill: &mut BillOfQuantities) {
    let parse = |text: Option<&String>| Number::parse(text?).ok();
    let items = find::<Item>(bill).into_iter().filter_map(|it| {
        let billed = parse(it.billed_quantity.as_ref());
        Some((it.id.clone()?, (parse(it.quantity.as_ref())?, billed)))
    });
    let items: HashMap<_, _> = items.collect();
    edit(bill, &mut |it: &mut MarkedQuantity| {
        let item = it.item.as_ref().and_then(|id| items.get(id.trim_ascii()));
        let (Some(part), Some((ordered, billed))) = (parse(it.quantity.as_ref()), item) else {
            return;
        };
        if part == *ordered {
            it.quantity = None;
        } else if let Some(Ok(part)) = billed.map(|billed| part.scaled(billed, *ordered)) {
            it.quantity = Some(part.to_string());
        }
    });
}

/// Makes the markups of a time contract part of the discounts of the items. They do not
/// apply to other entries. An item without a price keeps the markup, so that the
/// conversion reports the loss. `above` is the markup of the category.
fn markups_to_discounts(content: &mut Content, above: Known<Option<Number>>) {
    for entry in content.entries_mut() {
        match entry {
            Entry::Category(it) => {
                let markup = markup_or(it.markup.as_ref(), above);
                if markup.is_ok() {
                    it.markup = None;
                }
                if let Some(content) = &mut it.content {
                    markups_to_discounts(content, markup);
                }
            }
            Entry::Item(it) => {
                let Ok(markup) = markup_or(it.markup.as_ref(), above) else {
                    continue;
                };
                it.markup = markup.and_then(|markup| {
                    let price = it.price.as_mut();
                    match price.and_then(|it| Some((it.discount_with_markup(markup)?, it))) {
                        Some((discount, price)) => {
                            price.discount_percent = Some(discount);
                            None
                        }
                        None => Some(markup.to_string()),
                    }
                });
            }
            _ => {}
        }
    }
}

fn has_master_agreements(cx: &Cx<'_>) -> bool {
    let cx = Cx {
        within: "Items",
        ..*cx
    };
    let variant = Entry::Hourly(Item::default()).variant();
    variant.is_some_and(|it| it.cx(&cx).has_place)
}

/// Turns hourly paid work and markups of a master agreement into the items that all
/// phases have. Material has no counterpart, because its total is only predicted.
fn replace_agreement_item(entry: &mut Entry) {
    match entry {
        Entry::Hourly(it) => {
            it.flags.hourly = Some(YesNo::Yes);
            *entry = Entry::Item(mem::take(it));
        }
        Entry::ClientMarkup(it) | Entry::ContractorMarkup(it) => {
            it.kind = Some(MarkupKind::Listed);
            // Without a quantity here, that of the item counts.
            let marked = mem::take(&mut it.items)
                .into_iter()
                .map(|id| MarkedQuantity {
                    item: Some(id),
                    quantity: None,
                });
            it.marked_quantities.extend(marked);
            *entry = Entry::MarkupItem(mem::take(it));
        }
        _ => {}
    }
}

/// Gives the items their full numbers as references to the time contract, as far as
/// a reference can contain them.
fn refer_to_contract(document: &mut Document) {
    // The numbers can be out of date.
    document.calculate();
    let Some(bill) = &mut document.bill_of_quantities else {
        return;
    };
    edit(bill, &mut |entry: &mut Entry| {
        let (full_number, description) = match entry {
            Entry::Item(it) | Entry::Hourly(it) => (&it.full_number, &mut it.description),
            Entry::Material(it) => (&it.full_number, &mut it.description),
            Entry::ClientMarkup(it) | Entry::ContractorMarkup(it) => {
                (&it.full_number, &mut it.description)
            }
            // An individual order has no items of the other kinds.
            _ => return,
        };
        let is_allowed = |number: &String| number.bytes().all(|c| c.is_ascii_digit() || c == b'.');
        let reference = (**full_number).clone().filter(is_allowed);
        if reference.is_some() || description.is_some() {
            description.get_or_insert_default().catalogue_number = reference;
        }
    });
}

/// Simplifies content that would otherwise be left out in versions before 3.2.
fn simplify(document: &mut Document) {
    if document.version >= Version::V3_2 {
        return;
    }
    // Before 3.2 the name of a master agreement is plain text.
    edit(document, &mut |agreement: &mut MasterAgreement| {
        if let Some(name) = &mut agreement.name {
            let text = match &name.content[..] {
                [TextNode::Span(span)] => span.text.clone(),
                _ => name.to_string().replace('\n', " ").trim_ascii().to_owned(),
            };
            let span = (!text.is_empty()).then(|| {
                TextNode::Span(Span {
                    text,
                    ..Span::default()
                })
            });
            *name = Text {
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
