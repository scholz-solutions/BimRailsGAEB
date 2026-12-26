//! All documents about one bill of quantities, and the documents that follow from them.
//!
//! The model and the module `transform` know a single document. Only this module knows which
//! documents belong together, and who gets what from whom.

mod comparison;

use std::collections::HashMap;
use std::sync::Arc;

pub use comparison::{ComparedItem, Offer, OfferedPrice, PriceComparison};

use crate::Error;
use crate::calc::{Known, Number, number};
use crate::model::{
    ChangeOrderStatus, Document, DocumentKind, Entry, Invoice, Item, QuantityDetermination,
    Version, YesNo,
};
use crate::notices::Notice;

/// The result of the methods that create a document: the document, and what was left out or
/// replaced.
type Created = Result<(Document, Vec<Notice>), Error>;

/// A work package (Vergabeeinheit): all documents about one bill of quantities, from the
/// first description to the invoice.
///
/// Each document stays what it is, and a new one is made from it: `create_order` takes the
/// bid that the client accepts. The package looks up what else is needed, here the tender,
/// because a bid has prices but no texts. Entries belong together if they have the same
/// ordinal number.
///
/// # Creating a document
///
/// The methods `create_…` only read the package. They return a draft, and what was left out
/// or replaced as [`Notice`]s. Complete the draft and then [`add`](Self::add) it.
///
/// - The new document has the given version, or else that of the document it is made from. An
///   order made from a bid has the version of the tender. It is an error if the version does
///   not have this kind of document.
/// - Nothing is made up. If something is missing, such as the tender, or the client of an
///   order, it is missing in the new document too, and [`Document::notices`] lists it.
/// - Content that the new kind does not allow is left out, e.g. the prices of a cost
///   estimate in a tender. Entries that are marked as dropped are left out if the kind does
///   not allow the mark.
/// - [`Document::creation`] keeps the date and the time but loses the names of the programs.
///   The caller sets all of it.
///
/// Each document can be made from any other one that contains the information.
///
/// # What belongs in a package
///
/// The package trusts the caller that its documents belong together. If several documents of
/// a kind are possible, the one added last counts. A call order under a time contract has
/// invoices of its own, so it needs a package of its own, together with the time contract.
///
/// Documents are shared and not copied, so a second package costs nearly nothing.
///
/// # Examples
///
/// ```
/// use bimrails_gaeb::{Document, Error, WorkPackage};
///
/// fn order(tender: &[u8], bid: &[u8]) -> Result<String, Error> {
///     let mut package = WorkPackage::default();
///     package.add(Document::from_xml(tender)?);
///     let bid = package.add(Document::from_xml(bid)?);
///     let (order, _changes) = package.create_order(&bid, None)?;
///     order.to_xml()
/// }
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkPackage {
    documents: Vec<Arc<Document>>,
}

impl<D: Into<Arc<Document>>> Extend<D> for WorkPackage {
    fn extend<I: IntoIterator<Item = D>>(&mut self, documents: I) {
        self.documents.extend(documents.into_iter().map(Into::into));
    }
}

impl<D: Into<Arc<Document>>> FromIterator<D> for WorkPackage {
    fn from_iter<I: IntoIterator<Item = D>>(documents: I) -> Self {
        let mut package = Self::default();
        package.extend(documents);
        package
    }
}

impl WorkPackage {
    /// The documents in the order in which they were added.
    #[must_use]
    pub fn documents(&self) -> &[Arc<Document>] {
        &self.documents
    }

    /// Adds a document and returns it.
    pub fn add(&mut self, document: impl Into<Arc<Document>>) -> Arc<Document> {
        let document = document.into();
        self.documents.push(Arc::clone(&document));
        document
    }

