//! Defines which quantities and amounts of a document are calculated from what, by
//! the rules of GAEB. The arithmetic is in [`crate::calc`], and the rules for
//! quantity takeoffs are in [`crate::takeoff`].

use std::collections::HashMap;

use super::{
    Alternative, AlternativeAward, AlternativeBidStatus, Approval, BillOfQuantities, Category,
    ChangeOrderMark, Content, CostApproach, CostDetermination, CostElement, CostEntry,
    CostReference, CostSection, Document, DocumentKind, Entry, Item, ItemFlags, MarkupItem,
    MarkupKind, Property, Provisional, QuantityDetermination, Reference, Totals, VatPart, YesNo,
};
use crate::calc::{Amount, Computed, Figure, Known, Number, Parts, Tax, Unknown, number};
use crate::node::{self, Slot};
use crate::takeoff;

impl Document {
    /// Calculates all quantities and amounts:
    ///
    /// - The quantity of a [`QuantityDetermination`] is the sum of its lines, by
    ///   the rules REB 23.003 (edition 2009) and rounded to three decimals. It stays
    ///   as it is only if there are no lines to calculate it from. It does not
    ///   change the quantity of the item.
    /// - An item is its quantity (or else its billed quantity) times the unit price,
    ///   less the discount. A lump sum without a quantity counts once. In an invoice only
    ///   the billed quantity counts, and an item without it has no total.
    /// - The markup or markdown of a bid on a time contract changes the total of an
    ///   item after its discount. It is that of the item, or else of the nearest
    ///   category that has one other than zero. It does not apply to hourly paid work,
    ///   material and markup items.
    /// - A markup item is a percentage of the items it applies to, less the
    ///   discount.
    /// - Categories, lot groups and the bill are the sums of their content,
    ///   less their discounts.
    /// - VAT is a percentage of the net total of each rate. A discount on a sum
    ///   lowers the net totals of all rates in proportion; the largest one gets what
    ///   rounding leaves over.
    /// - A cost type is the sum of its cost approaches, each times the quantity
    ///   of its item. The cost per unit of a cost approach is its value times the
    ///   output, divided by its quantity.
    /// - The value of a [`Property`] is the result of its formula. It stays as it is
    ///   if there is no formula that can be calculated.
    /// - A [`CostElement`] is its quantity times the unit price, or else the sum of
    ///   the elements in it, plus the markup. Its total stays as it is only if there
    ///   is nothing to calculate it from.
    /// - Sections and the cost determination are the sums of their content, by
    ///   the same rules as the bill.
    ///
    /// Every amount is rounded to the cent, with half a cent rounded away from
    /// zero (commercial rounding). VAT is rounded once per rate and not per
    /// item.
    ///
    /// Alternatives and provisional items without total count only if they are
    /// awarded. A base does not count if one of its alternatives is awarded, for items
    /// in the same category and for categories on the same level. Dropped entries never
    /// count. In an order and its confirmation, entries of a change order count
    /// only if it is approved. Before that, they count unless it is withdrawn, rejected or
    /// the contractor objects to the rejection. In an invoice everything that is billed
    /// counts, because it contains only work that was done.
    ///
    /// The predicted quantities and totals of a master agreement do not count.
    ///
    /// It also fills in the full number of every category and item, such as
    /// [`Item::full_number`]. Levels without a number are left out of it.
    ///
    /// Any result is `None` if something it depends on is not a number or does
    /// not follow the rules, or if it has more digits than GAEB allows.
    ///
    /// [`from_xml`](Self::from_xml), [`to_xml`](Self::to_xml) and every method that
    /// changes the document do this too. Call it only to see the new results after you
    /// assigned to a field directly.
    ///
    /// # Bids that were read from a file
    ///
    /// The file of a bid does not mark the items that do not count, such as
    /// alternatives, but they have only a unit price in it and no total. So
    /// [`from_xml`](Self::from_xml) makes them provisional items without total.
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_gaeb::Document;
    ///
    /// fn total_with_discount(document: &mut Document) -> Option<String> {
    ///     let bill = document.bill_of_quantities.as_mut()?;
    ///     bill.totals.discount_percent = Some("2".to_owned());
    ///     document.calculate();
    ///     let bill = document.bill_of_quantities.as_ref()?;
    ///     bill.totals.total_net.map(|amount| amount.to_string())
    /// }
    /// ```
    pub fn calculate(&mut self) {
        // Only a bid has sums without what they are calculated from.
        let forget = self.kind != DocumentKind::Bid;
        let mut takeoffs = Vec::new();
        // All in one walk, because it takes most of the time.
        let mut clear = |slot: &mut dyn Slot| {
            if forget {
                slot.forget();
            }
        };
        node::walk(self, &mut clear, &mut |value| {
            if let Some(it) = value.downcast_mut::<QuantityDetermination>() {
                let lines = it.lines.iter().filter_map(|line| line.takeoff.clone());
                takeoffs.push(lines.collect::<Vec<_>>());
            } else if let Some(it) = value.downcast_mut::<CostApproach>() {
                it.calculate();
            } else if let Some(it) = value.downcast_mut::<Property>() {
                it.calculate();
            } else if let Some(it) = value.downcast_mut::<BillOfQuantities>() {
                it.content.number(None);
            } else if let Some(it) = value.downcast_mut::<MarkupItem>()
                && forget
            {
                it.marked_total.set(Some(Amount::ZERO));
            }
        });
        if !takeoffs.is_empty() {
            self.determine_quantities(&takeoffs);
        }
        if let Some(bill) = &mut self.bill_of_quantities {
            bill.calculate(match self.kind {
                kind if kind.is_invoice() => Counting::All,
                kind if kind.is_order() => Counting::Ordered,
                _ => Counting::Awarded,
            });
        }
        if let Some(costs) = &mut self.cost_determination {
            costs.calculate();
        }
    }

