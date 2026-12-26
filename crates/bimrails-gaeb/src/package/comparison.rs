//! The prices of several bidders side by side (Preisspiegel).

use std::collections::HashMap;

use super::without_zeros;
use crate::Amount;
use crate::model::{Content, Document, DocumentKind, Entry};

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
    /// The texts, quantities and units come from the first document that has the item.
    pub(super) fn of<'a>(
        tenders: impl Iterator<Item = &'a Document>,
        offers: &[&'a Document],
    ) -> Self {
        let mut items = Vec::new();
        let mut positions = HashMap::new();
        let columns = offers.iter().enumerate();
        let columns = columns.map(|(column, document)| (Some(column), *document));
        for (column, document) in tenders.map(|it| (None, it)).chain(columns) {
            let Some(bill) = &document.bill_of_quantities else {
                continue;
            };
            each_item(&bill.content, None, &mut |entry, item, price| {
                let Some(number) = entry.full_number() else {
                    return;
                };
                let position = *positions.entry(without_zeros(number)).or_insert_with(|| {
                    items.push(ComparedItem {
                        full_number: number.to_owned(),
                        prices: vec![None; offers.len()],
                        ..item
                    });
                    items.len() - 1
                });
                if let Some(column) = column
                    && price != OfferedPrice::default()
                {
                    items[position].prices[column] = Some(price);
                }
            });
        }
        Self {
            offers: offers.iter().map(|it| Offer::of(it)).collect(),
            items,
        }
    }
}

impl Offer {
    fn of(document: &Document) -> Self {
        let address = document
            .contractor
            .as_ref()
            .and_then(|it| it.address.as_ref());
        let totals = document.bill_of_quantities.as_ref().map(|it| &it.totals);
        Self {
            kind: document.kind,
            bidder: address.and_then(|it| it.name.clone()),
            total_net: totals.and_then(|it| *it.total_net),
            total_gross: totals.and_then(|it| *it.total_gross),
        }
    }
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
                    each_item(content, it.markup.as_ref().or(markup), add);
                }
                continue;
            }
            Entry::Item(it) | Entry::Hourly(it) | Entry::Material(it) => {
                let price = OfferedPrice {
                    unit: it.price.as_ref().and_then(|it| it.unit.clone()),
                    markup: it.markup.as_ref().or(markup).cloned(),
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