    /// Creates a cost catalogue, e.g. from a cost determination.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_cost_catalogue(&self, source: &Document, version: Option<Version>) -> Created {
        create(source.clone(), DocumentKind::CostCatalogue, version)
    }

    /// Creates a cost determination, e.g. from a cost catalogue, or from a cost estimate,
    /// whose bill it then contains.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_cost_determination(
        &self,
        source: &Document,
        version: Option<Version>,
    ) -> Created {
        create(source.clone(), DocumentKind::CostDetermination, version)
    }

    /// Creates a calculation of the prices, e.g. from a tender.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_calculation(&self, source: &Document, version: Option<Version>) -> Created {
        create(source.clone(), DocumentKind::Calculation, version)
    }

    /// Creates a catalogue of items from any bill.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_catalogue(&self, source: &Document, version: Option<Version>) -> Created {
        create(source.clone(), DocumentKind::Catalogue, version)
    }

    /// Creates a specification of the works, e.g. from a catalogue.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_specification(&self, source: &Document, version: Option<Version>) -> Created {
        create(source.clone(), DocumentKind::Specification, version)
    }

    /// Creates a cost estimate, e.g. from a specification, or from a cost determination with
    /// a single bill.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_cost_estimate(&self, source: &Document, version: Option<Version>) -> Created {
        create(source.clone(), DocumentKind::CostEstimate, version)
    }

    /// Creates a tender without prices, e.g. from a cost estimate.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_tender(&self, source: &Document, version: Option<Version>) -> Created {
        create(source.clone(), DocumentKind::Tender, version)
    }

    /// Creates a tender for a time contract, which contains the prices of the client, e.g.
    /// from a cost estimate.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_time_contract_tender(
        &self,
        source: &Document,
        version: Option<Version>,
    ) -> Created {
        create(source.clone(), DocumentKind::TimeContractTender, version)
    }

    /// Creates a bid from a tender, or from a calculation, which already contains the prices.
    /// From a tender for a time contract, it is a bid on the time contract.
    ///
    /// The bid keeps what its file cannot contain, for example the texts and which items are
    /// alternatives, because its amounts depend on it. It is listed as left out, and
    /// [`Document::to_xml`] leaves it out.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_bid(&self, tender: &Document, version: Option<Version>) -> Created {
        let kind = if tender.kind.is_time_contract() {
            DocumentKind::TimeContractBid
        } else {
            DocumentKind::Bid
        };
        create(tender.clone(), kind, version)
    }

    /// Creates an alternative bid from a tender. The caller marks what is modified, new or
    /// dropped with the field `alternative_bid_status` of the entries.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_alternative_bid(&self, tender: &Document, version: Option<Version>) -> Created {
        create(tender.clone(), DocumentKind::AlternativeBid, version)
    }

    /// Creates the order for a bid, for an alternative bid or for a bid on a time contract. The
    /// last is a time contract.
    ///
    /// The work comes from the tender in the package, and from the bid only the answers of
    /// the bidder: prices, markups, products, text complements and so on. In an alternative
    /// bid, entries can also be modified, new or dropped. If there are several tenders, such as
    /// one for each change order, it is the last one with all entries that the bid answers.
    ///
    /// The document can also be another one with prices, such as a cost estimate.
    ///
    /// To award an alternative or a provisional item, mark it in the order. An item of a
    /// change order counts only with the status `Approved`.
    ///
    /// # Errors
    ///
    /// If the bid contains an item, a text complement or a wage change that no tender in the
    /// package contains, or the version does not have this kind of document.
    pub fn create_order(&self, bid: &Document, version: Option<Version>) -> Created {
        let kind = if bid.kind.is_time_contract() {
            DocumentKind::TimeContract
        } else {
            DocumentKind::Order
        };
        create(self.with_tender(bid)?, kind, version)
    }

    /// Creates the confirmation of an order.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_order_confirmation(&self, order: &Document, version: Option<Version>) -> Created {
        create(order.clone(), DocumentKind::OrderConfirmation, version)
    }

    /// Creates a call order under a time contract, or under an order. Its items refer to
    /// those of the contract and have no prices.
    ///
    /// The caller sets the ordered quantities and removes what is not ordered. If this
    /// happens before, in a copy of the contract, it can mark the other entries as dropped.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_call_order(&self, contract: &Document, version: Option<Version>) -> Created {
        create(contract.clone(), DocumentKind::CallOrder, version)
    }

    /// Creates a quantity determination from an order, for the rows of the measurements.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_quantity_determination(
        &self,
        order: &Document,
        version: Option<Version>,
    ) -> Created {
        create(order.clone(), DocumentKind::QuantityDetermination, version)
    }

    /// Creates an invoice for an order, or for a call order.
    ///
    /// - The billed quantity of an item follows from the rows of all given quantity
    ///   determinations, oldest first, because a row can refer to one of an earlier file. It
    ///   is the sum of the given quantities if there are no rows, and 0 if they do not contain
    ///   the item. Without a quantity determination, the caller sets the billed quantities.
    /// - Orders that were added after this one add their entries to the bill or replace
    ///   those with the same number, because they are for changes. Entries of a change order
    ///   that is not approved are left out.
    /// - A call order has no prices and texts. They come from the last time contract in the
    ///   package, or else from the last order.
    /// - The invoices in the package become the
    ///   [`previous_invoices`](Invoice::previous_invoices).
    /// - A discount that is an amount becomes a percentage of the total, with six decimals, so
    ///   that a partial invoice contains only a part of it. The quantities to which a markup
    ///   item applies are reduced to the billed part. An agreed lump sum stays.
    ///
    /// # Errors
    ///
    /// If a quantity determination contains an item that is not in the order, or the version
    /// does not have this kind of document.
    pub fn create_invoice<'a>(
        &self,
        order: &Document,
        quantity_determinations: impl IntoIterator<Item = &'a Document>,
        version: Option<Version>,
    ) -> Created {
        let work = self.billed_work(order, quantity_determinations, version)?;
        let (mut document, changes) = create(work, DocumentKind::Invoice, version)?;
        let earlier = self.of_kind(|kind| kind == DocumentKind::Invoice);
        let earlier: Vec<_> = earlier.map(previous_invoice).collect();
        if !earlier.is_empty() {
            let invoice = document.invoice.get_or_insert_default();
            invoice.previous_invoices = earlier;
        }
        Ok((document, changes))
    }

    /// Creates the supplement to an electronic invoice of another format, such as
    /// `XRechnung`. Its bill is that of [`create_invoice`](Self::create_invoice).
    ///
    /// # Errors
    ///
    /// The same as for an invoice.
    pub fn create_invoice_supplement<'a>(
        &self,
        order: &Document,
        quantity_determinations: impl IntoIterator<Item = &'a Document>,
        version: Option<Version>,
    ) -> Created {
        let work = self.billed_work(order, quantity_determinations, version)?;
        create(work, DocumentKind::InvoiceSupplement, version)
    }

    /// Creates a price inquiry of a trade business from another document of the trade.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_price_inquiry(&self, source: &Document, version: Option<Version>) -> Created {
        create(source.clone(), DocumentKind::PriceInquiry, version)
    }

    /// Creates the quotation for a price inquiry. The caller sets the prices.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_quotation(&self, inquiry: &Document, version: Option<Version>) -> Created {
        create(inquiry.clone(), DocumentKind::Quotation, version)
    }

    /// Creates a purchase order from a quotation.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_purchase_order(&self, quotation: &Document, version: Option<Version>) -> Created {
        create(quotation.clone(), DocumentKind::PurchaseOrder, version)
    }

    /// Creates the confirmation of a purchase order.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_purchase_order_confirmation(
        &self,
        purchase_order: &Document,
        version: Option<Version>,
    ) -> Created {
        let kind = DocumentKind::PurchaseOrderConfirmation;
        create(purchase_order.clone(), kind, version)
    }

    /// Compares the prices of all bids in the package, and those of the last cost estimate,
    /// item by item.
    ///
    /// The amounts are those of each document. Bids for something else, such as a change
    /// order, belong in another package for this.
    #[must_use]
    pub fn compare_bids(&self) -> PriceComparison {
        let is_tender = |kind| {
            matches!(
                kind,
                DocumentKind::Tender | DocumentKind::TimeContractTender
            )
        };
        let estimates = self.of_kind(|kind| kind == DocumentKind::CostEstimate);
        let offers = (estimates.last().into_iter()).chain(self.of_kind(DocumentKind::is_bid));
        PriceComparison::of(self.of_kind(is_tender), &offers.collect::<Vec<_>>())
    }

    /// The documents of some kinds, oldest first.
    fn of_kind(
        &self,
        is_wanted: impl Fn(DocumentKind) -> bool,
    ) -> impl DoubleEndedIterator<Item = &Document> {
        let documents = self.documents.iter().map(AsRef::as_ref);
        documents.filter(move |it: &&Document| is_wanted(it.kind))
    }

    /// The tender with the answers of a bid. Any other document is complete by itself, and so
    /// is a bid without a tender in the package, as far as possible.
    fn with_tender(&self, bid: &Document) -> Result<Document, Error> {
        let wanted = match bid.kind {
            DocumentKind::TimeContractBid => DocumentKind::TimeContractTender,
            kind if kind.is_bid() => DocumentKind::Tender,
            _ => return Ok(bid.clone()),
        };
        let mut problem = None;
        for tender in self.of_kind(|kind| kind == wanted).rev() {
            let mut document = tender.clone();
            match document.join(bid) {
                Ok(()) => return Ok(document),
                Err(error) => problem = problem.or(Some(error)),
            }
        }
        problem.map_or_else(|| Ok(bid.clone()), Err)
    }

    /// The bill for an invoice, before anything is left out.
    fn billed_work<'a>(
        &self,
        order: &Document,
        quantity_determinations: impl IntoIterator<Item = &'a Document>,
        version: Option<Version>,
    ) -> Result<Document, Error> {
        let mut document = order.clone();
        if order.kind == DocumentKind::CallOrder {
            let contracts = self.of_kind(|kind| kind == DocumentKind::TimeContract);
            let orders = self.of_kind(|kind| kind == DocumentKind::Order);
            if let Some(contract) = contracts.last().or(orders.last()) {
                take_rates(&mut document, contract, version.unwrap_or(order.version))?;
            }
        } else {
            let later = self
                .documents
                .iter()
                .skip_while(|it| ***it != *order)
                .skip(1);
            for change in later.filter(|it| it.kind == DocumentKind::Order) {
                document.join(change)?;
            }
        }
        document.edit(drop_unapproved);
        measure(&mut document, quantity_determinations)?;
        Ok(document)
    }
}