    /// Derives from the stated totals what a file lacks to calculate them: the quantity of
    /// an item, and in a bid which items do not count.
    pub(crate) fn derive_from_totals(&mut self) {
        // They have no place for the quantity. Only a call order has one, but no
        // prices.
        if self.kind.is_invoice() || self.kind.is_time_contract() {
            return;
        }
        node::edit(self, &mut |bill: &mut BillOfQuantities| {
            node::edit(bill, &mut Item::derive_quantity);
        });
        if let (DocumentKind::Bid, Some(bill)) = (self.kind, &mut self.bill_of_quantities) {
            node::edit(bill, &mut Item::derive_mark);
            node::edit(bill, &mut MarkupItem::derive_mark);
        }
    }

    /// Compares the results with what the file states, before anything else changes.
    pub(crate) fn compare_with_file(&mut self) {
        self.each_result(|slot| slot.compare());
    }

    /// Forgets what the file states, because this document is no longer that of the file.
    pub(crate) fn forget_file(&mut self) {
        self.each_result(|slot| slot.forget_file());
    }

    fn each_result(&mut self, act: fn(&mut dyn Slot)) {
        node::walk(self, &mut |slot| act(slot), &mut |value| {
            if let Some(it) = value.downcast_mut::<Figure>() {
                act(&mut it.0);
            }
        });
    }

    /// Calculates the quantities from the takeoff rows of each [`QuantityDetermination`],
    /// in the order of [`node::edit`].
    fn determine_quantities(&mut self, takeoffs: &[Vec<String>]) {
        let mut quantities = takeoff::quantities(takeoffs).into_iter();
        node::edit(self, &mut |it: &mut QuantityDetermination| {
            if let Some(calculated) = quantities.next().flatten() {
                let quantity = calculated.ok().map(|quantity| quantity.to_string());
                Figure::put(&mut it.quantity, quantity);
            }
        });
    }
}

impl QuantityDetermination {
    /// Whether the quantity follows from the lines.
    pub(crate) fn is_calculated(&self) -> bool {
        let rows = self.lines.iter().filter_map(|line| line.takeoff.clone());
        takeoff::quantities(&[rows.collect()]) != [None]
    }
}

impl CostApproach {
    fn calculate(&mut self) {
        let cost = || {
            let value = number(self.value.as_ref())?.ok_or(Unknown)?;
            let output = number(self.output.as_ref())?.unwrap_or(Number::ONE);
            value.scaled(output, number(self.quantity.as_ref())?.ok_or(Unknown)?)
        };
        self.cost_per_unit
            .set(cost().ok().map(|cost| cost.to_string()));
    }
}

impl Property {
    fn calculate(&mut self) {
        let formula = self.formula.as_deref().map(takeoff::expression);
        if let Some(Ok(value)) = formula {
            Figure::put(&mut self.value, Some(value.to_string()));
        }
    }
}

/// The VAT rate, if there is one.
type Rate = Known<Option<Number>>;

fn amount(text: Option<&String>) -> Known<Option<Amount>> {
    number(text)?.map(Number::amount).transpose()
}

/// A key or number, without the white space around it.
fn key(text: Option<&String>) -> &str {
    text.map_or("", |text| text.trim_ascii())
}

/// The VAT rate of an entry: its own, or else the one from above.
fn rate_or(own: Option<&String>, above: Rate) -> Rate {
    if own.is_some() { number(own) } else { above }
}

/// The markup of an item or category: its own, or else the one from above. A zero
/// is none, because a markup is given on one level only and the bid has to
/// contain a value for every item.
pub(crate) fn markup_or(
    own: Option<&String>,
    above: Known<Option<Number>>,
) -> Known<Option<Number>> {
    match number(own) {
        Ok(None | Some(Number::ZERO)) => above,
        given => given,
    }
}

