//! All documents about one bill of quantities, and the documents that follow from them.
//!
//! The module `transform` changes a document and joins two of them. Only this module knows
//! which documents belong together, and who gets what from whom.

mod comparison;

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

pub use comparison::{ComparedItem, Offer, OfferedPrice, PriceComparison};

use crate::Error;
use crate::calc::{Known, Number, Unknown, number};
use crate::format::without_zeros;
use crate::model::{
    BillOfQuantities, Content, Description, Document, DocumentKind, Entry, Invoice, Item,
    MarkupItem, QuantityDetermination, QuantityDeterminationLine, Version, YesNo,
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
/// - [`Document::creation`] keeps the date and the time but loses the names of the programs if
///   the version or kind changes. The caller sets all of it.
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
/// # Change orders
///
/// The orders that were added after an order are for changes (Nachträge). A quantity
/// determination, a call order and an invoice for the first one also contain their entries.
/// An entry with the same number replaces the old one. The first order has to be in the
/// package as it is: a changed copy is another document, without later orders.
///
/// - Entries of a change order whose status is not `Approved` are left out. Without a status
///   of its own, an entry has that of its category or bill.
/// - Each order has its own VAT rate, discounts and lump sums. The items therefore get the
///   rate, and the discounts and lump sums of bills and categories in percent.
///
/// # Examples
///
/// ```
/// use bimrails_gaeb::{Document, Error, WorkPackage};
///
/// /// The invoice for an order, a later one for a change, and the work done so far.
/// fn invoice(order: &[u8], change: &[u8], measured: &[u8]) -> Result<Document, Error> {
///     let mut package = WorkPackage::default();
///     let order = package.add(Document::from_xml(order)?);
///     package.add(Document::from_xml(change)?);
///     let measured = Document::from_xml(measured)?;
///     let (invoice, _changes) = package.create_invoice(&order, [&measured], None)?;
///     Ok(invoice)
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
    /// bid, entries can also be modified or new, and those that are dropped or missing are not in
    /// the order. If there are several tenders, such as one for each change order, it is the last
    /// one with all entries that the bid answers.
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
    /// those of the contract and have no prices. Changes of the contract are part of it, as
    /// described at [`WorkPackage`].
    ///
    /// The caller sets the ordered quantities and removes what is not ordered. If this
    /// happens before, in a copy of the contract, it can mark the other entries as dropped.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_call_order(&self, contract: &Document, version: Option<Version>) -> Created {
        create(
            self.ordered_work(contract)?,
            DocumentKind::CallOrder,
            version,
        )
    }

    /// Creates a quantity determination from an order and the later ones for changes, for the
    /// rows of the measurements.
    ///
    /// # Errors
    ///
    /// If the version does not have this kind of document.
    pub fn create_quantity_determination(
        &self,
        order: &Document,
        version: Option<Version>,
    ) -> Created {
        let kind = DocumentKind::QuantityDetermination;
        create(self.ordered_work(order)?, kind, version)
    }

    /// Creates an invoice for an order, or for a call order.
    ///
    /// - The billed quantity of an item follows from the rows of all given quantity
    ///   determinations, oldest first, because a row can refer to one of an earlier file.
    ///   Quantities that are given without rows are added. It is 0 if there is neither. Without
    ///   a quantity determination, the caller sets the billed quantities.
    /// - The orders for changes are part of it, as described at [`WorkPackage`].
    /// - The cash discounts (Skonto) of the order apply to the whole invoice, including the
    ///   changes. Those of an order for a change are not used.
    /// - A call order has no prices and texts. They come from the last time contract in the
    ///   package, or else from the first order, with the VAT rate, markups, discounts, cash
    ///   discounts and parties. The discounts become part of those of the items.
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
    /// The tender in the package says which items count, because a bid does not. Bids for
    /// something else, such as a change order, belong in another package for this.
    #[must_use]
    pub fn compare_bids(&self) -> PriceComparison {
        let is_tender = |kind| {
            matches!(
                kind,
                DocumentKind::Tender | DocumentKind::TimeContractTender
            )
        };
        let estimates = self.of_kind(|kind| kind == DocumentKind::CostEstimate);
        let estimates = estimates.last().into_iter().map(Cow::Borrowed);
        let bids = self.of_kind(DocumentKind::is_bid).map(|bid| {
            let document = self.with_tender(bid).map_or(Cow::Borrowed(bid), Cow::Owned);
            (bid.kind, document)
        });
        let offers = estimates.map(|it| (it.kind, it)).chain(bids);
        PriceComparison::of(self.of_kind(is_tender), offers)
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
            match document.join(bid.clone()) {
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
        let mut document = self.ordered_work(order)?;
        if order.kind == DocumentKind::CallOrder {
            let contracts = self.of_kind(|kind| kind == DocumentKind::TimeContract);
            let mut orders = self.of_kind(|kind| kind == DocumentKind::Order);
            if let Some(contract) = contracts.last().or(orders.next()) {
                let contract = self.ordered_work(contract)?;
                take_rates(&mut document, contract, version.unwrap_or(order.version))?;
            }
        }
        measure(&mut document, quantity_determinations)?;
        Ok(document)
    }

    /// An order with the later ones for changes. Entries of a change order that is not
    /// approved are marked as dropped.
    fn ordered_work(&self, order: &Document) -> Result<Document, Error> {
        let mut document = order.clone();
        document.edit(change_orders_to_entries);
        if matches!(
            order.kind,
            DocumentKind::Order | DocumentKind::OrderConfirmation
        ) {
            let later = self.documents.iter().skip_while(|it| ***it != *order);
            for change in later.skip(1).filter(|it| it.kind == DocumentKind::Order) {
                let mut change = Document::clone(change);
                change.edit(change_orders_to_entries);
                document.join(change)?;
            }
        }
        document.edit(drop_unapproved);
        Ok(document)
    }
}

