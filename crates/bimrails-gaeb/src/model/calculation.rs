//! Defines which quantities and amounts of a document are calculated from what, by
//! the rules of GAEB. The arithmetic is in [`crate::calc`], and the rules for
//! quantity takeoffs are in [`crate::takeoff`].

use std::collections::HashMap;

use super::{
    Alternative, AlternativeAward, AlternativeBidStatus, BillOfQuantities, Category, Content,
    CostApproach, CostDetermination, CostElement, CostEntry, CostReference, CostSection, Document,
    Entry, Item, ItemFlags, MarkupItem, MarkupKind, MasterAgreementItem, Phase, Property,
    Provisional, QuantityDetermination, Reference, Totals, VatPart, YesNo,
};
use crate::calc::{Amount, Computed, Known, Number, Parts, Tax, Unknown};
use crate::{node, takeoff};

impl Document {
    /// Calculates all quantities and amounts:
    ///
    /// - The quantity of a [`QuantityDetermination`] is the sum of its lines, by
    ///   the rules REB 23.003 (edition 2009) and rounded to three decimals. It stays
    ///   as it is only if there are no lines to calculate it from. It does not
    ///   change the quantity of the item.
    /// - An item is its quantity (in an invoice, its billed quantity) times the unit
    ///   price, less the discount. If it has only the other quantity, that one
    ///   counts.
    /// - A markup item is a percentage of the items it applies to, less the
    ///   discount.
    /// - Categories, lot groups and the bill are the sums of their content,
    ///   less their discounts.
    /// - VAT is a percentage of the net total of each rate. A discount on a sum
    ///   lowers the net totals of all rates in proportion.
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
    /// awarded, and dropped items never do. In an invoice everything counts,
    /// because it contains only work that was done. The predicted quantities and
    /// totals of a master agreement do not count. The markup or markdown of a bid on
    /// a time contract is not applied, because no file has it together with
    /// quantities.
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
        if let Some(bill) = &mut self.bill_of_quantities {
            bill.calculate(match self.phase {
                Phase::Invoice | Phase::InvoiceSupplement => Counting::All,
                _ => Counting::Awarded,
            });
        }
        if let Some(costs) = &mut self.cost_determination {
            costs.calculate();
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

type Rate = Known<Option<Number>>;

fn number(text: Option<&String>) -> Rate {
    text.map(|text| Number::parse(text)).transpose()
}

fn amount(text: Option<&String>) -> Known<Option<Amount>> {
    number(text)?.map(Number::amount).transpose()
}

/// The key of a cost type, without the white space around it.
fn key(text: Option<&String>) -> &str {
    text.map_or("", |text| text.trim_ascii())
}

/// The VAT rate of an entry: its own, or else the one from above.
fn rate_or(own: Option<&String>, above: Rate) -> Rate {
    if own.is_some() { number(own) } else { above }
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
    Nothing,
}

/// What an entry inherits from the categories above it.
#[derive(Clone, Copy)]
struct Above {
    rate: Rate,
    counting: Counting,
}

impl Above {
    fn within(&self, it: &Category) -> Self {
        let is_out = it.not_applicable == Some(YesNo::Yes)
            || is_out(it.alternative.as_ref(), it.alternative_bid_status.as_ref());
        Self {
            rate: rate_or(it.totals.vat_percent.as_ref(), self.rate),
            counting: match self.counting {
                Counting::Awarded if is_out => Counting::Nothing,
                inherited => inherited,
            },
        }
    }

    fn counts_item(&self, it: &Item) -> bool {
        let status = it.alternative_bid_status.as_ref();
        self.counts(&it.flags, it.alternative.as_ref(), status)
    }

    fn counts(
        &self,
        flags: &ItemFlags,
        alternative: Option<&Alternative>,
        status: Option<&AlternativeBidStatus>,
    ) -> bool {
        let is_without_total = flags.provisional == Some(Provisional::WithoutTotal)
            && flags.provisional_awarded != Some(YesNo::Yes);
        match self.counting {
            Counting::All => true,
            Counting::Awarded => {
                !is_without_total
                    && flags.not_applicable != Some(YesNo::Yes)
                    && !is_out(alternative, status)
            }
            Counting::Nothing => false,
        }
    }
}

/// Whether an entry does not count because it is an alternative that was not
/// awarded, a base that was replaced by an alternative, or dropped.
fn is_out(alternative: Option<&Alternative>, status: Option<&AlternativeBidStatus>) -> bool {
    let is_replaced = alternative.is_some_and(|it| match it.awarded {
        Some(AlternativeAward::BaseRejected) => true,
        Some(AlternativeAward::AlternativeAwarded) => false,
        // The base has the number 0.
        _ => matches!(number(it.number.as_ref()), Ok(Some(serial)) if serial != Number::ZERO),
    });
    is_replaced || status == Some(&AlternativeBidStatus::NotApplicable)
}

/// The inputs for the total of an item.
struct Priced {
    quantity: Option<Number>,
    unit: Option<Number>,
    components: Components<Known<Number>>,
    /// The discount in percent.
    discount: Option<Number>,
    rate: Option<Number>,
}

impl Priced {
    fn of(it: &Item, above: Above) -> Known<Self> {
        let is_lump_sum = it.flags.lump_sum == Some(YesNo::Yes);
        let (ordered, billed) = (it.quantity.as_ref(), it.billed_quantity.as_ref());
        let quantity = number(match above.counting {
            Counting::All => billed.or(ordered),
            Counting::Awarded | Counting::Nothing => ordered.or(billed),
        })?;
        let price = it.price.as_ref();
        let component = |i: usize| number(price?.components[i].as_ref()).transpose();
        Ok(Self {
            // A lump sum needs no quantity.
            quantity: quantity.or(is_lump_sum.then_some(Number::ONE)),
            unit: number(price.and_then(|it| it.unit.as_ref()))?,
            components: std::array::from_fn(component),
            discount: number(price.and_then(|it| it.discount_percent.as_ref()))?,
            rate: rate_or(it.vat_percent.as_ref(), above.rate)?,
        })
    }

    /// The total for `quantity`, or for the quantity of the item if that is
    /// `None`. There is no total without a quantity and a price.
    fn total(&self, quantity: Option<Number>) -> Known<Option<Sums>> {
        let (Some(quantity), Some(unit)) = (quantity.or(self.quantity), self.unit) else {
            return Ok(None);
        };
        let total = |price| quantity.times(price)?.less_percent(self.discount);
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
        let above = Above {
            rate: number(self.totals.vat_percent.as_ref()),
            counting,
        };
        let mut index = Index::default();
        index.add_items(&self.content, above);
        let sums = index.content(&mut self.content, above);
        self.totals.calculate(sums, above.rate).ok();
        for group in &mut self.lot_groups {
            let rate = rate_or(group.totals.vat_percent.as_ref(), above.rate);
            group.totals.calculate(index.lots(&group.lots), rate).ok();
        }
        for kind in &mut self.cost_types {
            let costs = index.costs.get(key(kind.key.as_ref())).copied();
            kind.total = Computed::new(costs.and_then(Result::ok));
        }
        index
    }
}

impl Index {
    fn add_items(&mut self, content: &Content, above: Above) {
        for entry in content.entries() {
            match entry {
                Entry::Category(it) => {
                    if let Some(content) = &it.content {
                        self.add_items(content, above.within(it));
                    }
                }
                Entry::Item(it) => self.add_item(it, above),
                Entry::MasterAgreementItems(group) => {
                    let items = group.items.iter().filter_map(|item| match item {
                        MasterAgreementItem::Hourly(it) => Some(it),
                        _ => None,
                    });
                    items.for_each(|it| self.add_item(it, above));
                }
                _ => {}
            }
        }
    }

    fn add_item(&mut self, it: &Item, above: Above) {
        if !above.counts_item(it) {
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
    fn content(&mut self, content: &mut Content, above: Above) -> Known<Sums> {
        let mut sum = Ok(Sums::default());
        let mut marks = Marks::default();
        for entry in content.entries_mut() {
            match entry {
                Entry::Category(it) => {
                    let within = above.within(it);
                    let sums = self.category(it, within);
                    if within.counting != Counting::Nothing {
                        add(&mut sum, &sums);
                    }
                }
                Entry::Item(it) => {
                    let sums = it.calculate(above);
                    add(&mut sum, &sums);
                    marks.add(it, &sums);
                }
                Entry::MarkupItem(it) => {
                    let marked = marks.of(it, self);
                    add(&mut sum, &it.calculate(marked, above));
                }
                Entry::MasterAgreementItems(group) => {
                    for item in &mut group.items {
                        add(&mut sum, &self.agreement_item(item, &mut marks, above));
                    }
                }
                Entry::Remark(_) | Entry::PerformanceDescription(_) => {}
            }
        }
        sum
    }

    fn agreement_item(
        &self,
        item: &mut MasterAgreementItem,
        marks: &mut Marks,
        above: Above,
    ) -> Known<Sums> {
        match item {
            MasterAgreementItem::Hourly(it) => {
                let sums = it.calculate(above);
                marks.add(it, &sums);
                sums
            }
            MasterAgreementItem::ClientMarkup(it) | MasterAgreementItem::ContractorMarkup(it) => {
                let items = it.items.iter().map(|id| (Some(id), None));
                it.calculate(self.listed(items), above)
            }
            // Its total is only a prediction.
            MasterAgreementItem::Material(_) => Ok(Sums::default()),
        }
    }

    fn category(&mut self, it: &mut Category, within: Above) -> Known<Sums> {
        let sums = match &mut it.content {
            Some(content) => self.content(content, within),
            None => Ok(Sums::default()),
        };
        let sums = it.totals.calculate(sums, within.rate);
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
    fn calculate(&mut self, above: Above) -> Known<Sums> {
        self.total = Computed::default();
        if !above.counts_item(self) {
            return Ok(Sums::default());
        }
        let priced = Priced::of(self, above)?;
        let Some(sums) = priced.total(None)? else {
            return Ok(Sums::default());
        };
        self.total = Computed::new(Some(sums.parts.sum()?));
        Ok(sums)
    }
}

impl MarkupItem {
    fn calculate(&mut self, marked: Known<Sums>, above: Above) -> Known<Sums> {
        let marked = marked.map(|sums| sums.parts);
        let amount = |parts: &Known<Parts>| parts.as_ref().ok()?.sum().ok();
        self.marked_total = Computed::new(amount(&marked));
        let status = self.alternative_bid_status.as_ref();
        let counts = above.counts(&self.flags, self.alternative.as_ref(), status);
        let calculate = || {
            let (Some(markup), true) = (number(self.markup.as_ref())?, counts) else {
                return Ok(Parts::default());
            };
            let marked = marked?;
            let total = marked.sum()?.percent(markup)?;
            let total = total.less_percent(number(self.discount_percent.as_ref())?)?;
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
                        let parts = total.map(|total| Ok(Parts::of(rate?, total)));
                        Ok(Sums {
                            parts: parts.transpose()?.unwrap_or_default(),
                            ..Sums::default()
                        })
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
            counting: Counting::Awarded,
        };
        let total = || {
            let mut priced = Priced::of(item, above)?;
            if let Some(base) = referenced(items, self.id.as_ref())? {
                priced.quantity = priced.quantity.or(base.quantity);
                priced.unit = priced.unit.or(base.unit);
                priced.discount = priced.discount.or(base.discount);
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
    /// Fills in the totals and returns the sum after the discount.
    fn calculate(&mut self, sums: Known<Sums>, rate: Rate) -> Known<Sums> {
        *self = Self {
            discount_percent: self.discount_percent.take(),
            discount_amount: self.discount_amount.take(),
            lump_sum: self.lump_sum.take(),
            vat_percent: self.vat_percent.take(),
            ..Self::default()
        };
        let sums = sums?;
        let total = sums.parts.sum()?;
        let net = self.net(total)?;
        let parts = sums.parts.split(net, rate?)?;
        let mut components = sums.components;
        for component in components.iter_mut().flatten() {
            *component = component.and_then(|it| it.in_proportion(net, total));
        }
        self.total = Computed::new(Some(total));
        let has_discount = self.discount_amount.is_some() || self.discount_percent.is_some();
        if has_discount && self.lump_sum.is_none() {
            self.total_after_discount = Computed::new(Some(net));
        }
        self.total_net = Computed::new(Some(net));
        self.total_net_components = Computed::new(components.map(|it| it?.ok()));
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
