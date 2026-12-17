//! X83 and X84 to X86 contract award, with the element replacement and totals other routes share.
use crate::Phase;
use crate::{
    AwardData, Diagnostic, Document,
    award::{
        complements::links,
        contract::{Choices, Prices, price},
    },
    rules::text::label,
};
use bigdecimal::BigDecimal;
use std::collections::HashMap;

// --- On the central model ----------------------------------------------------

use super::derive::{self, Edit, Edits, plan};
use crate::generated::central::{self as model_types};
use crate::model::{self as cm, Origin};

/// An element of a document with where it was read.
#[derive(Clone, Copy)]
struct Part<'m> {
    element: model_types::Element<'m>,
    at: Origin,
    // The ID of the bill that holds a `BoQInfo`.
    owner: Option<&'m str>,
}

impl<'m> Part<'m> {
    fn text(self, name: &str) -> Option<&'m str> {
        cm::text(self.element, name)
    }
}

// The bill and category heads and the entries of a model, in document order.
fn parts(root: &model_types::Root) -> (Vec<Part<'_>>, Vec<Part<'_>>, Vec<Part<'_>>) {
    let (mut infos, mut categories, mut entries) = (Vec::new(), Vec::new(), Vec::new());
    let (name, element) = root.element();
    cm::walk(name, element, &mut |trail| {
        let Some(&(_, element)) = trail.last() else {
            return;
        };
        let part = |owner| Part {
            element,
            at: element.at(),
            owner,
        };
        match element {
            model_types::Element::BoQInfo(_) => {
                let bill = trail.iter().rev().find_map(|&(_, e)| match e {
                    model_types::Element::BoQ(b) => b.id.as_deref(),
                    _ => None,
                });
                infos.push(part(bill));
            }
            model_types::Element::BoQCtgy(_) => categories.push(part(None)),
            model_types::Element::Item(_) | model_types::Element::MarkupItem(_) => {
                entries.push(part(None));
            }
            _ => {}
        }
    });
    (infos, categories, entries)
}

// The bidder's text complements below an element, by their label.
fn bidder_gaps(element: model_types::Element<'_>) -> Vec<(String, &model_types::TextComplement)> {
    let mut out = Vec::new();
    cm::walk("", element, &mut |trail| {
        if let Some(&(_, model_types::Element::TextComplement(t))) = trail.last()
            && t.kind.as_deref() == Some("Bidder")
            && let Some(id) = &t.mark_lbl
        {
            let (negative, digits) = label(id.lexical());
            out.push((format!("{negative}{digits}"), t));
        }
    });
    out
}

// The IDs of the items within a category.
fn item_ids(element: model_types::Element<'_>) -> Vec<String> {
    let mut ids = Vec::new();
    cm::walk("", element, &mut |trail| {
        if let Some(&(_, model_types::Element::Item(item))) = trail.last()
            && let Some(id) = &item.id
        {
            ids.push(id.clone());
        }
    });
    ids
}

// The text complements of the request that the bid answers.
fn answer_complements<'m>(
    work: &mut Award<'_, 'm>,
    request: &crate::award::Award<'_>,
    offer: &crate::award::Award<'_>,
    request_root: &'m model_types::Root,
    reply_root: &'m model_types::Root,
) {
    if offer.passages.is_empty() {
        return;
    }
    let prompts = complements_at(request_root);
    let answers = complements_at(reply_root);
    for link in links(&request.passages, &offer.passages) {
        let Some(&answer) = link.target.and_then(|at| answers.get(&at)) else {
            continue;
        };
        if answer.empty.is_some() {
            continue;
        }
        if let Some(&gap) = prompts.get(&link.source) {
            work.answer(gap, answer);
        }
    }
}

// All text complements of a model by their source offset.
fn complements_at(root: &model_types::Root) -> HashMap<usize, &model_types::TextComplement> {
    let mut out = HashMap::new();
    let (name, element) = root.element();
    cm::walk(name, element, &mut |trail| {
        if let Some(&(_, model_types::Element::TextComplement(t))) = trail.last()
            && let Some(at) = t.at.offset()
        {
            out.insert(at, t);
        }
    });
    out
}

struct Award<'a, 'm> {
    source: &'a Document,
    route: &'static super::Transition,
    data: &'a AwardData,
    edits: Edits<'m>,
    open: Vec<Diagnostic>,
}

