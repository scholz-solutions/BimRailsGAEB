//! Defines which quantities and amounts of a document are calculated from what, by
//! the rules of GAEB. The arithmetic is in [`crate::calc`], and the rules for
//! quantity takeoffs are in [`crate::takeoff`].

use std::collections::{HashMap, HashSet};
use std::mem;

use super::{
    Alternative, AlternativeAward, AlternativeBidStatus, BillOfQuantities, Category,
    ChangeOrderStatus, Content, CostApproach, CostDetermination, CostElement, CostEntry,
    CostReference, CostSection, Document, Entry, Item, ItemFlags, MarkupItem, MarkupKind, Phase,
    Price, Property, Provisional, QuantityDetermination, Reference, Totals, VatPart, YesNo,
};
use crate::calc::{Amount, Computed, Known, Number, Parts, Tax, Unknown};
use crate::node::{self, Part};
use crate::takeoff;

impl Document {
    /// Calculates all quantities and amounts:
    ///
    /// - The quantity of a [`QuantityDetermination`] is the sum of its lines, by
    ///   the rules REB 23.003 (edition 2009) and rounded to three decimals. It stays
    ///   as it is only if there are no lines to calculate it from. It does not
    ///   change the quantity of the item.
    /// - An item is its quantity (or else its billed quantity) times the unit price,
    ///   less the discount. In an invoice only the billed quantity counts, and an item
    ///   without it has no total.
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
    /// in the same category and for categories on the same level. Dropped entries and
    /// those of a rejected or withdrawn change order never count. In an invoice
    /// everything that is billed counts, because it contains only work that was done.
    /// The predicted quantities and totals of a master agreement do not count.
    ///
    /// It also fills in the full number of every category and item, such as
    /// [`Item::full_number`].
    ///
    /// The file of a bid (84) does not say which entries count. So a bid that was read
    /// from a file keeps the sums that the bidder states, and its VAT and net and gross
    /// totals follow from them. If they no longer fit the prices, quantities,
    /// discounts and VAT rates, or if an entry is inserted, moved or removed, everything is
    /// calculated again. Then every item with a quantity and a price counts, and nothing
    /// else, not even a markup item. To avoid this, take the bid over into its tender with
    /// [`take_over_bid`](Self::take_over_bid) first. Use [`edit`](Self::edit),
    /// [`insert_entry`](Self::insert_entry) and [`remove_entry`](Self::remove_entry) to
    /// change a bid: they notice every such change. This method cannot tell, for example,
    /// that an entry is missing.
    ///
    /// Any other result is `None` if something it depends on is not a number or does
    /// not follow the rules, or if it has more digits than GAEB allows.
    ///
    /// [`from_xml`](Self::from_xml), [`to_xml`](Self::to_xml) and every method that
    /// changes the document do this too. Call it only to see the new results after you
    /// assigned to a field directly.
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
        self.determine_quantities();
        node::edit(self, &mut CostApproach::calculate);
        node::edit(self, &mut Property::calculate);
        // The full numbers come first, because they do not affect whether stated sums fit.
        node::edit(self, &mut |it: &mut BillOfQuantities| {
            it.content.number(None);
        });
        if let Some(bill) = &mut self.bill_of_quantities {
            let stated = (self.phase == Phase::Bid).then(|| bill.clone());
            bill.calculate(match self.phase {
                Phase::Invoice | Phase::InvoiceSupplement => Counting::All,
                _ => Counting::Awarded,
            });
            if let Some(stated) = stated.filter(|it| it.sums() != bill.sums() && it.is_consistent())
            {
                *bill = stated;
            }
        }
        if let Some(costs) = &mut self.cost_determination {
            costs.calculate();
        }
    }

    /// Like [`calculate`](Self::calculate), but does not keep the sums of a bid.
    pub(crate) fn recalculate(&mut self) {
        if let Some(bill) = &mut self.bill_of_quantities {
            bill.totals.total = Computed::default();
        }
        self.calculate();
    }

    /// Like [`calculate`](Self::calculate), but keeps the sums of a bid without a
    /// comparison with its prices.
    pub(crate) fn complete(&mut self) {
        self.state();
        self.calculate();
    }

    /// Calculates the total of each item of a bid, also of those that do not count,
    /// because the file does not say which these are. The sums stay.
    pub(crate) fn state(&mut self) {
        if let (Phase::Bid, Some(bill)) = (self.phase, &mut self.bill_of_quantities) {
            bill.calculate(Counting::Stated);
        }
    }

    /// Makes a change and calculates. The sums of a bid stay if nothing has changed
    /// that they depend on.
    pub(crate) fn change(&mut self, change: impl FnOnce(&mut Self)) {
        let old = (self.phase == Phase::Bid).then(|| self.bill_of_quantities.clone());
        change(self);
        let bills = old.flatten().zip(self.bill_of_quantities.as_mut());
        if bills.is_some_and(|(old, bill)| bill.keep_sums(&old)) {
            self.calculate();
        } else {
            self.recalculate();
        }
    }

    fn determine_quantities(&mut self) {
        let items = self.find_all::<QuantityDetermination>().into_iter();
        let rows = items.map(|it| it.lines.iter().filter_map(|line| line.takeoff.as_deref()));
        let items: Vec<Vec<_>> = rows.map(Iterator::collect).collect();
        // `find_all` and `edit` return the items in the same order.
        let mut quantities = takeoff::quantities(&items).into_iter();
        node::edit(self, &mut |it: &mut QuantityDetermination| {
            if let Some(calculated) = quantities.next().flatten() {
                it.quantity = calculated.ok().map(|quantity| quantity.to_string());
            }
        });
    }
}