/// Makes a document of the given kind out of another one.
fn create(mut document: Document, kind: DocumentKind, version: Option<Version>) -> Created {
    let changes = document.turn_into(kind, version.unwrap_or(document.version))?;
    Ok((document, changes))
}

/// Gives the items of a call order the prices and texts of the contract to which they refer.
fn take_rates(call: &mut Document, contract: &Document, version: Version) -> Result<(), Error> {
    // In an invoice, the markups of the contract are part of the discounts.
    let (contract, _) = create(contract.clone(), DocumentKind::Invoice, Some(version))?;
    let rates = contract.find_all::<Item>().into_iter();
    let rates: HashMap<_, _> = rates.filter_map(|it| Some((key(it)?, it))).collect();
    call.edit(|it: &mut Item| {
        let number = it.description.as_ref();
        let number = number.and_then(|it| it.catalogue_number.as_deref());
        let rate = number.and_then(|number| rates.get(&without_zeros(number)));
        if let Some(rate) = rate {
            let own = std::mem::take(it);
            *it = Item {
                id: own.id,
                number: own.number,
                index: own.index,
                quantity: own.quantity,
                quantity_determination: own.quantity_determination,
                ..(*rate).clone()
            };
        }
    });
    if let (Some(ours), Some(theirs)) = (&mut call.bill_of_quantities, &contract.bill_of_quantities)
    {
        ours.take_catalogues(&theirs.catalogues);
    }
    Ok(())
}