impl<'m> Award<'_, 'm> {
    fn error(&self, at: Origin, code: &'static str, message: &str) -> Diagnostic {
        self.source.at(crate::At::of(at), code, message.to_owned())
    }

    fn copies(&mut self, at: Origin, kind: &str, from: model_types::Element<'m>) {
        for &key in self.route.transfer.copies(kind) {
            plan(&mut self.edits, at, Edit::Copy(from, key));
        }
    }

    // GAEB 3.1 §4.3 D84/D86, 3.2–3.4 §3.3 X84/X86 and tgTextComplement.
    fn answer(
        &mut self,
        gap: &'m model_types::TextComplement,
        reply: &'m model_types::TextComplement,
    ) {
        let (gap_element, reply_element) = (
            model_types::Element::TextComplement(gap),
            model_types::Element::TextComplement(reply),
        );
        let mut copied = false;
        for &tag in self.route.transfer.copies("TextComplement") {
            if cm::has(reply_element, tag) {
                plan(&mut self.edits, gap.at, Edit::Copy(reply_element, tag));
                copied = true;
            } else if cm::has(gap_element, tag) {
                plan(&mut self.edits, gap.at, Edit::Remove(tag));
            }
        }
        // tgTextComplement: Empty=Yes marks a placeholder; an answer fills it.
        if copied {
            plan(&mut self.edits, gap.at, Edit::Set("@Empty", None));
        }
    }

    // GAEB 3.1 DA84 and 3.2–3.4 §3.3. Keep the invitation's caption
    // and tail and fill only the bidder's requested gap.
    fn complements(&mut self, item: model_types::Element<'m>, response: model_types::Element<'m>) {
        let descriptions = |e: model_types::Element<'m>| {
            let mut found = Vec::new();
            e.children(&mut |name, child| {
                if name == "Description" {
                    found.extend(bidder_gaps(child));
                }
            });
            found
        };
        let replies: HashMap<_, _> = descriptions(response).into_iter().collect();
        for (label, gap) in descriptions(item) {
            if let Some(&reply) = replies.get(&label)
                && reply.empty.is_none()
            {
                self.answer(gap, reply);
            }
        }
    }

    fn offered(&mut self, request: Part<'m>, response: model_types::Element<'m>, kind: &str) {
        self.copies(request.at, kind, response);
        if cm::has(request.element, "QtyTBD") {
            plan(&mut self.edits, request.at, Edit::Copy(response, "Qty"));
            plan(
                &mut self.edits,
                request.at,
                Edit::Copy(response, "QtyDeterm"),
            );
        }
    }

    fn detail(&mut self, item: Part<'m>, reply: Part<'m>) {
        let kind = match item.element {
            model_types::Element::MarkupItem(_) => "MarkupItem",
            _ => "Item",
        };
        self.offered(item, reply.element, kind);
        self.complements(item.element, reply.element);
        // tgSubDNo is a positive integer up to 99. Preserve the request's spelling.
        let subs = |e: model_types::Element<'m>| {
            let mut found = Vec::new();
            cm::walk("", e, &mut |trail| {
                if let Some(&(_, model_types::Element::SubDescr(s))) = trail.last() {
                    found.push(s);
                }
            });
            found
        };
        let number = |s: &model_types::SubDescr| {
            cm::text(model_types::Element::SubDescr(s), "SubDNo")?
                .trim()
                .parse::<u8>()
                .ok()
        };
        let replies: HashMap<_, _> = subs(reply.element)
            .into_iter()
            .filter_map(|s| Some((number(s)?, s)))
            .collect();
        for part in subs(item.element) {
            if let Some(&other) = number(part).and_then(|n| replies.get(&n)) {
                let request = Part {
                    element: model_types::Element::SubDescr(part),
                    at: part.at,
                    owner: None,
                };
                let response = model_types::Element::SubDescr(other);
                self.offered(request, response, "SubDescr");
                self.complements(request.element, response);
            }
        }
    }

    fn supplement_status(
        &mut self,
        node: Part<'m>,
        choices: &mut Choices,
    ) -> Result<(), Diagnostic> {
        let Some(number) = node.text("CONo").and_then(|n| n.trim().parse::<u16>().ok()) else {
            return Ok(());
        };
        if crate::bill::SupplementNumber::new(number).is_none() {
            return Ok(());
        }
        let id = match node.element {
            model_types::Element::BoQInfo(_) => node.owner,
            element => cm::attribute(element, "ID"),
        }
        .ok_or_else(|| self.error(node.at, "phase.id", "missing supplement ID"))?;
        let status = choices
            .supplement(self.data, id.trim(), node.at.start())
            .map_err(|issue| self.source.diagnostic(issue))?;
        plan(
            &mut self.edits,
            node.at,
            Edit::Set("COStatus", status.map(str::to_owned)),
        );
        Ok(())
    }

    fn execution(
        &mut self,
        node: Part<'m>,
        choices: &mut Choices,
    ) -> Result<Option<bool>, Diagnostic> {
        self.supplement_status(node, choices)?;
        let (group, serial) = if matches!(node.element, model_types::Element::BoQCtgy(_)) {
            ("ALNBGroupNo", "ALNBSerNo")
        } else {
            ("ALNGroupNo", "ALNSerNo")
        };
        let at = node.at.start();
        let mut include = Some(true);
        if let Some(id) = node.text(group) {
            let value = node
                .text(serial)
                .unwrap_or("0")
                .parse::<u16>()
                .map_err(|_| {
                    self.error(node.at, "phase.alternative", "invalid execution serial")
                })?;
            include = choices.alternative(self.data, id, value, at);
            let status = match (value, include) {
                (0, Some(false)) => Some("BasReject"),
                (1.., Some(true)) => Some("AltAccept"),
                _ => None,
            };
            plan(
                &mut self.edits,
                node.at,
                Edit::Set("Accepted", status.map(str::to_owned)),
            );
        }
        if cm::has(node.element, "Provis") {
            let id = cm::attribute(node.element, "ID")
                .ok_or_else(|| self.error(node.at, "phase.id", "missing provisional item ID"))?;
            let decision = choices.provisional(self.data, id, at);
            plan(
                &mut self.edits,
                node.at,
                Edit::Set(
                    "ProvisAccpt",
                    decision.map(|yes| if yes { "Yes" } else { "No" }.to_owned()),
                ),
            );
            include = include.zip(decision).map(|(a, b)| a && b);
        }
        Ok(include)
    }

    // An amount the offer states keeps its spelling when it is the computed one.
    fn amount(
        &mut self,
        item: Part<'m>,
        reply: Part<'m>,
        key: &'static str,
        expected: Option<&BigDecimal>,
    ) -> Result<(), Diagnostic> {
        if let Some(value) = expected {
            derive::representable(self.source, item.at, key, value)?;
        }
        let offered = reply.text(key).and_then(crate::Decimal::parse);
        let edit = if expected.is_some() && offered.as_ref().map(crate::Decimal::value) == expected
        {
            Edit::Copy(reply.element, key)
        } else {
            Edit::Set(key, expected.map(BigDecimal::to_plain_string))
        };
        plan(&mut self.edits, item.at, edit);
        Ok(())
    }

    // GAEB 3.1 §4.3, 3.2–3.4 §3.3, X86 tgAwardInfo and tgOWN.
    fn header(
        &mut self,
        request: &'m model_types::Award,
        response: &'m model_types::Award,
        target: crate::generated::schemas::Xsd,
    ) -> Result<(), Diagnostic> {
        let at = request.at;
        let response_element = model_types::Element::Award(response);
        self.copies(at, "Award", response_element);
        if response.ctr.is_none() {
            let missing = self.error(at, "phase.bidder", "missing selected contractor");
            self.open.push(missing);
            plan(&mut self.edits, at, Edit::Remove("CTR"));
        }
        let info = request.award_info.as_deref();
        let place = info.map_or(at, |i| i.at);
        let number = self
            .data
            .contract_number
            .as_deref()
            .filter(|v| !v.trim().is_empty());
        let issued = self
            .data
            .contract_date
            .as_deref()
            .filter(|v| !v.trim().is_empty());
        if issued.is_some_and(|v| !super::calendar(v))
            || number.is_some_and(|s| s.chars().count() > 20)
        {
            return Err(self.error(place, "phase.contract", "invalid contract date or number"));
        }
        let mut fields = Vec::new();
        for (key, value) in [("ContrNo", number), ("ContrDate", issued)] {
            if value.is_none() {
                let missing =
                    self.error(place, "phase.contract", &format!("missing AwardInfo/{key}"));
                self.open.push(missing);
            }
            fields.push(Edit::Set(key, value.map(str::to_owned)));
        }
        if let Some(info) = info {
            for edit in fields {
                plan(&mut self.edits, info.at, edit);
            }
            if let Some(offer) = response.award_info.as_deref() {
                self.copies(info.at, "AwardInfo", model_types::Element::AwardInfo(offer));
            }
        } else {
            plan(
                &mut self.edits,
                at,
                Edit::Copy(response_element, "AwardInfo"),
            );
            plan(&mut self.edits, at, Edit::Child("AwardInfo", fields));
        }
        self.owner(request, target)
    }

    fn owner(
        &mut self,
        request: &'m model_types::Award,
        target: crate::generated::schemas::Xsd,
    ) -> Result<(), Diagnostic> {
        let own = request.own.as_deref();
        if own.and_then(|o| o.address.as_ref()).is_some() {
            if self.data.owner.is_some() {
                return Err(self.error(
                    request.at,
                    "phase.owner",
                    "existing authority address cannot be replaced",
                ));
            }
            return Ok(());
        }
        let Some(owner) = &self.data.owner else {
            if derive::award_requires(target, "OWN") {
                let missing = self.error(
                    own.map_or(request.at, |o| o.at),
                    "phase.owner",
                    "missing contracting authority address",
                );
                self.open.push(missing);
            }
            return Ok(());
        };
        let mut address = Vec::new();
        for (key, value) in [
            ("Name1", &owner.name),
            ("Street", &owner.street),
            ("PCode", &owner.postal_code),
            ("City", &owner.city),
        ] {
            if value.trim().is_empty() {
                let missing = self.error(
                    request.at,
                    "phase.owner",
                    &format!("missing OWN/Address/{key}"),
                );
                self.open.push(missing);
            } else {
                address.push(Edit::Set(key, Some(value.clone())));
            }
        }
        let address = Edit::Child("Address", address);
        match own {
            Some(own) => plan(&mut self.edits, own.at, address),
            None => plan(
                &mut self.edits,
                request.at,
                Edit::Child("OWN", vec![address]),
            ),
        }
        Ok(())
    }
}

