//! Defines which quantities and amounts of a document are calculated from what, by
//! the rules of GAEB. The arithmetic is in [`crate::calc`], and the rules for
//! quantity takeoffs are in [`crate::takeoff`].

use std::collections::HashMap;

use super::{
    Acceptance, Alternative, AlternativeBidStatus, BillOfQuantities, Category, Content,
    CostApproach, CostDetermination, CostElement, CostEntry, CostReference, CostSection, Document,
    Entry, Item, ItemFlags, MarkedQuantity, MarkupItem, MarkupKind, MasterAgreementItem, Property,
    Provisional, QuantityDetermination, Reference, Totals, VatPart, YesNo,
};
use crate::calc::{Amount, Computed, Known, Number, Parts, Reduction, Tax, Unknown};
use crate::takeoff;

impl Document {
    /// Calculates all quantities and amounts:
    ///
    /// - The quantity of a [`QuantityDetermination`] is the sum of its lines, by
    ///   the rules REB 23.003 and rounded to three decimals. It stays as it
    ///   is only if there are no lines to calculate it from.
    /// - An item is its quantity times the unit price, less the discount.
    /// - A markup item is a percentage of the items it applies to, less the
    ///   discount.
    /// - Categories, lot groups and the bill are the sums of their content,
    ///   less their discounts.
    /// - VAT is a percentage of the net total of each rate. A discount on a sum
    ///   lowers the net totals of all rates in proportion.
    /// - A cost type is the sum of its cost approaches, each times the quantity
    ///   of its item. The costs per unit of a cost approach are its value times
    ///   the output, divided by its quantity.
    /// - A [`Property`] with a formula is the result of the formula.
    /// - A [`CostElement`] is its quantity times the unit price, plus the
    ///   markup. Without them, it is the sum of the elements in it. Its total
    ///   stays as it is only if there is nothing to calculate it from.
    /// - Sections and the cost determination are the sums of their content, by
    ///   the same rules as the bill.
    ///
    /// Every amount is rounded to the cent, with half a cent rounded away from
    /// zero (commercial rounding). VAT is rounded once per rate and not per
    /// item.
    ///
    /// Alternatives and provisional items without total count only if they are
    /// awarded. Dropped items never count. Neither do the predicted quantities and
    /// totals of a master agreement.
    ///
    /// A result is `None` if something it depends on is not a number or does not
    /// follow the rules, or if it has more digits than GAEB allows.
    ///
    /// Reading and writing call this method. After any other change, call it to
    /// update the results.
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_gaeb::{Document, Price};
    ///
    /// fn gross_total(document: &mut Document) -> Option<String> {
    ///     document.edit(|price: &mut Price| price.discount_percent = None);
    ///     document.calculate();
    ///     let bill = document.bill_of_quantities.as_ref()?;
    ///     Some(bill.totals.total_gross.as_ref()?.to_string())
    /// }
    /// ```
    pub fn calculate(&mut self) {
        self.determine_quantities();
        self.edit(CostApproach::calculate);
        self.edit(Property::calculate);
        if let Some(bill) = &mut self.bill_of_quantities {
            bill.calculate();
        }
        if let Some(costs) = &mut self.cost_determination {
            costs.calculate();
        }
    }