/// A value for each unit price component.
type Components<T> = [Option<T>; 6];

/// A sum, split by VAT rate and by unit price component.
#[derive(Clone, Default)]
struct Sums {
    parts: Parts,
    /// The share of each unit price component. An unknown one does not make the
    /// total unknown.
    components: Components<Known<Amount>>,
}

impl Sums {
    fn of(rate: Option<Number>, amount: Amount) -> Self {
        Self {
            parts: Parts::of(rate, amount),
            ..Self::default()
        }
    }

    /// A sum that stays because the document does not say what it is calculated from.
    fn stated(total: Option<Amount>, rate: Rate) -> Known<Self> {
        Ok(Self::of(rate?, total.ok_or(Unknown)?))
    }

    fn add(&mut self, other: &Self) -> Known<()> {
        self.parts.add(&other.parts)?;
        for (sum, component) in self.components.iter_mut().zip(other.components) {
            if let Some(component) = component {
                let own = sum.unwrap_or(Ok(Amount::ZERO));
                *sum = Some(own.and_then(|own| own.plus(component?)));
            }
        }
        Ok(())
    }
}

/// Adds to a sum. One unknown summand makes the whole sum unknown.
fn add(sum: &mut Known<Sums>, other: &Known<Sums>) {
    let added = match (sum.as_mut(), other) {
        (Ok(sum), Ok(other)) => sum.add(other),
        _ => Err(Unknown),
    };
    if added.is_err() {
        *sum = Err(Unknown);
    }
}

/// Which entries count.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Counting {
    /// Those that are billed.
    All,
    /// Those that are awarded, or need no award.
    Awarded,
    /// Of these, only what the client has ordered.
    Ordered,
    Nothing,
}

/// The numbers of the groups in which an alternative is awarded.
type Groups = Vec<Number>;

/// What an entry inherits from above it.
#[derive(Clone, Copy)]
struct Above<'a> {
    rate: Rate,
    /// Markup of a time contract on the prices of the items, in percent.
    markup: Known<Option<Number>>,
    counting: Counting,
    /// How far the client has agreed to the change order.
    approval: Approval,
    /// The groups of the entries, and then of each level of categories below them.
    awarded: &'a [Groups],
}

impl Above<'_> {
    /// For an entry on its own.
    const NOTHING: Self = Self {
        rate: Ok(None),
        markup: Ok(None),
        counting: Counting::Awarded,
        approval: Approval::Given,
        awarded: &[],
    };

    /// For entries with the groups `items`, which are `None` for categories.
    fn among<'b>(&'b self, items: Option<&'b Groups>) -> Above<'b> {
        Above {
            awarded: items.map_or(self.awarded, std::slice::from_ref),
            ..*self
        }
    }

    /// What applies to an entry, and to everything in a category.
    fn of(self, entry: &Entry) -> Self {
        let own = Self {
            counting: if self.is_agreed(entry) && self.counts(entry) {
                self.counting
            } else {
                Counting::Nothing
            },
            approval: self.approval(entry),
            ..self
        };
        match entry {
            Entry::Category(it) => Self {
                rate: rate_or(it.totals.vat_percent.as_ref(), self.rate),
                markup: markup_or(it.markup.as_ref(), self.markup),
                awarded: self.awarded.get(1..).unwrap_or_default(),
                ..own
            },
            // The markup does not apply to hourly paid work.
            Entry::Hourly(_) => Self {
                markup: Ok(None),
                ..own
            },
            _ => own,
        }
    }

    /// The status of an entry takes precedence over that of its category.
    fn approval(&self, entry: &Entry) -> Approval {
        let own = entry.change_order().and_then(ChangeOrderMark::approval);
        own.unwrap_or(self.approval)
    }

    /// Whether the change order of the entry counts, or in a category that of one in it.
    fn is_agreed(&self, entry: &Entry) -> bool {
        let approval = self.approval(entry);
        let is_agreed = match self.counting {
            Counting::Ordered => approval == Approval::Given,
            Counting::Awarded => approval != Approval::Refused,
            Counting::All | Counting::Nothing => true,
        };
        match entry {
            Entry::Category(it) if !is_agreed => {
                let below = Self { approval, ..*self };
                let mut entries = it.content.iter().flat_map(Content::entries);
                entries.any(|it| !it.is_dropped() && !it.is_text() && below.is_agreed(it))
            }
            _ => is_agreed,
        }
    }

    fn counts(&self, entry: &Entry) -> bool {
        if self.counting == Counting::All {
            // Only an item can lack a billed quantity.
            let is_billed = |it: &Item| it.billed_quantity.is_some();
            return !matches!(entry, Entry::Item(it) | Entry::Hourly(it) if !is_billed(it));
        }
        let (alternative, status, is_optional) = match entry {
            Entry::Category(it) => (&it.alternative, &it.alternative_bid_status, false),
            Entry::Item(it) | Entry::Hourly(it) => (
                &it.alternative,
                &it.alternative_bid_status,
                it.flags.is_optional(),
            ),
            Entry::MarkupItem(it) | Entry::ClientMarkup(it) | Entry::ContractorMarkup(it) => (
                &it.alternative,
                &it.alternative_bid_status,
                it.flags.is_optional(),
            ),
            // They have no amounts.
            Entry::Material(_) | Entry::Remark(_) | Entry::PerformanceDescription(_) => {
                return true;
            }
        };
        !entry.is_dropped()
            && !is_optional
            && *status != Some(AlternativeBidStatus::NotApplicable)
            && !alternative.as_ref().is_some_and(|it| self.is_replaced(it))
    }

    /// Whether an entry does not count because it is an alternative that was not
    /// awarded, or a base that was replaced by one.
    fn is_replaced(&self, it: &Alternative) -> bool {
        match it.awarded {
            Some(AlternativeAward::BaseRejected) => true,
            Some(AlternativeAward::AlternativeAwarded) => false,
            _ => {
                let awarded = self.awarded.first().zip(it.group());
                !it.is_base() || awarded.is_some_and(|(groups, own)| groups.contains(&own))
            }
        }
    }
}