impl Document {
    // GAEB 3.1 §4.3, 3.2–3.4 §3.3: the X86 contract of an X83 and the
    // selected X84 or X85.
    pub(super) fn contract(
        &self,
        route: &'static super::Transition,
        data: &crate::IssueData<'_>,
        bid: &Document,
        award: &AwardData,
    ) -> Result<super::Derivation, Diagnostic> {
        let mut derive = derive::Derive::new(self, route, data)?;
        derive.keep_key()?;
        if self.identified()?.version != bid.identified()?.version {
            return Err(Diagnostic::at(
                "phase.edition",
                "invitation and offer must have the same version",
                "/GAEB",
                None,
            ));
        }
        let missing = |doc: &Document| {
            doc.source()
                .error(crate::At::from(0), "gaeb.missing", "missing Award")
        };
        let request_root = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        let reply_root = bid
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        let request_award = request_root
            .gaeb()
            .and_then(|g| g.award.as_deref())
            .ok_or_else(|| missing(self))?;
        let reply_award = reply_root
            .gaeb()
            .and_then(|g| g.award.as_deref())
            .ok_or_else(|| missing(bid))?;
        let mut work = Award {
            source: self,
            route,
            data: award,
            edits: Edits::new(),
            open: Vec::new(),
        };
        work.header(request_award, reply_award, derive.target)?;
        // GAEB §4.6.3 and tgCOInfo: item decisions take precedence. No collective
        // status or award date is implied by an earlier invitation.
        let (name, element) = request_root.element();
        let mut infos = Vec::new();
        cm::walk(name, element, &mut |trail| {
            if let Some(&(_, model_types::Element::COInfo(info))) = trail.last() {
                infos.push(info.at);
            }
        });
        for at in infos {
            plan(
                &mut work.edits,
                at,
                Edit::Set("COPhase", Some("SupplAgree".to_owned())),
            );
            plan(&mut work.edits, at, Edit::Set("COStatus", None));
            plan(&mut work.edits, at, Edit::Set("CODate", None));
        }
        self.valuation(&mut work, request_root, reply_root, bid)?;
        let Award { edits, open, .. } = work;
        derive.open.extend(open);
        derive.transfer();
        derive.edit(edits);
        derive.header(None, None)?;
        derive.award_phase()?;
        derive.finish()
    }