/// Makes a document of the given kind out of another one.
fn create(mut document: Document, kind: DocumentKind, version: Option<Version>) -> Created {
    let changes = document.turn_into(kind, version.unwrap_or(document.version))?;
    Ok((document, changes))
}

/// Gives a call order what only its contract contains: the parties, the VAT rate, the cash
/// discounts, and the prices, markups and texts of the entries to which its own refer.
/// Discounts of the contract become part of those of the items.
fn take_rates(call: &mut Document, mut contract: Document, version: Version) -> Result<(), Error> {
    contract.discounts_to_items();
    contract.rates_to_items();
    // In an invoice, the markups of the contract are part of the discounts, too.
    let (mut contract, _) = create(contract, DocumentKind::Invoice, Some(version))?;
    call.invoice = contract.invoice.take();
    for (ours, theirs) in [
        (&mut call.client, &contract.client),
        (&mut call.contractor, &contract.contractor),
    ] {
        match (ours, theirs) {
            (Some(ours), Some(theirs)) if ours.address.is_none() => {
                ours.address.clone_from(&theirs.address);
            }
            (ours @ None, theirs) => ours.clone_from(theirs),
            _ => {}
        }
    }
    let rates = contract.find_all::<Entry>().into_iter();
    let rates = rates.filter_map(|it| Some((number_key(it.full_number()?), it)));
    let rates: HashMap<_, _> = rates.collect();
    let rate = |description: &Option<Description>| {
        let number = description.as_ref()?.catalogue_number.as_deref()?;
        rates.get(&number_key(number)).copied()
    };
    call.edit(|it: &mut Item| {
        if let Some(Entry::Item(rate)) = rate(&it.description) {
            let own = std::mem::take(it);
            *it = Item {
                id: own.id,
                number: own.number,
                index: own.index,
                quantity: own.quantity,
                quantity_determination: own.quantity_determination,
                ..rate.clone()
            };
        }
    });
    call.edit(|it: &mut MarkupItem| {
        if let Some(Entry::MarkupItem(rate)) = rate(&it.description) {
            let own = std::mem::take(it);
            *it = MarkupItem {
                id: own.id,
                number: own.number,
                index: own.index,
                kind: own.kind,
                marked_quantities: own.marked_quantities,
                ..rate.clone()
            };
        }
    });
    if let (Some(ours), Some(theirs)) = (&mut call.bill_of_quantities, &contract.bill_of_quantities)
    {
        let vat_percent = &mut ours.totals.vat_percent;
        *vat_percent = vat_percent
            .take()
            .or_else(|| theirs.totals.vat_percent.clone());
        ours.take_catalogues(&theirs.catalogues);
    }
    Ok(())
}