impl ItemFlags {
    /// Whether the item is provisional without total and not awarded.
    fn is_optional(&self) -> bool {
        self.provisional == Some(Provisional::WithoutTotal)
            && self.provisional_awarded != Some(YesNo::Yes)
    }
}

impl Alternative {
    fn is_base(&self) -> bool {
        !matches!(number(self.number.as_ref()), Ok(Some(serial)) if serial != Number::ZERO)
    }

    fn group(&self) -> Option<Number> {
        number(self.group.as_ref()).ok()?
    }

    /// The group, if this is an alternative that is awarded.
    fn awarded_group(&self) -> Option<Number> {
        let is_awarded = self.awarded == Some(AlternativeAward::AlternativeAwarded);
        self.group().filter(|_| is_awarded && !self.is_base())
    }
}

impl Content {
    /// The groups of the items, which are only linked within their category.
    fn awarded_items(&self) -> Option<Groups> {
        let Self::Items(entries) = self else {
            return None;
        };
        let group = |entry: &Entry| match entry {
            Entry::Item(it) => it.alternative.as_ref()?.awarded_group(),
            Entry::MarkupItem(it) => it.alternative.as_ref()?.awarded_group(),
            _ => None,
        };
        Some(entries.iter().filter_map(group).collect())
    }

    /// Adds the groups of the categories, which are linked across a whole level.
    fn add_awarded(&self, depth: usize, levels: &mut Vec<Groups>) {
        for entry in self.entries() {
            if let Entry::Category(it) = entry {
                if levels.len() == depth {
                    levels.push(Groups::new());
                }
                levels[depth].extend(
                    it.alternative
                        .as_deref()
                        .and_then(Alternative::awarded_group),
                );
                if let Some(content) = &it.content {
                    content.add_awarded(depth + 1, levels);
                }
            }
        }
    }

    /// Fills in the full numbers. `above` is the one of the category.
    fn number(&mut self, above: Option<&str>) {
        for entry in self.entries_mut() {
            if let Some(own) = entry.numbering() {
                let part = |text| Some(key(text)).filter(|part| !part.is_empty());
                let index = own.index.and_then(|index| part(index.as_ref()));
                let full = part(own.number.as_ref()).map(|number| {
                    let parts = [above, Some(number), index];
                    parts.into_iter().flatten().collect::<Vec<_>>().join(".")
                });
                own.full_number.set(full);
            }
            if let Entry::Category(it) = entry
                && let Some(content) = &mut it.content
            {
                content.number(it.full_number.as_deref().or(above));
            }
        }
    }
}

/// The inputs for the total of an item.
struct Priced {
    quantity: Option<Number>,
    unit: Option<Number>,
    components: Components<Known<Number>>,
    /// The discount in percent.
    discount: Option<Number>,
    /// The markup of a time contract in percent.
    markup: Option<Number>,
    rate: Option<Number>,
}