    fn valuation<'m>(
        &self,
        work: &mut Award<'_, 'm>,
        request_root: &'m model_types::Root,
        reply_root: &'m model_types::Root,
        bid: &Document,
    ) -> Result<(), Diagnostic> {
        let mut request = self.bid_model(Phase::X83)?;
        let offer = &bid.bid_model(bid.identified()?.phase)?;
        answer_complements(work, &request, offer, request_root, reply_root);
        let mut choices = Choices::default();
        let (request_infos, request_categories, request_entries) = parts(request_root);
        let (reply_infos, reply_categories, reply_entries) = parts(reply_root);
        let mut categories = Vec::new();
        for (category, response) in request_infos
            .into_iter()
            .chain(request_categories)
            .zip(reply_infos.into_iter().chain(reply_categories))
        {
            let include = work.execution(category, &mut choices)? == Some(true)
                && category.text("NotApplBoQ") != Some("Yes");
            if !include {
                request.omitted.extend(item_ids(category.element));
            }
            categories.push((category, response, include));
        }
        for ((item, reply), position) in request_entries
            .iter()
            .zip(&reply_entries)
            .zip(&mut request.positions)
        {
            work.detail(*item, *reply);
            if reply.text("AlterBidStatus") == Some("N/A") {
                work.supplement_status(*item, &mut choices)?;
                position.unit_only = true;
                continue;
            }
            let include = work.execution(*item, &mut choices)?;
            position.unit_only = include != Some(true);
        }
        let diagnostic = |i: crate::rules::Issue| self.diagnostic(i);
        choices
            .check(work.data, request.offset)
            .map_err(diagnostic)?;
        let complete = choices.prices_known();
        let open = std::mem::take(&mut choices.open);
        work.open.extend(self.report(open));
        let mut prices = price(&request, offer);
        for (((item, reply), position), line) in request_entries
            .iter()
            .zip(&reply_entries)
            .zip(&request.positions)
            .zip(&prices.lines)
        {
            if position.markup.is_some() && !complete {
                continue;
            }
            work.amount(*item, *reply, "IT", line.total.as_ref())?;
            if let Some(base) = &line.basis {
                work.amount(*item, *reply, "ITMarkup", Some(base))?;
            }
            if line.total.is_none() && !position.unit_only && !position.item.facts.status.cancelled
            {
                let missing = work.error(item.at, "phase.price", "missing offered amount");
                work.open.push(missing);
            }
        }
        if complete {
            self.close_sections(work, request_root, bid, &mut prices, categories)?;
        }
        Ok(())
    }

    // GAEB 3.2 §4.6.16, 3.3–3.4 §4.6.17: the totals of every category,
    // innermost first, from the prices of the bid.
    fn close_sections<'m>(
        &self,
        work: &mut Award<'_, 'm>,
        request_root: &'m model_types::Root,
        bid: &Document,
        prices: &mut Prices,
        categories: Vec<(Part<'m>, Part<'m>, bool)>,
    ) -> Result<(), Diagnostic> {
        let sections = derive::sections(request_root, self)?;
        let paths: HashMap<_, _> = sections
            .iter()
            .filter_map(|s| Some((s.at.offset()?, s.path.clone())))
            .collect();
        for (category, response, include) in categories.into_iter().rev() {
            let path = category
                .at
                .offset()
                .and_then(|at| paths.get(&at).cloned())
                .unwrap_or_default();
            let stated = crate::translator::boq::totals(response.element);
            let change = derive::adjustment(bid, stated)?;
            let sums = prices.close(path, include, change.as_ref());
            if sums.is_some() && stated.is_some() {
                plan(
                    &mut work.edits,
                    category.at,
                    Edit::Copy(response.element, "Totals"),
                );
            }
            let own = crate::translator::boq::totals(category.element);
            let basis = if sums.is_some() { stated } else { own };
            if let Some(edit) = derive::totals(self, category.at, basis, sums.as_ref())? {
                plan(&mut work.edits, category.at, edit);
            }
        }
        Ok(())
    }
}