/// Marks an entry as dropped if it belongs to a change order that is not approved.
fn drop_unapproved(entry: &mut Entry) {
    let (change_order, mark) = match entry {
        Entry::Category(it) => (&it.change_order, &mut it.not_applicable),
        Entry::Item(it) | Entry::Hourly(it) | Entry::Material(it) => {
            (&it.change_order, &mut it.flags.not_applicable)
        }
        Entry::MarkupItem(it) | Entry::ClientMarkup(it) | Entry::ContractorMarkup(it) => {
            (&it.change_order, &mut it.flags.not_applicable)
        }
        Entry::Remark(_) | Entry::PerformanceDescription(_) => return,
    };
    let status = change_order.as_ref().and_then(|it| it.status.as_ref());
    if status.is_some_and(|status| *status != ChangeOrderStatus::Approved) {
        *mark = Some(YesNo::Yes);
    }
}

/// Puts the rows of the quantity determinations into the items, and bills the quantities that
/// follow from them.
fn measure<'a>(
    order: &mut Document,
    quantity_determinations: impl IntoIterator<Item = &'a Document>,
) -> Result<(), Error> {
    let mut documents = quantity_determinations.into_iter().peekable();
    if documents.peek().is_none() {
        return Ok(());
    }
    let mut measured = HashMap::<_, (Known<Number>, Vec<_>)>::new();
    let mut attachments = Vec::new();
    for document in documents {
        for item in document.find_all::<Item>() {
            let Some(own) = &item.quantity_determination else {
                continue;
            };
            // Without a number, the item has no counterpart in the order.
            let (sum, rows) = measured
                .entry(key(item))
                .or_insert((Ok(Number::ZERO), Vec::new()));
            let quantity = number(own.quantity.as_deref()).map(Option::unwrap_or_default);
            *sum = (*sum).and_then(|sum| sum.plus(quantity?));
            rows.extend_from_slice(&own.lines);
        }
        let bill = document.bill_of_quantities.iter();
        attachments.extend(bill.flat_map(|it| it.attachments.iter().cloned()));
    }
    order.edit(|it: &mut Item| {
        let own = key(it).and_then(|key| measured.remove(&Some(key)));
        it.quantity_determination = own.map(|(sum, lines)| {
            Box::new(QuantityDetermination {
                // The calculation replaces it as soon as there are rows for one.
                quantity: sum.ok().map(|sum| sum.to_string().into()),
                lines,
            })
        });
    });
    if let Some(number) = measured.into_keys().next() {
        let number = number.unwrap_or_default();
        let reason = format!("item {number} of the quantity determination is not in the order");
        return Err(Error::new("bill_of_quantities", reason));
    }
    order.edit(|it: &mut Item| {
        it.billed_quantity = match &it.quantity_determination {
            Some(it) => it.quantity.as_deref().cloned(),
            None => Some("0".to_owned()),
        };
    });
    if let Some(bill) = &mut order.bill_of_quantities {
        bill.attachments.extend(attachments);
    }
    Ok(())
}

/// What a later invoice says about this one.
fn previous_invoice(document: &Document) -> Invoice {
    let totals = document.bill_of_quantities.as_ref().map(|it| &it.totals);
    let own = document.invoice.clone().unwrap_or_default();
    Invoice {
        number: own.number,
        date: own.date,
        kind: own.kind,
        total_net: totals
            .and_then(|it| it.total_net.as_ref())
            .map(ToString::to_string),
        vat_amount: totals
            .and_then(|it| it.vat_amount.as_ref())
            .map(ToString::to_string),
        ..Invoice::default()
    }
}

/// By what the items of two documents belong together.
fn key(item: &Item) -> Option<String> {
    item.full_number.as_deref().map(without_zeros)
}

/// A full number without the leading zeros of its parts, which some programs leave out.
fn without_zeros(number: &str) -> String {
    let parts = number
        .split('.')
        .map(|part| match part.trim_start_matches('0') {
            "" => "0",
            part => part,
        });
    parts.collect::<Vec<_>>().join(".")
}