    fn determine_quantities(&mut self) {
        let items = self.find::<QuantityDetermination>().into_iter();
        let rows = |it: &QuantityDetermination| {
            let rows = it.lines.iter().filter_map(|line| line.takeoff.clone());
            rows.collect::<Vec<_>>()
        };
        let items: Vec<_> = items.map(rows).collect();
        // `find` and `edit` return the items in the same order.
        let mut quantities = takeoff::quantities(&items).into_iter();
        self.edit(|it: &mut QuantityDetermination| {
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
            let output = number(self.performance.as_ref())?.unwrap_or(Number::ONE);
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

/// A sum, split by VAT rate and by unit price component.
#[derive(Clone, Default)]
struct Sums {
    parts: Parts,
    /// The share of each unit price component.
    components: [Option<Amount>; 6],
}

impl Sums {
    fn add(&mut self, other: &Self) -> Known<()> {
        self.parts.add(&other.parts)?;
        for (sum, component) in self.components.iter_mut().zip(other.components) {
            if let Some(component) = component {
                *sum = Some(sum.unwrap_or_default().plus(component)?);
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

/// What an entry inherits from the categories above it.
#[derive(Clone, Copy)]
struct Above {
    rate: Rate,
    counts: bool,
}

impl Above {
    /// The VAT rate of an entry: its own, or else the inherited one.
    fn rate_of(&self, own: Option<&String>) -> Rate {
        if own.is_some() {
            number(own)
        } else {
            self.rate
        }
    }

    fn within(&self, it: &Category) -> Self {
        let is_out = it.not_applicable == Some(YesNo::Yes)
            || is_out(it.alternative.as_ref(), it.alternative_bid_status.as_ref());
        Self {
            rate: self.rate_of(it.totals.vat.as_ref()),
            counts: self.counts && !is_out,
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
            && flags.provisional_accepted != Some(YesNo::Yes);
        self.counts
            && !is_without_total
            && flags.not_applicable != Some(YesNo::Yes)
            && !is_out(alternative, status)
    }
}

/// Whether an entry does not count because it is an alternative that was not
/// awarded, a base that was replaced by an alternative, or dropped.
fn is_out(alternative: Option<&Alternative>, status: Option<&AlternativeBidStatus>) -> bool {
    let is_replaced = alternative.is_some_and(|it| match it.accepted {
        Some(Acceptance::BaseRejected) => true,
        Some(Acceptance::AlternativeAccepted) => false,
        // The base has the number 0.
        _ => matches!(number(it.number.as_ref()), Ok(Some(serial)) if serial != Number::ZERO),
    });
    is_replaced || status == Some(&AlternativeBidStatus::NotApplicable)
}

/// The inputs for the total of an item.
struct Priced {
    quantity: Option<Number>,
    unit: Option<Number>,
    components: [Option<Number>; 6],
    discount: Reduction,
    rate: Option<Number>,
}

impl Priced {
    fn of(it: &Item, rate: Rate) -> Known<Self> {
        let is_lump_sum = it.flags.lump_sum == Some(YesNo::Yes);
        let quantity = number(it.quantity.as_ref())?;
        let price = it.price.as_ref();
        let component = |i: usize| number(price?.components[i].as_ref()).ok()?;
        Ok(Self {
            // A lump sum needs no quantity.
            quantity: quantity.or(is_lump_sum.then_some(Number::ONE)),
            unit: number(price.and_then(|it| it.unit.as_ref()))?,
            components: std::array::from_fn(component),
            discount: Reduction::percent(number(
                price.and_then(|it| it.discount_percent.as_ref()),
            )?),
            rate: rate?,
        })
    }

    /// The total for `quantity`, or for the quantity of the item if that is
    /// `None`. There is no total without a quantity and a price.
    fn total(&self, quantity: Option<Number>) -> Known<Option<Sums>> {
        let (Some(quantity), Some(unit)) = (quantity.or(self.quantity), self.unit) else {
            return Ok(None);
        };
        let total = |price| self.discount.apply(quantity.times(price)?);
        Ok(Some(Sums {
            parts: Parts::of(self.rate, total(unit)?),
            components: self.components.map(|price| total(price?).ok()),
        }))
    }
}

/// Items and categories by their identifiers, for the markup items and lot
/// groups that refer to them.
#[derive(Default)]
struct Index {
    /// Only the items that count.
    items: HashMap<String, Known<Priced>>,
    categories: HashMap<String, Known<Sums>>,
    /// The costs of the items by the keys of the cost types.
    costs: HashMap<String, Known<Amount>>,
}

impl BillOfQuantities {
    fn calculate(&mut self) -> Index {
        let above = Above {
            rate: number(self.totals.vat.as_ref()),
            counts: true,
        };
        let mut index = Index::default();
        index.add_items(&self.content, above);
        let sums = index.content(&mut self.content, above);
        self.totals.calculate(sums, above.rate).ok();
        for group in &mut self.lot_groups {
            let rate = above.rate_of(group.totals.vat.as_ref());
            group.totals.calculate(index.lots(&group.lots), rate).ok();
        }
        for kind in &mut self.cost_types {
            let key = kind.key.as_deref().map_or("", str::trim_ascii);
            let costs = index.costs.get(key).copied();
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
        let priced = Priced::of(it, above.rate_of(it.vat.as_ref()));
        for approach in &it.cost_approaches {
            let key = approach.cost_type.as_deref().map_or("", str::trim_ascii);
            let cost = || {
                let quantity = priced.as_ref().map_err(|unknown| *unknown)?.quantity;
                let value = number(approach.value.as_ref())?;
                (quantity.zip(value)).map_or(Ok(Amount::ZERO), |(q, value)| q.times(value))
            };
            let sum = self.costs.entry(key.to_owned()).or_insert(Ok(Amount::ZERO));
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
                    if within.counts {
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
                it.calculate(self.whole(&it.items), above)
            }
            // Its total is only a prediction.
            MasterAgreementItem::Material(_) => Ok(Sums::default()),
        }
    }

    /// The sum of the items with these identifiers.
    fn whole(&self, items: &[String]) -> Known<Sums> {
        let mut sum = Sums::default();
        for id in items {
            if let Some(priced) = self.items.get(id.trim_ascii()) {
                let priced = priced.as_ref().map_err(|unknown| *unknown)?;
                sum.add(&priced.total(None)?.unwrap_or_default())?;
            }
        }
        Ok(sum)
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

    /// The sum of the listed items. A listed quantity replaces the quantity of
    /// the item.
    fn listed(&self, quantities: &[MarkedQuantity]) -> Known<Sums> {
        let mut sum = Sums::default();
        for it in quantities {
            let id = it.item.as_deref().map_or("", str::trim_ascii);
            if let Some(priced) = self.items.get(id) {
                let priced = priced.as_ref().map_err(|unknown| *unknown)?;
                let total = priced.total(number(it.quantity.as_ref())?)?;
                sum.add(&total.unwrap_or_default())?;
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
        let priced = Priced::of(self, above.rate_of(self.vat.as_ref()))?;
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
            let discount = Reduction::percent(number(self.discount_percent.as_ref())?);
            // The markup is taxed like the items it applies to.
            marked.split(discount.apply(total)?, above.rate?)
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
            items.extend(bill.calculate().items);
        }
        let rate = number(self.totals.vat.as_ref());
        let sums = CostEntry::sum(&mut self.content, &items, rate);
        self.totals.calculate(sums, rate).ok();
    }
}

impl CostEntry {
    /// Calculates the entries and returns their sum. `items` are those of the
    /// bills that the entries refer to.
    fn sum(
        entries: &mut [Self],
        items: &HashMap<String, Known<Priced>>,
        rate: Rate,
    ) -> Known<Sums> {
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
    fn calculate(&mut self, items: &HashMap<String, Known<Priced>>, above: Rate) -> Known<Sums> {
        let own = self.totals.vat.as_ref();
        let rate = own.map_or(above, |own| number(Some(own)));
        let sums = CostEntry::sum(&mut self.content, items, rate);
        self.totals.calculate(sums, rate)
    }
}

impl CostElement {
    /// Calculates the element and returns its total, or `None` if it has none.
    fn calculate(&mut self, items: &HashMap<String, Known<Priced>>) -> Known<Option<Amount>> {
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
            let given = number(self.total.as_ref())?;
            return given.map(|it| it.times(Number::ONE)).transpose();
        }
        self.total = total.ok().flatten().map(|total| total.to_string());
        total
    }
}

impl CostReference {
    /// Calculates the total of the item with the values that replace its own.
    fn calculate(&mut self, items: &HashMap<String, Known<Priced>>) {
        let Some(item) = &mut self.item else { return };
        let id = self.id.as_deref().map_or("", str::trim_ascii);
        let total = || {
            let mut priced = Priced::of(item, Ok(None))?;
            if let Some(base) = items.get(id) {
                let base = base.as_ref().map_err(|unknown| *unknown)?;
                priced.quantity = priced.quantity.or(base.quantity);
                priced.unit = priced.unit.or(base.unit);
                let price = item.price.as_ref();
                if price.is_none_or(|it| it.discount_percent.is_none()) {
                    priced.discount = base.discount;
                }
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
        if it.flags.markup == Some(YesNo::Yes) {
            add(&mut self.marked, sums);
        }
    }

    /// The sum of the items that the markup item applies to.
    fn of(&mut self, it: &MarkupItem, index: &Index) -> Known<Sums> {
        self.is_complete = true;
        match it.kind {
            Some(MarkupKind::AllInCategory) => self.all.clone(),
            Some(MarkupKind::Marked) => self.marked.clone(),
            Some(MarkupKind::Listed) => index.listed(&it.marked_quantities),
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
            vat: self.vat.take(),
            ..Self::default()
        };
        let sums = sums?;
        let (total, reduction) = (sums.parts.sum()?, self.reduction()?);
        let net = reduction.apply(total)?;
        let parts = sums.parts.split(net, rate?)?;
        let mut components = sums.components;
        for component in components.iter_mut().flatten() {
            *component = component.in_proportion(net, total)?;
        }
        self.total = Computed::new(Some(total));
        if matches!(reduction, Reduction::Percent(_) | Reduction::Amount(_)) {
            self.total_after_discount = Computed::new(Some(net));
        }
        self.total_net = Computed::new(Some(net));
        self.total_net_components = Computed::new(components);
        self.tax(&parts, net);
        Ok(Sums { parts, components })
    }

    /// The agreed lump sum or discount. A lump sum has priority.
    fn reduction(&self) -> Known<Reduction> {
        let amount = |text: &Option<String>| match number(text.as_ref())? {
            Some(number) => number.times(Number::ONE).map(Some),
            None => Ok(None),
        };
        if let Some(agreed) = amount(&self.lump_sum)? {
            return Ok(Reduction::To(agreed));
        }
        if let Some(discount) = amount(&self.discount_amount)? {
            return Ok(Reduction::Amount(discount));
        }
        number(self.discount_percent.as_ref()).map(Reduction::percent)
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
