//! X86 to X83 supplement invitation for selected positions and the descriptions they reference.
use super::{Derivation, Input};
use crate::{
    Diagnostic, IssueData,
    award::supplement::{self, FILED, SOURCE, Selection},
    translator::fields::token,
};
use std::collections::{BTreeSet, HashSet};

impl crate::Translated<'_, crate::central::Award> {
    /// Request prices for selected X86 supplement positions, identified by their IDs.
    /// An empty selection leaves the X83 invitation open.
    ///
    /// # Errors
    /// Rejects other phases, unknown IDs, main contract items and broken references.
    pub fn request_supplement(
        &self,
        data: &IssueData<'_>,
        items: &BTreeSet<String>,
    ) -> Result<Derivation, crate::Error> {
        self.source.transfer(
            crate::transition::SUPPLEMENT,
            data,
            Input::Supplement(items),
        )
    }
}

// --- On the central model ----------------------------------------------------

use super::derive::Derive;
use crate::generated::central as c;
use crate::model::{self as cm, Origin};
use crate::translator::Document;

fn number(element: c::Element<'_>) -> Option<crate::bill::SupplementNumber> {
    cm::text(element, "CONo")?
        .trim()
        .parse()
        .ok()
        .and_then(crate::bill::SupplementNumber::new)
}

fn related_model(element: c::Element<'_>, selected: &Selection) -> bool {
    number(element).is_some_and(|n| selected.numbers.contains(&n))
}

impl Document {
    fn at_origin(&self, at: Origin, code: &'static str, message: String) -> Diagnostic {
        self.at(crate::At::of(at), code, message)
    }

    // A referenced description travels with the position. A reference to another
    // position cannot implicitly extend the owner's selection (GAEB tgRefItem).
    fn kept_parts(
        &self,
        root: &c::Root,
        selected: &Selection,
        requested: &BTreeSet<String>,
    ) -> Result<HashSet<Option<usize>>, Diagnostic> {
        let mut keep = HashSet::new();
        let mut descriptions: HashSet<String> = HashSet::new();
        let mut failed = None;
        let mut texts = Vec::new();
        let (name, element) = root.element();
        cm::walk(name, element, &mut |trail| {
            let Some(&(_, element)) = trail.last() else {
                return;
            };
            match element {
                c::Element::PerfDescr(_) => texts.push(trail.to_vec()),
                c::Element::Item(_) | c::Element::MarkupItem(_)
                    if element
                        .at()
                        .offset()
                        .is_some_and(|o| selected.positions.contains(&o)) =>
                {
                    keep.extend(trail.iter().map(|&(_, e)| e.at().offset()));
                    if failed.is_none() {
                        failed = self.references(element, requested, &mut descriptions).err();
                    }
                }
                _ => {}
            }
        });
        if let Some(e) = failed {
            return Err(e);
        }
        for trail in texts {
            let Some(&(_, description)) = trail.last() else {
                continue;
            };
            let named =
                cm::attribute(description, "ID").is_some_and(|id| descriptions.remove(token(id)));
            if named || related_model(description, selected) {
                keep.extend(trail.iter().map(|&(_, e)| e.at().offset()));
            }
        }
        if !descriptions.is_empty() {
            return Err(self.at_origin(
                root.element().1.at(),
                "phase.reference",
                "missing performance description (GAEB tgRefItem)".into(),
            ));
        }
        Ok(keep)
    }

    // GAEB tgRefLotNo: a reference to a lot that is not kept goes with it.
    // X83 tgLotGrp requires a RefLotNo within each retained group.
    fn lot_links(&self, root: &c::Root, parts: &mut Parts) -> Result<(), Diagnostic> {
        let mut failed = None;
        let (name, element) = root.element();
        cm::walk(name, element, &mut |trail| {
            let Some(&(tag, element)) = trail.last() else {
                return;
            };
            match element {
                c::Element::RefBoQCtgy(link) if tag == "RefLotNo" => {
                    match link.id_ref.as_deref().map(token) {
                        Some(id) if parts.lots.contains(id) => {}
                        Some(_) => {
                            parts.skipped.insert(link.at.offset());
                        }
                        None => {
                            failed.get_or_insert(link.at);
                        }
                    }
                }
                c::Element::LotGrp(group)
                    if !group.ref_lot_no.iter().any(|link| {
                        link.id_ref
                            .as_deref()
                            .is_some_and(|id| parts.lots.contains(token(id)))
                    }) =>
                {
                    parts.skipped.insert(group.at.offset());
                }
                _ => {}
            }
        });
        match failed {
            Some(at) => Err(self.at_origin(
                at,
                "phase.reference",
                "missing IDRef (GAEB tgRefItem)".into(),
            )),
            None => Ok(()),
        }
    }

