//! Writes the central model as GAEB XML.
//!
//! Elements are written in the order the XSD requires, following the rules of
//! Canonical XML 1.0 as far as possible.

use crate::model::{BillOfQuantities, Category, Content, GaebDocument, Item, Phase, Version};
use crate::xml::Writer;

/// Writes a document as GAEB XML in its version and phase.
#[must_use]
pub fn write_string(document: &GaebDocument) -> String {
    let mut w = Writer::default();
    let namespace = namespace(document.version, document.phase);
    w.element("GAEB", Some(&namespace), &[], |w| {
        w.element("GAEBInfo", None, &[], |w| {
            let creation = &document.creation;
            w.text_element("Version", Some(document.version.as_str()));
            w.text_element("VersDate", document.edition.as_deref());
            w.text_element("Date", creation.date.as_deref());
            w.text_element("Time", creation.time.as_deref());
            w.text_element("ProgSystem", creation.software.as_deref());
            w.text_element("ProgName", creation.converter.as_deref());
        });
        w.element("PrjInfo", None, &[], |w| {
            let project = &document.project;
            w.text_element("NamePrj", project.name.as_deref());
            w.text_element("LblPrj", project.title.as_deref());
            w.text_element("Cur", project.currency.as_deref());
        });
        w.element("Award", None, &[], |w| {
            w.text_element("DP", Some(document.phase.code()));
            if let Some(boq) = &document.bill_of_quantities {
                write_bill_of_quantities(w, boq);
            }
        });
    });
    w.finish()
}

/// The XML namespace of a version and phase.
fn namespace(version: Version, phase: Phase) -> String {
    match version {
        Version::V3_1 => "http://www.gaeb.de/GAEB_DA_XML/200407".to_owned(),
        _ => format!(
            "http://www.gaeb.de/GAEB_DA_XML/DA{}/{}",
            phase.code(),
            version.as_str()
        ),
    }
}

fn write_bill_of_quantities(w: &mut Writer, boq: &BillOfQuantities) {
    w.element("BoQ", None, &[("ID", boq.id.as_deref())], |w| {
        w.element("BoQInfo", None, &[], |w| {
            w.text_element("Name", boq.name.as_deref());
            w.text_element("LblBoQ", boq.title.as_deref());
        });
        write_content(w, &boq.content);
    });
}

fn write_content(w: &mut Writer, content: &Content) {
    w.element("BoQBody", None, &[], |w| match content {
        Content::Categories(categories) => {
            for category in categories {
                write_category(w, category);
            }
        }
        Content::Items(items) => w.element("Itemlist", None, &[], |w| {
            for item in items {
                write_item(w, item);
            }
        }),
    });
}

fn write_category(w: &mut Writer, category: &Category) {
    let attributes = [
        ("ID", category.id.as_deref()),
        ("RNoPart", Some(category.number.as_str())),
    ];
    w.element("BoQCtgy", None, &attributes, |w| {
        write_content(w, &category.content);
    });
}

fn write_item(w: &mut Writer, item: &Item) {
    let attributes = [
        ("ID", item.id.as_deref()),
        ("RNoPart", Some(item.number.as_str())),
    ];
    w.element("Item", None, &attributes, |w| {
        w.text_element(
            "Qty",
            item.quantity.as_ref().map(crate::model::Decimal::as_str),
        );
        w.text_element("QU", item.unit.as_deref());
    });
}