/// Gives the entries the change order of the bill or category that they are in. The status of
/// an entry takes precedence.
fn change_orders_to_entries(bill: &mut BillOfQuantities) {
    let mark = bill.change_order.clone().map(Box::new);
    bill.content.hand_down(&mark, &|above, entry| {
        let own = entry.marks_mut()?.0;
        match (&mut *own, above) {
            (Some(own), Some(above)) if own.status.is_none() => {
                own.status.clone_from(&above.status);
            }
            (None, above) => own.clone_from(above),
            _ => {}
        }
        own.clone()
    });
}

/// Marks an entry as dropped if it belongs to a change order that is not approved. A category
/// stays if an entry in it is approved, which [`Document::edit`] visits first.
fn drop_unapproved(entry: &mut Entry) {
    if let Entry::Category(it) = entry {
        let mut entries = it.content.iter().flat_map(Content::entries);
        if entries.any(|it| !it.is_text() && !it.is_dropped()) {
            return;
        }
    }
    if !entry.is_approved()
        && let Some((_, mark)) = entry.marks_mut()
    {
        *mark = Some(YesNo::Yes);
    }
}

/// What the quantity determinations say about an item.
#[derive(Default)]
struct Measured {
    lines: Vec<QuantityDeterminationLine>,
    /// Whether a quantity follows from the lines.
    is_calculated: bool,
    /// The sum of the quantities that are given without a calculation.
    given: Option<Known<Number>>,
    is_billed: bool,
}

/// Puts the rows of the quantity determinations into the items, and bills the quantities that
/// follow from them.
fn measure<'a>(
    order: &mut Document,
    quantity_determinations: impl IntoIterator<Item = &'a Document>,
) -> Result<(), Error> {
    let documents: Vec<_> = quantity_determinations.into_iter().collect();
    if documents.is_empty() {
        return Ok(());
    }
    let mut measured = HashMap::<_, Measured>::new();
    for item in documents.iter().flat_map(|it| it.find_all::<Item>()) {
        let Some(own) = &item.quantity_determination else {
            continue;
        };
        // Without a number, the item has no counterpart in the order.
        let all = measured.entry(key(item)).or_default();
        if own.is_calculated() {
            all.is_calculated = true;
        } else if let Some(quantity) = number(own.quantity.as_deref()).transpose() {
            let sum = all.given.unwrap_or(Ok(Number::ZERO));
            all.given = Some(sum.and_then(|sum| sum.plus(quantity?)));
        }
        all.lines.extend_from_slice(&own.lines);
    }
    order.edit(|it: &mut Item| {
        let own = key(it).and_then(|key| measured.get_mut(&Some(key)));
        it.quantity_determination = own.filter(|it| !it.is_billed).map(|own| {
            own.is_billed = true;
            let given = own.given.and_then(Result::ok);
            Box::new(QuantityDetermination {
                // The calculation replaces it if there are rows for one.
                quantity: given.map(|it| it.to_string().into()),
                lines: std::mem::take(&mut own.lines),
            })
        });
    });
    if let Some((number, _)) = measured.iter().find(|(_, it)| !it.is_billed) {
        let number = number.as_deref().unwrap_or_default();
        let reason = format!("item {number} of the quantity determination is not in the order");
        return Err(Error::new("bill_of_quantities", reason));
    }
    order.edit(|it: &mut Item| {
        it.billed_quantity = match &it.quantity_determination {
            Some(own) => own.quantity.as_deref().cloned(),
            None => Some("0".to_owned()),
        };
        // The files with a calculation do not contain the quantities of the others.
        let own = measured.get(&key(it)).filter(|it| it.is_calculated);
        if let Some(given) = own.and_then(|it| it.given) {
            let all =
                number(it.billed_quantity.as_ref()).and_then(|it| it.ok_or(Unknown)?.plus(given?));
            it.billed_quantity = all.ok().map(|it| it.to_string());
        }
    });
    if let Some(bill) = &mut order.bill_of_quantities {
        for theirs in documents
            .iter()
            .filter_map(|it| it.bill_of_quantities.as_ref())
        {
            bill.take_catalogues(&theirs.catalogues);
        }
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
    item.full_number.as_deref().map(number_key)
}

/// A full number without the leading zeros of its parts, which some programs leave out.
fn number_key(number: &str) -> String {
    let parts: Vec<_> = number.split('.').map(without_zeros).collect();
    parts.join(".")
}