    // The descriptions a selected position refers to, by ID. It may refer
    // to items only within the selection.
    fn references(
        &self,
        position: c::Element<'_>,
        requested: &BTreeSet<String>,
        descriptions: &mut HashSet<String>,
    ) -> Result<(), Diagnostic> {
        let mut links = Vec::new();
        cm::walk("", position, &mut |inner| {
            if let Some(&(tag, c::Element::RefItem(link))) = inner.last() {
                links.push((tag, link));
            }
        });
        for (tag, link) in links {
            let Some(id) = link.id_ref.as_deref().map(token) else {
                return Err(self.at_origin(
                    link.at,
                    "phase.reference",
                    "missing IDRef (GAEB tgRefItem)".into(),
                ));
            };
            match tag {
                "RefPerfNo" => {
                    descriptions.insert(id.to_owned());
                }
                "RefItem" | "RefBaseItem" | "RefRNo" if !requested.contains(id) => {
                    return Err(self.at_origin(
                        link.at,
                        "phase.reference",
                        format!("referenced item is outside the selection ({SOURCE})"),
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }

    // GAEB 3.2–3.4 §§5.1–5.3: the X83 supplement invitation of an X86.
    pub(super) fn supplement(
        &self,
        route: &'static super::Transition,
        data: &IssueData<'_>,
        requested: &BTreeSet<String>,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = Derive::new(self, route, data)?;
        let entries = self
            .central()
            .zip(self.profile())
            .map_or_else(Vec::new, |(root, profile)| {
                crate::bill::section::entries(root, profile.family)
            });
        let selected = supplement::select(entries.into_iter(), requested)
            .map_err(|issue| self.diagnostic(issue))?;
        if !selected.covers(requested) {
            return Err(Diagnostic {
                rule_source: Some(SOURCE),
                ..Diagnostic::unlocated("phase.id", "unknown item ID")
            });
        }
        let root = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        if requested.is_empty() {
            let open = self.at_origin(
                root.element().1.at(),
                "phase.items",
                format!("no supplement positions selected ({SOURCE})"),
            );
            derive.open.push(open);
        }
        let keep = self.kept_parts(root, &selected, requested)?;
        let mut parts = Parts::of(root, &keep, &selected);
        self.lot_links(root, &mut parts)?;
        derive.zero_unselected();
        derive.transfer();
        derive.clear_answers();
        parts.apply(&mut derive.model);
        derive.header(None, None)?;
        derive.award_phase()?;
        derive.finish()
    }
}

// What a supplement keeps of the award, by where it was read.
#[derive(Default)]
struct Parts {
    // The IDs of the lots kept.
    lots: HashSet<String>,
    skipped: HashSet<Option<usize>>,
    // Categories and bill information that no selected position concerns.
    unrelated: HashSet<Option<usize>>,
    // Change information that a selected position concerns.
    related: HashSet<Option<usize>>,
}

impl Parts {
    fn of(root: &c::Root, keep: &HashSet<Option<usize>>, selected: &Selection) -> Self {
        let mut parts = Self::default();
        let (name, element) = root.element();
        cm::walk(name, element, &mut |trail| {
            if let Some(&(_, element)) = trail.last() {
                parts.classify(element, keep, selected);
            }
        });
        parts
    }

    fn classify(
        &mut self,
        element: c::Element<'_>,
        keep: &HashSet<Option<usize>>,
        selected: &Selection,
    ) {
        let at = element.at().offset();
        match element {
            c::Element::BoQCtgy(g) if keep.contains(&at) => {
                self.lots
                    .extend(g.id.as_deref().map(token).map(str::to_owned));
            }
            c::Element::COInfo(_) if related_model(element, selected) => {
                self.related.insert(at);
            }
            c::Element::COInfo(_) => {
                self.skipped.insert(at);
            }
            c::Element::Remark(_) if !related_model(element, selected) => {
                self.skipped.insert(at);
            }
            _ => {}
        }
        let part = matches!(
            element,
            c::Element::BoQCtgy(_)
                | c::Element::Itemlist(_)
                | c::Element::Item(_)
                | c::Element::MarkupItem(_)
                | c::Element::PerfDescr(_)
        );
        if part && !keep.contains(&at) {
            self.skipped.insert(at);
        } else if matches!(element, c::Element::BoQCtgy(_) | c::Element::BoQInfo(_))
            && !related_model(element, selected)
        {
            self.unrelated.insert(at);
        }
    }

    // Leave out what is skipped and file what is kept as a supplement.
    fn apply(&self, model: &mut c::Root) {
        let (name, element) = model.element_mut();
        cm::walk_mut(name, element, &mut |_, element| {
            element.reborrow().retain(&mut |_, child| {
                child.is_none_or(|e| {
                    e.at().offset().is_none() || !self.skipped.contains(&e.at().offset())
                })
            });
            let at = element.shared().at().offset();
            match element {
                c::ElementMut::COInfo(info) if self.related.contains(&at) => {
                    // tgCOInfo/CODate dates the award, not the request.
                    info.co_phase = Some("CallChangOrder".to_owned());
                    info.co_date = None;
                }
                c::ElementMut::BoQCtgy(group) if self.unrelated.contains(&at) => {
                    group.co_no = None;
                    group.co_status = None;
                }
                c::ElementMut::BoQInfo(info) if self.unrelated.contains(&at) => {
                    info.co_no = None;
                    info.co_status = None;
                }
                _ => {}
            }
            if cm::has(element.shared(), "COStatus") {
                element.reborrow().set("COStatus", Some(FILED));
            }
        });
    }
}
