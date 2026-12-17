//! X83 to X93 price inquiry for selected supplier articles.
use super::{Derivation, Input};
use crate::{Diagnostic, Inquiry, IssueData, order::inquiry::Article, translator::fields::token};

impl crate::Translated<'_, crate::central::Award> {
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

// --- On the central model ----------------------------------------------------

use super::derive::Derive;
use crate::generated::central as c;
use crate::model as cm;
use crate::translator::Document;

fn nonblank(value: Option<&str>) -> Option<String> {
    value.filter(|s| !s.trim().is_empty()).map(str::to_owned)
}

pub(super) fn model_articles(root: &c::Root) -> Vec<Article> {
    let mut out = Vec::new();
    let Some(bill) = root
        .gaeb()
        .and_then(|g| g.award.as_deref())
        .and_then(|a| a.boq.as_deref())
    else {
        return out;
    };
    cm::walk("BoQ", c::Element::BoQ(bill), &mut |trail| {
        let Some(&(_, c::Element::Item(item))) = trail.last() else {
            return;
        };
        let (Some(id), Some(product)) = (item.id.as_deref(), item.product.as_deref()) else {
            return;
        };
        for (index, article) in product.article.iter().enumerate() {
            out.push(Article {
                key: (token(id).to_owned(), index),
                offset: article.at.offset().unwrap_or_default(),
                number: nonblank(article.art_no.as_deref()),
                quantity: article.qty.clone(),
                unit: nonblank(article.qu.as_deref()),
            });
        }
    });
    out
}

fn model_order(number: Option<&str>, materials: &[Article]) -> c::Order {
    c::Order {
        dp: Some("93".to_owned()),
        order_info: Some(Box::new(c::OrderInfo {
            inquiry: Some("project-inquires".to_owned()),
            inquiry_no: number.map(str::to_owned),
            ..Default::default()
        })),
        order_item: materials
            .iter()
            .enumerate()
            .map(|(i, article)| c::OrderItem {
                id: Some(format!("material{}", i.saturating_add(1))),
                art_no: article.number.clone(),
                qty: article.quantity.clone().map(|value| {
                    Box::new(c::OrderItemQty {
                        value: Some(value),
                        ..Default::default()
                    })
                }),
                qu: article.unit.clone().map(|value| {
                    Box::new(c::OrderItemQU {
                        value: Some(value),
                        ..Default::default()
                    })
                }),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

impl Document {
    // GAEB 3.2–3.4 §6: the X93 price inquiry for X83 supplier articles.
    pub(super) fn inquiry(
        &self,
        route: &'static super::Transition,
        data: &IssueData<'_>,
        inquiry: &Inquiry,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = Derive::new(self, route, data)?;
        let source = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        if data.boq_id.is_some() {
            return Err(self.at(
                crate::At::of(source.element().1.at()),
                "phase.input",
                "an inquiry has no BoQID".into(),
            ));
        }
        let diagnostic =
            |d: crate::order::Mismatch| self.located(d.offset, d.code, d.message.into());
        let selection = inquiry
            .select(model_articles(source).into_iter())
            .map_err(diagnostic)?;
        derive
            .open
            .extend(selection.open.into_iter().map(diagnostic));
        derive.transfer();
        if let c::Root::GAEB(gaeb) = &mut derive.model {
            gaeb.add_text.clear();
            gaeb.order = Some(Box::new(model_order(
                inquiry.number.as_deref(),
                &selection.materials,
            )));
        }
        // GAEB 3.1 Order tgPrjInfo uses shorter identifiers than Award.
        let mut to = cm::To::new(derive.target);
        let mut w = crate::xml::Writer::new(derive.target.namespace(), None);
        derive.target.write(&derive.model, &mut to, &mut w);
        let long: Vec<String> = to
            .invalid
            .iter()
            .filter_map(|l| l.path.strip_prefix("/GAEB/PrjInfo/").map(str::to_owned))
            .collect();
        let mut removed = Vec::new();
        if let c::Root::GAEB(gaeb) = &mut derive.model
            && let Some(project) = gaeb.prj_info.as_deref_mut()
            && !long.is_empty()
        {
            let at = project.at;
            let mut names = Vec::new();
            c::Element::PrjInfo(project).values(&mut |name, _| names.push(name));
            for name in names.into_iter().filter(|n| long.iter().any(|l| l == n)) {
                derive.open.push(self.at(
                    crate::At::child(at, name),
                    "phase.project",
                    "project field exceeds Order tgPrjInfo limit".into(),
                ));
                c::ElementMut::PrjInfo(project).set(name, None);
                removed.push(format!("PrjInfo/{name}"));
            }
        }
        for name in &removed {
            derive.cover(&[name]);
        }
        derive.header(None, None)?;
        derive.finish()
    }
}
