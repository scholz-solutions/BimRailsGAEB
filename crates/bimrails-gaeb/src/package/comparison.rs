//! The prices of several bidders side by side (Preisspiegel).

use std::borrow::Cow;
use std::collections::HashMap;

use super::number_key;
use crate::calc::Amount;
use crate::model::{Content, Document, DocumentKind, Entry, markup_or};

/// The prices of several documents for the same work, side by side (Preisspiegel).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PriceComparison {
    /// The compared documents: the cost estimate, if there is one, and then the bids.
    pub offers: Vec<Offer>,
    /// The items and markup items of all documents. Those of the tender come first.
    pub items: Vec<ComparedItem>,
}

/// A document in a comparison of prices.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Offer {
    /// Its kind: a bid, an alternative bid or the cost estimate.
    pub kind: DocumentKind,
    /// Name of the bidder.
    pub bidder: Option<String>,
    /// Net total. Items without a price are missing in it.
    pub total_net: Option<Amount>,
    /// Gross total.
    pub total_gross: Option<Amount>,
}

/// An item in a comparison of prices.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ComparedItem {
    /// Full ordinal number.
    pub full_number: String,
    /// Short text.
    pub outline: Option<String>,
    /// Quantity.
    pub quantity: Option<String>,
    /// Unit of measure.
    pub unit: Option<String>,
    /// The price in each of the [`offers`](PriceComparison::offers), in the same order. `None`
    /// if the document has none for this item.
    pub prices: Vec<Option<OfferedPrice>>,
}

/// The price of an item in one document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct OfferedPrice {
    /// Unit price, before a discount.
    pub unit: Option<String>,
    /// Markup in percent: of a markup item, or in a time contract on the price of the client.
    pub markup: Option<String>,
    /// Total price, after a discount. `None` if the item does not count, such as an
    /// alternative.
    pub total: Option<Amount>,
}

impl PriceComparison {
    /// The texts, quantities and units come from the first document that has the item. Each
    /// offer is what it was given as, and the document with all that is known about it.
    pub(super) fn of<'a>(
        tenders: impl Iterator<Item = &'a Document>,
        offered: impl Iterator<Item = (DocumentKind, Cow<'a, Document>)>,
    ) -> Self {
        let (mut offers, mut items) = (Vec::new(), Vec::<ComparedItem>::new());
        let mut positions = HashMap::new();
        let tenders = tenders.map(|it| (None, Cow::Borrowed(it)));
        let offered = offered.map(|(kind, document)| (Some(kind), document));
        for (kind, document) in tenders.chain(offered) {
            let column = offers.len();
            offers.extend(kind.map(|kind| Offer::of(kind, &document)));
            for item in &mut items {
                item.prices.resize(offers.len(), None);
            }
            let Some(bill) = &document.bill_of_quantities else {
                continue;
            };
            each_item(&bill.content, None, &mut |entry, item, price| {
                let Some(number) = entry.full_number() else {
                    return;
                };
                let position = *positions.entry(number_key(number)).or_insert_with(|| {
                    items.push(ComparedItem {
                        full_number: number.to_owned(),
                        prices: vec![None; offers.len()],
                        ..item
                    });
                    items.len() - 1
                });
                if let Some(own) = items[position].prices.get_mut(column)
                    && price != OfferedPrice::default()
                {
                    *own = Some(price);
                }
            });
        }
        Self { offers, items }
    }
}

impl Offer {
    fn of(kind: DocumentKind, document: &Document) -> Self {
        let address = document
            .contractor
            .as_ref()
            .and_then(|it| it.address.as_ref());
        let totals = document.bill_of_quantities.as_ref().map(|it| &it.totals);
        Self {
            kind,
            bidder: address.and_then(|it| it.name.clone()),
            total_net: totals.and_then(|it| *it.total_net),
            total_gross: totals.and_then(|it| *it.total_gross),
        }
    }
}

/// The markup that applies to an item or category, as it was written.
fn markup_below<'a>(own: Option<&'a String>, above: Option<&'a String>) -> Option<&'a String> {
    own.filter(|_| markup_or(own, Ok(None)) != Ok(None))
        .or(above)
        .or(own)
}

/// Calls `add` with every item and markup item and what it says about itself. `markup` is that
/// of the category, which applies to the items without one of their own.
fn each_item(
    content: &Content,
    markup: Option<&String>,
    add: &mut dyn FnMut(&Entry, ComparedItem, OfferedPrice),
) {
    for entry in content.entries() {
        let (description, quantity, unit, price) = match entry {
            Entry::Category(it) => {
                if let Some(content) = &it.content {
                    each_item(content, markup_below(it.markup.as_ref(), markup), add);
                }
                continue;
            }
            Entry::Item(it) | Entry::Hourly(it) | Entry::Material(it) => {
                let above = markup.filter(|_| matches!(entry, Entry::Item(_)));
                let price = OfferedPrice {
                    unit: it.price.as_ref().and_then(|it| it.unit.clone()),
                    markup: markup_below(it.markup.as_ref(), above).cloned(),
                    total: *it.total,
                };
                (&it.description, it.quantity.clone(), it.unit.clone(), price)
            }
            Entry::MarkupItem(it) | Entry::ClientMarkup(it) | Entry::ContractorMarkup(it) => {
                let price = OfferedPrice {
                    unit: None,
                    markup: it.markup.clone(),
                    total: *it.total,
                };
                (&it.description, None, None, price)
            }
            Entry::Remark(_) | Entry::PerformanceDescription(_) => continue,
        };
        let outline = description.as_ref().and_then(|it| it.outline.as_ref());
        let item = ComparedItem {
            full_number: String::new(),
            outline: outline.map(ToString::to_string),
            quantity,
            unit,
            prices: Vec::new(),
        };
        add(entry, item, price);
    }
}