impl Priced {
    fn of(it: &Item, above: Above<'_>) -> Known<Self> {
        let is_lump_sum = it.flags.lump_sum == Some(YesNo::Yes);
        let (ordered, billed) = (it.quantity.as_ref(), it.billed_quantity.as_ref());
        let quantity = number(match above.counting {
            Counting::All => billed,
            _ => ordered.or(billed),
        })?;
        let price = it.price.as_ref();
        let component = |i: usize| number(price?.components[i].as_ref()).transpose();
        Ok(Self {
            // A lump sum needs no quantity.
            quantity: quantity.or(is_lump_sum.then_some(Number::ONE)),
            unit: number(price.and_then(|it| it.unit.as_ref()))?,
            components: std::array::from_fn(component),
            discount: number(price.and_then(|it| it.discount_percent.as_ref()))?,
            markup: markup_or(it.markup.as_ref(), above.markup)?,
            rate: rate_or(it.vat_percent.as_ref(), above.rate)?,
        })
    }

    /// The total for `quantity`, or for the quantity of the item if that is
    /// `None`. There is no total without a quantity and a price.
    fn total(&self, quantity: Option<Number>) -> Known<Option<Sums>> {
        let (Some(quantity), Some(unit)) = (quantity.or(self.quantity), self.unit) else {
            return Ok(None);
        };
        let total = |price| {
            let total = quantity.times(price)?.less_percent(self.discount)?;
            total.plus_percent(self.markup)
        };
        Ok(Some(Sums {
            parts: Parts::of(self.rate, total(unit)?),
            components: self.components.map(|price| Some(price?.and_then(total))),
        }))
    }
}

/// The items that count, by their identifiers.
type Items = HashMap<String, Known<Priced>>;

/// Finds the item that a reference means.
fn referenced<'a>(items: &'a Items, id: Option<&String>) -> Known<Option<&'a Priced>> {
    match id.and_then(|id| items.get(id.trim_ascii())) {
        Some(Ok(priced)) => Ok(Some(priced)),
        Some(Err(unknown)) => Err(*unknown),
        None => Ok(None),
    }
}

/// What is needed for the entries of a bill that refer to others.
#[derive(Default)]
struct Index {
    items: Items,
    categories: HashMap<String, Known<Sums>>,
    /// The costs of the items by the keys of the cost types.
    costs: HashMap<String, Known<Amount>>,
}

impl BillOfQuantities {
    fn calculate(&mut self, counting: Counting) -> Index {
        let mut awarded = Vec::new();
        self.content.add_awarded(0, &mut awarded);
        let approval = self
            .change_order
            .as_ref()
            .and_then(ChangeOrderMark::approval);
        let above = Above {
            rate: number(self.totals.vat_percent.as_ref()),
            markup: Ok(None),
            counting,
            approval: approval.unwrap_or(Approval::Given),
            awarded: &awarded,
        };
        let mut index = Index::default();
        index.add_items(&self.content, above);
        let sums = index.content(&mut self.content, above);
        self.totals.calculate(sums, above.rate).ok();
        for group in &mut self.lot_groups {
            let rate = rate_or(group.totals.vat_percent.as_ref(), above.rate);
            let sums = match group.lots.as_slice() {
                [] => Sums::stated(group.totals.total.or(Some(Amount::ZERO)), rate),
                lots => index.lots(lots),
            };
            group.totals.calculate(sums, rate).ok();
        }
        for kind in &mut self.cost_types {
            let costs = index.costs.get(key(kind.key.as_ref())).copied();
            kind.total.set(costs.and_then(Result::ok));
        }
        index
    }
}

impl Index {
    fn add_items(&mut self, content: &Content, above: Above<'_>) {
        let awarded = content.awarded_items();
        let above = above.among(awarded.as_ref());
        for entry in content.entries() {
            let above = above.of(entry);
            match entry {
                Entry::Category(it) => {
                    if let Some(content) = &it.content {
                        self.add_items(content, above);
                    }
                }
                Entry::Item(it) | Entry::Hourly(it) => self.add_item(it, above),
                _ => {}
            }
        }
    }

    fn add_item(&mut self, it: &Item, above: Above<'_>) {
        if above.counting == Counting::Nothing {
            return;
        }
        let priced = Priced::of(it, above);
        for approach in &it.cost_approaches {
            let cost = || {
                let quantity = priced.as_ref().map_err(|unknown| *unknown)?.quantity;
                let value = number(approach.value.as_ref())?;
                (quantity.zip(value)).map_or(Ok(Amount::ZERO), |(q, value)| q.times(value))
            };
            let sum = (self.costs)
                .entry(key(approach.cost_type.as_ref()).to_owned())
                .or_insert(Ok(Amount::ZERO));
            *sum = sum.and_then(|sum| sum.plus(cost()?));
        }
        self.items.extend(it.id.clone().map(|id| (id, priced)));
    }