impl CostApproach {
    fn calculate(&mut self) {
        let cost = || {
            let value = number(self.value.as_ref())?.ok_or(Unknown)?;
            let output = number(self.output.as_ref())?.unwrap_or(Number::ONE);
            value.scaled(output, number(self.quantity.as_ref())?.ok_or(Unknown)?)
        };
        self.cost_per_unit = Computed::new(cost().ok().map(|cost| cost.to_string()));
    }
}

impl Property {
    fn calculate(&mut self) {
        let formula = self.formula.as_deref().map(takeoff::expression);
        if let Some(Ok(value)) = formula {
            self.value = Some(value.to_string());
        }
    }
}

/// The VAT rate, if there is one.
type Rate = Known<Option<Number>>;

fn number(text: Option<&String>) -> Known<Option<Number>> {
    text.map(|text| Number::parse(text)).transpose()
}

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
/// is none, because a markup is given on one level only and the bid (84Z) has to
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
    All,
    /// Those that are awarded, or need no award.
    Awarded,
    /// Like `Awarded`, but a bid does not say which these are. So the sums in it
    /// count, and only what follows from them is calculated.
    Stated,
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
    /// The groups of the entries, and then of each level of categories below them.
    awarded: &'a [Groups],
}

impl Above<'_> {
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
            counting: if self.counts(entry) {
                self.counting
            } else {
                Counting::Nothing
            },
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

    fn counts(&self, entry: &Entry) -> bool {
        if self.counting == Counting::Stated {
            return true;
        }
        if self.counting == Counting::All {
            // Only an item can lack a billed quantity.
            let is_billed = |it: &Item| it.billed_quantity.is_some();
            return !matches!(entry, Entry::Item(it) | Entry::Hourly(it) if !is_billed(it));
        }
        let (alternative, change_order, status, is_dropped) = match entry {
            Entry::Category(it) => (
                &it.alternative,
                &it.change_order,
                &it.alternative_bid_status,
                it.not_applicable == Some(YesNo::Yes),
            ),
            Entry::Item(it) | Entry::Hourly(it) => (
                &it.alternative,
                &it.change_order,
                &it.alternative_bid_status,
                it.flags.is_dropped(),
            ),
            Entry::MarkupItem(it) | Entry::ClientMarkup(it) | Entry::ContractorMarkup(it) => (
                &it.alternative,
                &it.change_order,
                &it.alternative_bid_status,
                it.flags.is_dropped(),
            ),
            // They have no amounts.
            Entry::Material(_) | Entry::Remark(_) | Entry::PerformanceDescription(_) => {
                return true;
            }
        };
        let change_order = change_order.as_ref().and_then(|it| it.status.as_ref());
        !is_dropped
            && *status != Some(AlternativeBidStatus::NotApplicable)
            && !matches!(
                change_order,
                Some(ChangeOrderStatus::Rejected | ChangeOrderStatus::Withdrawn)
            )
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
    /// Whether the item is dropped, or provisional and not awarded.
    fn is_dropped(&self) -> bool {
        let is_without_total = self.provisional == Some(Provisional::WithoutTotal)
            && self.provisional_awarded != Some(YesNo::Yes);
        is_without_total || self.not_applicable == Some(YesNo::Yes)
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
                levels[depth].extend(it.alternative.as_ref().and_then(Alternative::awarded_group));
                if let Some(content) = &it.content {
                    content.add_awarded(depth + 1, levels);
                }
            }
        }
    }

    /// Fills in the full numbers. `above` is the one of the category.
    fn number(&mut self, above: Option<&str>) {
        for entry in self.entries_mut() {
            let (number, index, full_number) = match entry {
                Entry::Category(it) => (&it.number, &None, &mut it.full_number),
                Entry::Item(it) | Entry::Hourly(it) => (&it.number, &it.index, &mut it.full_number),
                Entry::MarkupItem(it) | Entry::ClientMarkup(it) | Entry::ContractorMarkup(it) => {
                    (&it.number, &it.index, &mut it.full_number)
                }
                Entry::Material(it) => (&it.number, &it.index, &mut it.full_number),
                Entry::Remark(_) | Entry::PerformanceDescription(_) => continue,
            };
            let part = |text| Some(key(text)).filter(|part| !part.is_empty());
            let full = part(number.as_ref()).map(|number| {
                let parts = [above, Some(number), part(index.as_ref())];
                parts.into_iter().flatten().collect::<Vec<_>>().join(".")
            });
            *full_number = Computed::new(full);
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
            total.less_percent(self.markup.map(Number::negated))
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
    /// The VAT rates that occur in the bill, if its sums are stated.
    rates: Option<HashSet<Option<Number>>>,
    items: Items,
    categories: HashMap<String, Known<Sums>>,
    /// The costs of the items by the keys of the cost types.
    costs: HashMap<String, Known<Amount>>,
}

impl BillOfQuantities {
    fn calculate(&mut self, counting: Counting) -> Index {
        let mut awarded = Vec::new();
        self.content.add_awarded(0, &mut awarded);
        let above = Above {
            rate: number(self.totals.vat_percent.as_ref()),
            markup: Ok(None),
            counting,
            awarded: &awarded,
        };
        let mut index = Index {
            rates: (counting == Counting::Stated).then(|| self.vat_rates()),
            ..Index::default()
        };
        index.add_items(&self.content, above);
        let sums = index.content(&mut self.content, above);
        let rates = index.rates.as_ref();
        self.totals.calculate(sums, above.rate, rates).ok();
        for group in &mut self.lot_groups {
            let rate = rate_or(group.totals.vat_percent.as_ref(), above.rate);
            let sums = index.lots(&group.lots);
            group.totals.calculate(sums, rate, rates).ok();
        }
        for kind in &mut self.cost_types {
            let costs = index.costs.get(key(kind.key.as_ref())).copied();
            kind.total = Computed::new(costs.and_then(Result::ok));
        }
        index
    }

    /// The VAT rates that occur in the bill. `None` stands for a missing rate of the bill,
    /// because it can be that of any entry.
    fn vat_rates(&self) -> HashSet<Option<Number>> {
        let totals = node::find::<Totals>(self).into_iter();
        let items = node::find::<Item>(self).into_iter();
        let rates = totals.map(|it| &it.vat_percent);
        let rates = rates.chain(items.map(|it| &it.vat_percent)).flatten();
        let rates = rates.map(|it| number(Some(it)).ok().flatten());
        rates
            .chain([number(self.totals.vat_percent.as_ref()).ok().flatten()])
            .collect()
    }

    /// The totals of all entries and levels.
    pub(crate) fn sums(&self) -> Vec<Option<Amount>> {
        let totals = node::find::<Totals>(self).into_iter().map(|it| *it.total);
        let items = node::find::<Item>(self).into_iter().map(|it| *it.total);
        let markups = node::find::<MarkupItem>(self).into_iter();
        let markups = markups.flat_map(|it| [*it.marked_total, *it.total]);
        totals.chain(items).chain(markups).collect()
    }

    /// Whether the sums of a bid fit its prices, quantities, discounts and VAT rates.
    fn is_consistent(&self) -> bool {
        let mut calculated = self.clone();
        calculated.calculate(Counting::Stated);
        self.totals.total.is_some() && calculated == *self
    }

    /// Takes over the sums of `old`, an earlier state of this bill. Returns whether
    /// nothing has changed that they depend on.
    fn keep_sums(&mut self, old: &Self) -> bool {
        /// Compares the values of a type in both bills.
        fn each<T: Part>(
            new: &mut BillOfQuantities,
            old: &BillOfQuantities,
            is_same: fn(&mut T, &T) -> bool,
        ) -> bool {
            let mut old = node::find::<T>(old).into_iter();
            let mut are_same = true;
            node::edit(new, &mut |new: &mut T| {
                are_same &= old.next().is_some_and(|old| is_same(new, old));
            });
            are_same && old.next().is_none()
        }
        let calculated = |bill: &Self| {
            let mut bill = bill.clone();
            bill.calculate(Counting::Awarded);
            bill.sums()
        };
        calculated(self) == calculated(old)
            && each(self, old, |new: &mut Item, old| {
                new.total.clone_from(&old.total);
                (&new.quantity, &new.price, &new.vat_percent)
                    == (&old.quantity, &old.price, &old.vat_percent)
            })
            && each(self, old, |new: &mut MarkupItem, old| {
                new.marked_total.clone_from(&old.marked_total);
                new.total.clone_from(&old.total);
                (&new.markup, &new.discount_percent) == (&old.markup, &old.discount_percent)
            })
            && each(self, old, |new: &mut Totals, old| {
                let is_same = new.agreed() == old.agreed();
                if is_same {
                    new.clone_from(old);
                }
                is_same
            })
            && each(self, old, |new: &mut Content, old| {
                new.entries().len() == old.entries().len()
            })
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
                Entry::MarkupItem(it) if above.counting == Counting::Stated && it.is_stated() => {
                    add(&mut sum, &it.state());
                }
                Entry::MarkupItem(it) => {
                    let marked = marks.of(it, self);
                    add(&mut sum, &it.calculate(marked, above));
                }
                Entry::ClientMarkup(it) | Entry::ContractorMarkup(it) => {
                    marks.is_complete = true;
                    let marked = self.listed(it.items.iter().map(|id| (Some(id), None)));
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
        let sums = (it.totals).calculate(sums, above.rate, self.rates.as_ref());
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

    /// The sum of the items with these identifiers. A quantity next to the
    /// identifier replaces the quantity of the item.
    fn listed<'a>(
        &self,
        list: impl Iterator<Item = (Option<&'a String>, Option<&'a String>)>,
    ) -> Known<Sums> {
        let mut sum = Sums::default();
        for (id, quantity) in list {
            if let Some(priced) = referenced(&self.items, id)? {
                sum.add(&priced.total(number(quantity)?)?.unwrap_or_default())?;
            }
        }
        Ok(sum)
    }
}

impl Item {
    fn calculate(&mut self, above: Above<'_>) -> Known<Sums> {
        let stated = *mem::take(&mut self.total);
        if above.counting == Counting::Nothing {
            return Ok(Sums::default());
        }
        let priced = Priced::of(self, above)?;
        // Only the tender has the quantity, unless the bidder had to determine it.
        let stated = stated.filter(|_| above.counting == Counting::Stated);
        let stated = stated.map(|total| Sums::of(priced.rate, total));
        let Some(sums) = priced.total(None)?.or(stated) else {
            return Ok(Sums::default());
        };
        self.total = Computed::new(Some(sums.parts.sum()?));
        Ok(sums)
    }
}

impl MarkupItem {
    fn calculate(&mut self, marked: Known<Sums>, above: Above<'_>) -> Known<Sums> {
        let marked = marked.map(|sums| sums.parts);
        let amount = |parts: &Known<Parts>| parts.as_ref().ok()?.sum().ok();
        self.marked_total = Computed::new(amount(&marked));
        let counts = above.counting != Counting::Nothing;
        let calculate = || {
            let (Some(markup), true) = (number(self.markup.as_ref())?, counts) else {
                return Ok(Parts::default());
            };
            let marked = marked?;
            let total = self.on(marked.sum()?, markup)?;
            if total == Amount::ZERO {
                // The items can still have VAT if only their sum is zero.
                return Ok(Parts::default());
            }
            // The markup is taxed like the items it applies to.
            marked.split(total, above.rate?)
        };
        let parts = calculate();
        self.total = Computed::new(amount(&parts));
        parts.map(|parts| Sums {
            parts,
            ..Sums::default()
        })
    }

    /// The markup on an amount, less the discount.
    fn on(&self, marked: Amount, markup: Number) -> Known<Amount> {
        let discount = number(self.discount_percent.as_ref())?;
        marked.percent(markup)?.less_percent(discount)
    }

    fn is_stated(&self) -> bool {
        self.marked_total.is_some() || self.total.is_some()
    }

    /// Calculates the total from the stated sum of the items, if there is one.
    fn state(&mut self) -> Known<Sums> {
        if let (Some(marked), Some(markup)) = (*self.marked_total, number(self.markup.as_ref())?) {
            self.total = Computed::new(self.on(marked, markup).ok());
        }
        // The rate is unknown, because the items are.
        Ok((*self.total).map_or_else(Sums::default, |total| Sums::of(None, total)))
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
        self.totals.calculate(sums, rate, None).ok();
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
        self.totals.calculate(sums, rate, None)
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
            Some(own) => {
                let markup = number(self.markup.as_ref())?.unwrap_or(Number::ZERO);
                own.plus(own.percent(markup)?).map(Some)
            }
            None => Ok(None),
        });
        if let Ok(None) = total {
            return amount(self.total.as_ref());
        }
        self.total = total.ok().flatten().map(|total| total.to_string());
        total
    }
}

