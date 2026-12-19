//! Reads GAEB XML into the central model.
//!
//! Reading is lenient: child elements are found by name, their order does not
//! matter, and elements the model does not know are skipped.

use crate::Error;
use crate::model::{
    BillOfQuantities, Category, Content, Creation, Decimal, GaebDocument, Item, Phase, Project,
    Version,
};
use crate::xml::{self, Element};

/// Reads a GAEB XML document.
///
/// # Errors
///
/// Returns an error if the text is not well-formed XML, or if the version,
/// the exchange phase or a number cannot be recognised.
pub fn read_str(text: &str) -> Result<GaebDocument, Error> {
    let root = xml::parse(text)?;
    let info = root.child("GAEBInfo");
    let award = root.child("Award");

    let version_text = info
        .and_then(|i| i.child_text("Version"))
        .unwrap_or_default();
    let version = Version::parse(&version_text).ok_or(Error::UnknownVersion(version_text))?;
    let phase_text = award.and_then(|a| a.child_text("DP")).unwrap_or_default();
    let phase = Phase::parse(&phase_text).ok_or(Error::UnknownPhase(phase_text))?;

    Ok(GaebDocument {
        version,
        edition: info.and_then(|i| i.child_text("VersDate")),
        phase,
        creation: info.map_or_default(read_creation),
        project: root.child("PrjInfo").map_or_default(read_project),
        bill_of_quantities: award
            .and_then(|a| a.child("BoQ"))
            .map(read_bill_of_quantities)
            .transpose()?,
    })
}

fn read_creation(info: &Element) -> Creation {
    Creation {
        date: info.child_text("Date"),
        time: info.child_text("Time"),
        software: info.child_text("ProgSystem"),
        converter: info.child_text("ProgName"),
    }
}

fn read_project(project: &Element) -> Project {
    Project {
        name: project.child_text("NamePrj"),
        title: project.child_text("LblPrj"),
        currency: project.child_text("Cur"),
    }
}

fn read_bill_of_quantities(boq: &Element) -> Result<BillOfQuantities, Error> {
    let info = boq.child("BoQInfo");
    Ok(BillOfQuantities {
        id: boq.attribute("ID"),
        name: info.and_then(|i| i.child_text("Name")),
        title: info.and_then(|i| i.child_text("LblBoQ")),
        content: read_content(boq.child("BoQBody"))?,
    })
}

/// Reads the content of a `BoQBody`: either categories or the items of its
/// item lists.
fn read_content(body: Option<&Element>) -> Result<Content, Error> {
    let Some(body) = body else {
        return Ok(Content::default());
    };
    let categories = body
        .children("BoQCtgy")
        .map(read_category)
        .collect::<Result<Vec<_>, _>>()?;
    if !categories.is_empty() {
        return Ok(Content::Categories(categories));
    }
    let items = body
        .children("Itemlist")
        .flat_map(|list| list.children("Item"))
        .map(read_item)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Content::Items(items))
}

fn read_category(category: &Element) -> Result<Category, Error> {
    Ok(Category {
        id: category.attribute("ID"),
        number: category.attribute("RNoPart").unwrap_or_default(),
        content: read_content(category.child("BoQBody"))?,
    })
}

fn read_item(item: &Element) -> Result<Item, Error> {
    let quantity = item
        .child_text("Qty")
        .map(|text| Decimal::parse(&text).ok_or(Error::InvalidNumber(text)))
        .transpose()?;
    Ok(Item {
        id: item.attribute("ID"),
        number: item.attribute("RNoPart").unwrap_or_default(),
        quantity,
        unit: item.child_text("QU"),
    })
}