    /// Calculates the entries and returns their sum.
    fn content(&mut self, content: &mut Content, above: Above<'_>) -> Known<Sums> {
        let mut sum = Ok(Sums::default());
        let mut marks = Marks::default();
        let awarded = content.awarded_items();
        let above = above.among(awarded.as_ref());
        for entry in content.entries_mut() {
            let above = above.of(entry);
            match entry {
                Entry::Category(it) => {
                    let sums = self.category(it, above);
                    if above.counting != Counting::Nothing {
                        add(&mut sum, &sums);
                    }
                }
                Entry::Item(it) | Entry::Hourly(it) => {
                    let sums = it.calculate(above);
                    add(&mut sum, &sums);
                    marks.add(it, &sums);
                }
                Entry::MarkupItem(it) => {
                    let marked = marks.of(it, self, above.rate);
                    add(&mut sum, &it.calculate(marked, above));
                }
                Entry::ClientMarkup(it) | Entry::ContractorMarkup(it) => {
                    marks.is_complete = true;
                    let marked = self.listed(it);
                    add(&mut sum, &it.calculate(marked, above));
                }
                // The total of material is only a prediction.
                Entry::Material(_) | Entry::Remark(_) | Entry::PerformanceDescription(_) => {}
            }
        }
        sum
    }

    fn category(&mut self, it: &mut Category, above: Above<'_>) -> Known<Sums> {
        let sums = match &mut it.content {
            Some(content) => self.content(content, above),
            None => Ok(Sums::default()),
        };
        let sums = (it.totals).calculate(sums, above.rate);
        let id = it.id.clone();
        self.categories.extend(id.map(|id| (id, sums.clone())));
        sums
    }

    fn lots(&self, lots: &[String]) -> Known<Sums> {
        let mut sum = Ok(Sums::default());
        for lot in lots
            .iter()
            .filter_map(|id| self.categories.get(id.trim_ascii()))
        {
            add(&mut sum, lot);
        }
        sum
    }

    /// The sum of the items that the markup item lists. A quantity in the list replaces
    /// that of the item.
    fn listed(&self, markup: &MarkupItem) -> Known<Sums> {
        let mut sum = Sums::default();
        for it in &markup.marked_quantities {
            if let Some(priced) = referenced(&self.items, it.item.as_ref())? {
                let quantity = number(it.quantity.as_ref())?;
                sum.add(&priced.total(quantity)?.unwrap_or_default())?;
            }
        }
        Ok(sum)
    }
}

impl Item {
    /// Fills in a missing quantity if it follows from the total and the unit price.
    fn derive_quantity(&mut self) {
        let quantity = |total: Amount| {
            let priced = Priced::of(self, Above::NOTHING).ok()?;
            let is_missing = priced.quantity.is_none() && self.predicted_quantity.is_none();
            let unit = priced.unit.filter(|_| is_missing)?;
            total.quantity(unit, priced.discount).ok()
        };
        let total = self.total.filter(|total| *total != Amount::ZERO);
        if let Some(quantity) = total.and_then(quantity) {
            self.quantity = Some(quantity.to_string());
        }
    }

    /// Marks an item of a bid that has a price but no total, so it does not count.
    fn derive_mark(&mut self) {
        let total = Priced::of(self, Above::NOTHING).and_then(|it| it.total(None));
        if self.total.is_none() && matches!(total, Ok(Some(_))) {
            self.flags.provisional = Some(Provisional::WithoutTotal);
        }
    }

    fn calculate(&mut self, above: Above<'_>) -> Known<Sums> {
        self.total.set(None);
        if above.counting == Counting::Nothing {
            return Ok(Sums::default());
        }
        let Some(sums) = Priced::of(self, above)?.total(None)? else {
            return Ok(Sums::default());
        };
        self.total.set(Some(sums.parts.sum()?));
        Ok(sums)
    }
}

impl MarkupItem {
    /// Marks a markup item of a bid that has no total, so it does not count, and fills in
    /// what the markup applies to if only the total is given.
    fn derive_mark(&mut self) {
        let is_not_zero = |it: &Number| *it != Number::ZERO;
        let markup = number(self.markup.as_ref())
            .ok()
            .flatten()
            .filter(is_not_zero);
        let total = self.total.filter(|it| *it != Amount::ZERO);
        match (markup, total, *self.marked_total) {
            (Some(markup), Some(total), None) => {
                let discount = number(self.discount_percent.as_ref());
                let marked = discount.and_then(|it| total.quantity(markup.hundredth(), it));
                self.marked_total.set(marked.and_then(Number::amount).ok());
            }
            (Some(_), None, Some(marked)) if marked != Amount::ZERO => {
                self.flags.provisional = Some(Provisional::WithoutTotal);
            }
            (_, _, marked) => self.marked_total.set(marked.or(Some(Amount::ZERO))),
        }
    }