impl CostReference {
    /// Calculates the total of the item with the values that replace its own.
    fn calculate(&mut self, items: &Items) {
        let Some(item) = &mut self.item else { return };
        let above = Above {
            rate: Ok(None),
            markup: Ok(None),
            counting: Counting::Awarded,
            awarded: &[],
        };
        let total = || {
            let mut priced = Priced::of(item, above)?;
            if let Some(base) = referenced(items, self.id.as_ref())? {
                priced.quantity = priced.quantity.or(base.quantity);
                priced.unit = priced.unit.or(base.unit);
                priced.discount = priced.discount.or(base.discount);
                priced.markup = priced.markup.or(base.markup);
            }
            let sums = priced.total(None)?;
            sums.map(|sums| sums.parts.sum()).transpose()
        };
        item.total = Computed::new(total().ok().flatten());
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

    /// The sum of the items that the markup item applies to.
    fn of(&mut self, it: &MarkupItem, index: &Index) -> Known<Sums> {
        self.is_complete = true;
        match it.kind {
            Some(MarkupKind::AllInCategory) => self.all.clone(),
            Some(MarkupKind::Marked) => self.marked.clone(),
            Some(MarkupKind::Listed) => {
                let list = it.marked_quantities.iter();
                index.listed(list.map(|it| (it.item.as_ref(), it.quantity.as_ref())))
            }
            Some(MarkupKind::Other(_)) | None => Ok(Sums::default()),
        }
    }
}

impl Totals {
    /// What the parties agree on.
    fn agreed(&self) -> Self {
        Self {
            discount_percent: self.discount_percent.clone(),
            discount_amount: self.discount_amount.clone(),
            lump_sum: self.lump_sum.clone(),
            vat_percent: self.vat_percent.clone(),
            ..Self::default()
        }
    }

