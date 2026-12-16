//! X83 to X93 price inquiry for selected supplier articles.
use super::{Derivation, Input, Node, Writer, contract::items, field, member};
use crate::{
    Decimal, Diagnostic, Inquiry, IssueData,
    order::inquiry::Article,
    translator::{
        error,
        fields::{text, token},
    },
};
use std::fmt::Write;

impl crate::Translated<'_, crate::Award> {
    /// Request prices for explicitly selected X83 supplier articles in X93.
    ///
    /// # Errors
    /// Rejects ambiguous or unknown article selections and invalid issuer data.
    pub fn prepare_inquiry(
        &self,
        data: &IssueData<'_>,
        inquiry: &Inquiry,
    ) -> Result<Derivation, crate::Error> {
        self.source
            .transfer(crate::transition::INQUIRY, data, Input::Inquiry(inquiry))
    }
}

fn articles(root: Node<'_, '_>) -> impl Iterator<Item = Article> {
    let ns = root.tag_name().namespace().unwrap_or_default();
    member(root, "Award")
        .and_then(|a| member(a, "BoQ"))
        .into_iter()
        .flat_map(items)
        .filter_map(|item| Some((token(item.attribute("ID")?), member(item, "Product")?)))
        .flat_map(move |(id, product)| {
            product
                .children()
                .filter(move |n| n.has_tag_name((ns, "Article")))
                .enumerate()
                .map(move |(index, article)| Article {
                    key: (id.to_owned(), index),
                    offset: article.range().start,
                    number: text(article, "ArtNo").filter(|s| !s.trim().is_empty()),
                    quantity: text(article, "Qty").and_then(|q| Decimal::parse(&q)),
                    unit: text(article, "QU").filter(|s| !s.trim().is_empty()),
                })
        })
}

fn order(number: Option<&str>, materials: &[Article]) -> String {
    let mut xml = String::from("<Order><DP>93</DP><OrderInfo><Inquiry>project-inquires</Inquiry>");
    if let Some(value) = number {
        field(&mut xml, "InquiryNo", value);
    }
    xml.push_str("</OrderInfo>");
    for (i, article) in materials.iter().enumerate() {
        let _ = write!(xml, r#"<OrderItem ID="material{}">"#, i.saturating_add(1));
        for (name, value) in [
            ("ArtNo", article.number.as_deref()),
            ("Qty", article.quantity.as_ref().map(Decimal::lexical)),
            ("QU", article.unit.as_deref()),
        ] {
            if let Some(value) = value {
                field(&mut xml, name, value);
            }
        }
        xml.push_str("</OrderItem>");
    }
    xml.push_str("</Order>");
    xml
}

impl<'a> Writer<'a> {
    pub(super) fn inquiry(&mut self, root: Node<'a, 'a>, data: &Inquiry) -> Result<(), Diagnostic> {
        if self.data.boq_id.is_some() {
            return Err(error(root, "phase.input", "an inquiry has no BoQID"));
        }
        let diagnostic =
            |d: crate::order::Mismatch| self.source.located(d.offset, d.code, d.message.into());
        let selection = data.select(articles(root)).map_err(diagnostic)?;
        self.open.extend(selection.open.into_iter().map(diagnostic));
        // GAEB 3.1 Order tgPrjInfo uses shorter identifiers than Award.
        if let Some(project) = member(root, "PrjInfo")
            && let Some(shape) = self.target.root.child("PrjInfo")
        {
            for (name, field) in shape.elements() {
                if let Some(limit) = field.max_length()
                    && let Some(value) = member(project, name)
                    && super::scalar(value).is_some_and(|s| s.chars().count() > limit)
                {
                    self.open.push(error(
                        value,
                        "phase.project",
                        "project field exceeds Order tgPrjInfo limit",
                    ));
                    self.skipped.insert(value);
                }
            }
        }
        self.replace(root, "AddText", None);
        self.generated(
            root,
            "Order",
            order(data.number.as_deref(), &selection.materials),
        );
        Ok(())
    }
}