    fn calculate(&mut self, marked: Known<Sums>, above: Above<'_>) -> Known<Sums> {
        let marked = marked.map(|sums| sums.parts);
        let amount = |parts: &Known<Parts>| parts.as_ref().ok()?.sum().ok();
        self.marked_total.set(amount(&marked));
        let counts = above.counting != Counting::Nothing;
        let calculate = || {
            let markup = number(self.markup.as_ref())?.unwrap_or(Number::ZERO);
            if markup == Number::ZERO || !counts {
                return Ok(Parts::default());
            }
            let marked = marked?;
            let discount = number(self.discount_percent.as_ref())?;
            let total = marked.sum()?.percent(markup)?.less_percent(discount)?;
            if total == Amount::ZERO {
                // The items can still have VAT if only their sum is zero.
                return Ok(Parts::default());
            }
            // The markup is taxed like the items it applies to.
            marked.split(total, above.rate?)
        };
        let parts = calculate();
        self.total.set(amount(&parts));
        parts.map(|parts| Sums {
            parts,
            ..Sums::default()
        })
    }
}

impl CostDetermination {
    fn calculate(&mut self) {
        let mut items = HashMap::new();
        for bill in &mut self.bills_of_quantities {
            items.extend(bill.calculate(Counting::Awarded).items);
        }
        let rate = number(self.totals.vat_percent.as_ref());
        let sums = CostEntry::sum(&mut self.content, &items, rate);
        self.totals.calculate(sums, rate).ok();
    }
}

impl CostEntry {
    /// Calculates the entries and returns their sum. `items` are those of the
    /// bills that the entries refer to.
    fn sum(entries: &mut [Self], items: &Items, rate: Rate) -> Known<Sums> {
        let mut sum = Ok(Sums::default());
        for entry in entries {
            match entry {
                Self::Section(it) => add(&mut sum, &it.calculate(items, rate)),
                Self::Element(it) => {
                    let total = it.calculate(items);
                    let sums = total.and_then(|total| {
                        let sums = total.map(|total| Ok(Sums::of(rate?, total)));
                        Ok(sums.transpose()?.unwrap_or_default())
                    });
                    add(&mut sum, &sums);
                }
                // They have no costs.
                Self::Dimension(_) | Self::Category(_) => {}
            }
        }
        sum
    }
}

impl CostSection {
    fn calculate(&mut self, items: &Items, above: Rate) -> Known<Sums> {
        let rate = rate_or(self.totals.vat_percent.as_ref(), above);
        let sums = CostEntry::sum(&mut self.content, items, rate);
        self.totals.calculate(sums, rate)
    }
}

impl CostElement {
    /// Calculates the element and returns its total, or `None` if it has none.
    fn calculate(&mut self, items: &Items) -> Known<Option<Amount>> {
        for group in &mut self.reference_groups {
            for reference in &mut group.references {
                if let Reference::Item(it) = reference {
                    it.calculate(items);
                }
            }
        }
        let mut parts = Ok(None);
        for element in &mut self.elements {
            let total = element.calculate(items);
            parts = parts.and_then(|sum: Option<Amount>| match total? {
                Some(total) => sum.unwrap_or_default().plus(total).map(Some),
                None => Ok(sum),
            });
        }
        let unit = self.price.as_ref().and_then(|it| it.unit.as_ref());
        let own = || match (number(self.quantity.as_ref())?, number(unit)?) {
            (Some(quantity), Some(unit)) => quantity.times(unit).map(Some),
            _ => parts,
        };
        let total = own().and_then(|own| match own {
            Some(own) => own.plus_percent(number(self.markup.as_ref())?).map(Some),
            None => Ok(None),
        });
        if let Ok(None) = total {
            return amount(self.total.as_deref());
        }
        let text = total.ok().flatten().map(|total| total.to_string());
        Figure::put(&mut self.total, text);
        total
    }
}

impl CostReference {
    /// Calculates the total of the item with the values that replace its own.
    fn calculate(&mut self, items: &Items) {
        let Some(item) = &mut self.item else { return };
        let total = || {
            let mut priced = Priced::of(item, Above::NOTHING)?;
            if let Some(base) = referenced(items, self.id.as_ref())? {
                priced.quantity = priced.quantity.or(base.quantity);
                priced.unit = priced.unit.or(base.unit);
                priced.discount = priced.discount.or(base.discount);
                priced.markup = priced.markup.or(base.markup);
            }
            let sums = priced.total(None)?;
            sums.map(|sums| sums.parts.sum()).transpose()
        };
        item.total.set(total().ok().flatten());
    }
}