    /// Fills in the totals and returns the sum after the discount. With `rates`, the
    /// VAT rates of the bill, a stated total replaces the sum of the content.
    fn calculate(
        &mut self,
        sums: Known<Sums>,
        rate: Rate,
        rates: Option<&HashSet<Option<Number>>>,
    ) -> Known<Sums> {
        let agreed = self.agreed();
        let stated = mem::replace(self, agreed);
        let given = (*stated.total).zip(rates);
        let (total, net, parts, components);
        if let Some((sum, rates)) = given {
            // It stays, even if the total after the discount has too many digits.
            self.total = Computed::new(Some(sum));
            (total, net) = (sum, self.net(sum)?);
            let is_only = |rate: &Number| rates.len() == 1 && rates.contains(&Some(*rate));
            parts = Parts::of(rate?.filter(is_only), net);
            components = stated.total_net_components.map(|it| it.map(Ok));
        } else {
            let sums = sums?;
            total = sums.parts.sum()?;
            net = self.net(total)?;
            parts = sums.parts.split(net, rate?)?;
            let share = |it: Known<Amount>| it.and_then(|it| it.in_proportion(net, total));
            components = sums.components.map(|it| it.map(share));
        }
        self.total = Computed::new(Some(total));
        let has_discount = self.discount_amount.is_some() || self.discount_percent.is_some();
        if has_discount && self.lump_sum.is_none() {
            self.total_after_discount = Computed::new(Some(net));
        }
        self.total_net = Computed::new(Some(net));
        self.total_net_components = Computed::new(components.map(|it| it?.ok()));
        self.tax(&parts, net);
        if let Some((_, rates)) = given
            && self.vat_parts.is_empty()
        {
            self.keep_tax(stated, rates);
        }
        Ok(Sums { parts, components })
    }