/// The items of a category up to the current entry, for the markup items that
/// follow.
struct Marks {
    all: Known<Sums>,
    /// The items marked for a markup, starting after the previous markup items.
    marked: Known<Sums>,
    /// The last entry was a markup item. Another one directly after it applies
    /// to the same items; the next item starts a new selection.
    is_complete: bool,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            all: Ok(Sums::default()),
            marked: Ok(Sums::default()),
            is_complete: false,
        }
    }
}

impl Marks {
    fn add(&mut self, it: &Item, sums: &Known<Sums>) {
        if std::mem::take(&mut self.is_complete) {
            self.marked = Ok(Sums::default());
        }
        add(&mut self.all, sums);
        if it.flags.marked == Some(YesNo::Yes) {
            add(&mut self.marked, sums);
        }
    }

    /// The sum of the items that the markup item applies to. `rate` is that of its category.
    fn of(&mut self, it: &MarkupItem, index: &Index, rate: Rate) -> Known<Sums> {
        self.is_complete = true;
        match it.kind {
            Some(MarkupKind::AllInCategory) => self.all.clone(),
            Some(MarkupKind::Marked) => self.marked.clone(),
            Some(MarkupKind::Listed) => index.listed(it),
            Some(MarkupKind::Other(_)) => Ok(Sums::default()),
            None => Sums::stated(*it.marked_total, rate),
        }
    }
}

impl Totals {
    /// Fills in the totals and returns the sum after the discount.
    fn calculate(&mut self, sums: Known<Sums>, rate: Rate) -> Known<Sums> {
        node::forget(self);
        let sums = sums?;
        let total = sums.parts.sum()?;
        let net = self.net(total)?;
        let parts = sums.parts.split(net, rate?)?;
        let share = |it: Known<Amount>| it.and_then(|it| it.in_proportion(net, total));
        let components = sums.components.map(|it| it.map(share));
        self.total.set(Some(total));
        let has_discount = self.discount_amount.is_some() || self.discount_percent.is_some();
        if has_discount && self.lump_sum.is_none() {
            self.total_after_discount.set(Some(net));
        }
        self.total_net.set(Some(net));
        self.total_net_components.set(components.map(|it| it?.ok()));
        self.tax(&parts, net);
        Ok(Sums { parts, components })
    }

    /// The agreed lump sum, or else the total less the discount.
    fn net(&self, total: Amount) -> Known<Amount> {
        if let Some(agreed) = amount(self.lump_sum.as_ref())? {
            return Ok(agreed);
        }
        match amount(self.discount_amount.as_ref())? {
            Some(discount) => total.minus(discount),
            None => total.less_percent(number(self.discount_percent.as_ref())?),
        }
    }

    /// What the agreed lump sum or the discount takes off the total, in percent. `None` if
    /// there is neither, or if the total is zero.
    pub(crate) fn discount_in_percent(&self) -> Option<Number> {
        if self.lump_sum.is_none() && self.discount_amount.is_none() {
            return number(self.discount_percent.as_ref()).ok()?;
        }
        let total = (*self.total)?;
        let discount = total.minus(self.net(total).ok()?).ok()?;
        discount.in_percent_of(total).ok()
    }

    /// The discount that is an amount, in percent of the total. `None` if there is none
    /// that counts, or if the total is zero.
    pub(crate) fn discount_amount_in_percent(&self) -> Option<String> {
        if self.lump_sum.is_some() {
            return None;
        }
        let discount = amount(self.discount_amount.as_ref()).ok()??;
        let percent = discount.in_percent_of((*self.total)?).ok()?;
        Some(percent.to_string())
    }

    fn tax(&mut self, parts: &Parts, net: Amount) {
        let taxes = parts.taxes().unwrap_or_default();
        let sum = (taxes.iter()).try_fold(Amount::ZERO, |sum, it| sum.plus(it.amount));
        let (Ok(vat), false) = (sum, taxes.is_empty()) else {
            return;
        };
        let part = |it: Tax| VatPart {
            total_net: Computed::new(Some(it.net)),
            vat_amount: Computed::new(Some(it.amount)),
            vat_percent: Computed::new(Some(it.rate.to_string())),
        };
        self.vat_parts.set(taxes.into_iter().map(part).collect());
        self.vat_amount.set(Some(vat));
        self.total_gross.set(net.plus(vat).ok());
    }
}

impl Item {
    /// Makes a markup in percent part of the discount of the price. Returns false if there
    /// is no price or the discount has too many digits.
    pub(crate) fn add_markup(&mut self, markup: Number) -> bool {
        let Some(price) = self.price.as_mut().filter(|it| it.unit.is_some()) else {
            return false;
        };
        let discount = number(price.discount_percent.as_ref());
        let discount = discount.and_then(|it| it.unwrap_or(Number::ZERO).after_markup(markup));
        if let Ok(discount) = discount {
            price.discount_percent = Some(discount.to_string());
        }
        discount.is_ok()
    }
}