    /// Takes over the stated VAT if each of its rates occurs in the bill. It cannot be
    /// calculated, because a bid does not say which part of the total has which rate.
    fn keep_tax(&mut self, stated: Self, rates: &HashSet<Option<Number>>) {
        let is_known = |it: &VatPart| {
            let rate = number(it.vat_percent.as_ref()).ok().flatten();
            rates.contains(&rate) || rates.iter().all(Option::is_none)
        };
        if stated.vat_parts.iter().all(is_known) {
            self.vat_parts = stated.vat_parts;
            self.vat_amount = stated.vat_amount;
            self.total_gross = stated.total_gross;
        }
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
        self.vat_parts = Computed::new(taxes.into_iter().map(part).collect());
        self.vat_amount = Computed::new(Some(vat));
        self.total_gross = Computed::new(net.plus(vat).ok());
    }
}

impl Price {
    /// The discount in percent that has the same effect as a markup of `markup` percent
    /// and the discount of the price. `None` without a unit price.
    pub(crate) fn discount_with_markup(&self, markup: Number) -> Option<String> {
        self.unit.as_ref()?;
        let discount = number(self.discount_percent.as_ref()).ok()?;
        let discount = discount.unwrap_or(Number::ZERO).after_markup(markup);
        Some(discount.ok()?.to_string())
    }
}
