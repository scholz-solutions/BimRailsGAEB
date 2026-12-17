//! Derivation on the central model: the source's model, changed by the
//! route's exchange rules, written with the XSD of the target phase.
//!
//! What the target XSD cannot hold is a loss and what it requires and the
//! model lacks stays open, both at their place in the source.

use super::{Derivation, Document};
use crate::Phase;
use crate::generated::{central, schemas::Xsd};
use crate::model::{self, Lost};
use crate::transition::{Condition, Key, Tender, Transition};
use crate::{Diagnostic, IssueData, Loss};
use bigdecimal::BigDecimal;

pub(super) struct Derive<'a> {
    pub(super) source: &'a Document,
    pub(super) route: &'static Transition,
    pub(super) data: &'a IssueData<'a>,
    pub(super) target: Xsd,
    pub(super) model: central::Root,
    pub(super) open: Vec<Diagnostic>,
    // Parts the route adds where the target XSD may have no place for them,
    // by the source element and the rest of their path: not a loss.
    added: std::collections::HashSet<(usize, String)>,
    // Required children whose absence the route reports itself, by name
    // or as `Owner/Name`.
    covered: Vec<String>,
    // Source content the route leaves behind, reported as the writer's losses.
    pub(super) dropped: Vec<model::Lost>,
}

// Routes whose target phase exists only in another release of the version:
// the GAEB 3.1 order XSD only in 2007-06, the GAEB 3.2 framework XSDs only
// in 2014-03. Source phase, target phase, source release, target release.
const RELEASE_CHANGES: &[(Phase, Phase, &str, Option<&str>)] = &[
    (Phase::X83, Phase::X93, "2009-12", None),
    (Phase::X86, Phase::X86ZE, "2013-10", Some("2014-03")),
];

/// The XSD of a phase in the source's release; of two, the one for fewer phases.
pub(super) fn target(from: Xsd, source: Phase, phase: Phase) -> Option<Xsd> {
    let date = RELEASE_CHANGES
        .iter()
        .find(|&&(a, b, d, _)| (a, b) == (source, phase) && from.date() == Some(d))
        .map_or(from.date(), |&(.., d)| d);
    Xsd::ALL
        .into_iter()
        .filter(|x| x.version() == from.version() && x.date() == date && phase.of(*x))
        .min_by_key(|x| x.phases().len())
}

// GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2 and tgAccepted.
pub(super) fn alternative(element: central::Element<'_>, name: &str) -> bool {
    match model::text(element, "Accepted") {
        Some("AltAccept") => return false,
        Some("BasReject") => return true,
        _ => {}
    }
    model::text(element, name).is_some_and(|s| {
        matches!(
            s.trim(),
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
        )
    })
}

// GAEB 3.2–3.4 §4.5.2 and tgBoQCtgy/NotApplBoQ.
pub(super) fn unselected_category(element: central::Element<'_>) -> bool {
    alternative(element, "ALNBSerNo") || model::text(element, "NotApplBoQ") == Some("Yes")
}

fn bidder(element: central::Element<'_>) -> bool {
    matches!(element, central::Element::TextComplement(t) if t.kind.as_deref() == Some("Bidder"))
}

fn holds_bidder(element: central::Element<'_>) -> bool {
    let mut found = false;
    model::walk("", element, &mut |trail| {
        found |= trail.last().is_some_and(|&(_, e)| bidder(e));
    });
    found
}

/// The release of the only XSD without a date: GAEB 3.1 2007-06 leaves
/// tgVersDate open.
const UNDATED: &str = "2007-06";

/// A change to an element read from the source, planned before the model
/// changes.
pub(super) enum Edit<'b> {
    /// Set or, with `None`, remove a child with simple content.
    Set(&'static str, Option<String>),
    /// Take the children of one name from an element of the same type in
    /// another document.
    Copy(central::Element<'b>, &'static str),
    /// Change a single child element, created if absent.
    Child(&'static str, Vec<Edit<'b>>),
    /// Remove the child elements of one name.
    Remove(&'static str),
}

/// The planned changes, by the source offset of the element they change.
pub(super) type Edits<'b> = std::collections::HashMap<usize, Vec<Edit<'b>>>;

/// Plan a change of the element read at `at`.
pub(super) fn plan<'b>(edits: &mut Edits<'b>, at: model::Origin, edit: Edit<'b>) {
    if let Some(offset) = at.offset() {
        edits.entry(offset).or_default().push(edit);
    }
}

fn apply(mut element: central::ElementMut<'_>, edit: Edit<'_>) {
    match edit {
        Edit::Set(name, value) => {
            element.reborrow().set(name, value.as_deref());
        }
        Edit::Remove(name) => element.retain(&mut |child, _| child != name),
        // Only what the other element has replaces what this one has.
        Edit::Copy(from, name) if !model::has(from, name) => {}
        Edit::Copy(from, name) => {
            element.reborrow().copy(from, name);
            // The copies come from another document, so their origins name
            // nothing in the source.
            element.children_mut(&mut |child, inner| {
                if child == name {
                    model::walk_mut(child, inner, &mut |_, part| part.reborrow().forget_origin());
                }
            });
        }
        Edit::Child(name, inner) => {
            if let Some(mut child) = element.child(name) {
                for edit in inner {
                    apply(child.reborrow(), edit);
                }
            }
        }
    }
}

impl<'a> Derive<'a> {
    /// Make the planned changes. A change of an element the route removed
    /// is dropped with it.
    pub(super) fn edit(&mut self, mut edits: Edits<'_>) {
        let (name, root) = self.model.element_mut();
        model::walk_mut(name, root, &mut |_, element| {
            let Some(offset) = element.shared().at().offset() else {
                return;
            };
            for edit in edits.remove(&offset).unwrap_or_default() {
                apply(element.reborrow(), edit);
            }
        });
    }

    pub(super) fn new(
        source: &'a Document,
        route: &'static Transition,
        data: &'a IssueData<'a>,
    ) -> Result<Self, Diagnostic> {
        let profile = source.identified()?;
        let model = source
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?
            .clone();
        // The undated XSD stands for the edition 2007-06 only: a file that
        // states another edition has no target phase in it.
        let stated = model
            .gaeb()
            .and_then(|g| g.gaeb_info.as_deref())
            .and_then(|i| i.vers_date.as_deref())
            .map(str::trim);
        let release = source.xsd.and_then(Xsd::date).or(stated).unwrap_or(UNDATED);
        let target = source
            .xsd
            .filter(|from| from.date().is_some() || release == UNDATED)
            .and_then(|from| target(from, profile.phase, route.target))
            .ok_or_else(|| {
                Diagnostic::unlocated(
                    "phase.edition",
                    format!(
                        "X{} is unavailable for {} ({release})",
                        route.target, profile.version
                    ),
                )
            })?;
        Ok(Self {
            source,
            route,
            data,
            target,
            model,
            open: Vec::new(),
            added: std::collections::HashSet::new(),
            covered: Vec::new(),
            dropped: Vec::new(),
        })
    }

    /// GAEB 3.1 §4.3, 3.2–3.4 §3.3: remove what the route does not keep.
    pub(super) fn transfer(&mut self) {
        let transfer = self.route.transfer;
        // Whether each element on the trail is in an unselected category.
        let mut unselected: Vec<bool> = Vec::new();
        let (name, root) = self.model.element_mut();
        model::walk_mut(name, root, &mut |trail, element| {
            let shared = element.shared();
            let parent = trail.last().copied().unwrap_or_default();
            unselected.truncate(trail.len().saturating_sub(1));
            let here = unselected.last().copied().unwrap_or_default()
                || (parent == "BoQCtgy" && unselected_category(shared));
            unselected.push(here);
            let own_bidder = bidder(shared);
            let tbd = model::has(shared, "QtyTBD");
            // GAEB 3.2–3.4 §4.5, BVBS AVA §5.6.
            let priced = !alternative(shared, "ALNSerNo")
                && !here
                && model::text(shared, "Provis") != Some("WithoutTotal")
                && model::text(shared, "NotAppl") != Some("Yes");
            element
                .reborrow()
                .retain(&mut |tag, child| match transfer.condition(parent, tag) {
                    Condition::Always => true,
                    Condition::Never => false,
                    Condition::ExceptBidder => !own_bidder,
                    // GAEB 3.1 §2.7.5.5, 3.2–3.4 §4.5.5.
                    Condition::FixedQuantity => parent != "Item" || !tbd,
                    Condition::RequestedQuantity => !matches!(parent, "Item" | "SubDescr") || tbd,
                    Condition::Priced => priced,
                    Condition::HasBidder => child.is_some_and(holds_bidder),
                    Condition::Bidder => child.is_some_and(bidder),
                });
        });
    }

    fn info(&mut self) -> Option<&mut central::GAEBInfo> {
        match &mut self.model {
            central::Root::GAEB(g) => g.gaeb_info.as_deref_mut(),
            central::Root::GAEBCost(g) => g.gaeb_info.as_deref_mut(),
        }
    }

    /// GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2: the issuer's header.
    pub(super) fn header(
        &mut self,
        time: Option<&str>,
        program: Option<&str>,
    ) -> Result<(), Diagnostic> {
        let version = self.target.version().to_owned();
        let date = self.target.date().unwrap_or(UNDATED).to_owned();
        let issued = self.data.date.map(|d| d.as_str().to_owned());
        let system = self.data.program;
        let Some(info) = self.info() else {
            return Ok(());
        };
        let at = info.at;
        // A header that did not fit its XSD loses what was kept of it.
        let kept = info.kept.is_some();
        *info = central::GAEBInfo {
            version: Some(version),
            vers_date: Some(date),
            date: issued,
            time: time.map(str::to_owned),
            prog_system: (!system.is_empty()).then(|| system.to_owned()),
            prog_name: program.map(str::to_owned),
            at,
            ..central::GAEBInfo::default()
        };
        if kept {
            self.dropped.push(model::Lost {
                path: String::new(),
                within: Some((at, String::new())),
                reason: "the new header replaces the element as written".to_owned(),
            });
        }
        if system.chars().count() > 60 {
            return Err(self.source.at(
                crate::At::of(at),
                "phase.program",
                "ProgSystem exceeds 60 characters".into(),
            ));
        }
        if self.data.date.is_none() {
            self.open.push(self.source.at(
                crate::At::of(at),
                "phase.date",
                "missing GAEBInfo/Date".into(),
            ));
        }
        Ok(())
    }

    pub(super) fn award(&mut self) -> Option<&mut central::Award> {
        match &mut self.model {
            central::Root::GAEB(g) => g.award.as_deref_mut(),
            central::Root::GAEBCost(_) => None,
        }
    }

    /// The award's phase and, GAEB 3.2–3.4 §4.6.1, its key.
    pub(super) fn award_phase(&mut self) -> Result<(), Diagnostic> {
        let phase = self.route.target;
        let key = self.data.boq_id;
        let rule = self.route.transfer.key;
        let admitted = admits_key(self.target);
        let source = self.source;
        let Some(award) = self.award() else {
            return Ok(());
        };
        award.dp = Some(phase.to_string());
        let at = crate::At::of(award.at);
        let original = award.award_info.as_ref().and_then(|i| i.boq_id.clone());
        if rule == Key::Require {
            if let Some(key) = key {
                if !admitted || key.trim().is_empty() {
                    return Err(source.at(
                        at,
                        "phase.key",
                        "unsupported or invalid AwardInfo/BoQID".into(),
                    ));
                }
                if original.as_deref().is_some_and(|id| id != key) {
                    return Err(source.at(at, "phase.key", "conflicting AwardInfo/BoQID".into()));
                }
            } else if admitted && original.as_deref().is_none_or(|id| id.trim().is_empty()) {
                self.open.push(source.at(
                    at,
                    "phase.key",
                    "missing AwardInfo/BoQID (GAEB 3.2–3.4 §4.6.1)".into(),
                ));
                return Ok(());
            }
        }
        if let Some(key) = key
            && rule != Key::Preserve
        {
            let info = award.award_info.get_or_insert_default();
            if info.boq_id.is_none() {
                info.boq_id = Some(key.to_owned());
            }
        }
        Ok(())
    }

    /// A route that keeps the award key cannot take another one.
    pub(super) fn keep_key(&self) -> Result<(), Diagnostic> {
        if self.data.boq_id.is_none() || self.route.transfer.key != Key::Preserve {
            return Ok(());
        }
        let original = match &self.model {
            central::Root::GAEB(g) => g
                .award
                .as_ref()
                .and_then(|a| a.award_info.as_ref())
                .and_then(|i| i.boq_id.as_deref()),
            central::Root::GAEBCost(_) => None,
        };
        if original != self.data.boq_id {
            return Err(Diagnostic::unlocated(
                "phase.key",
                "confirmation cannot replace BoQID",
            ));
        }
        Ok(())
    }

    /// GAEB 3.3 tgTextComplement and BVBS X81: the bidder's fields of a
    /// reissued invitation are blank again and marked as unanswered.
    pub(super) fn clear_answers(&mut self) {
        if self.route.transfer.tender != Tender::ClearAnswers {
            return;
        }
        let added = &mut self.added;
        let (name, root) = self.model.element_mut();
        model::walk_mut(name, root, &mut |_, element| {
            let central::ElementMut::TextComplement(complement) = element else {
                return;
            };
            if complement.kind.as_deref() != Some("Bidder") {
                return;
            }
            if complement.empty.is_none() {
                complement.empty = Some("Yes".to_owned());
                if let Some(at) = complement.at.offset() {
                    added.insert((at, "/@Empty".to_owned()));
                }
            }
            if let Some(body) = &mut complement.compl_body {
                body.items.clear();
            }
        });
    }

    /// BVBS AVA §5.6 masks an unselected alternative; X84 tgBoQCtgy still
    /// requires Totals/Total.
    pub(super) fn zero_unselected(&mut self) {
        if self.route.transfer.tender != Tender::ReturnAnswers {
            return;
        }
        let mut unselected: Vec<bool> = Vec::new();
        let (name, root) = self.model.element_mut();
        model::walk_mut(name, root, &mut |trail, element| {
            unselected.truncate(trail.len().saturating_sub(1));
            let here = unselected.last().copied().unwrap_or_default()
                || matches!(element, central::ElementMut::BoQCtgy(_))
                    && unselected_category(element.shared());
            unselected.push(here);
            if let central::ElementMut::BoQCtgy(category) = element
                && here
                && let Some(totals) = &mut category.totals
            {
                **totals = central::Totals {
                    total: crate::Decimal::parse("0.00"),
                    at: totals.at,
                    ..central::Totals::default()
                };
            }
        });
    }

    /// X87 tgMarkupItem requires IT, the surcharge of its operands.
    pub(super) fn complete_surcharges(&mut self) {
        if !self.route.transfer.complete_surcharge {
            return;
        }
        let (name, root) = self.model.element_mut();
        model::walk_mut(name, root, &mut |_, element| {
            if let central::ElementMut::MarkupItem(item) = element
                && item.it.is_none()
                && item.description.is_some()
                && let Some(total) = crate::translator::award::confirmation::surcharge(item)
            {
                item.it = crate::Decimal::parse(&total.to_plain_string());
            }
        });
    }

    // Where a lost or missing part of the model is in the source.
    /// Required children whose absence the route reports itself, by name
    /// or as `Owner/Name`.
    pub(super) fn cover(&mut self, names: &[&str]) {
        self.covered.extend(names.iter().map(|&n| n.to_owned()));
    }

    /// Mark a part the route adds below a source element, where the target
    /// XSD may have no place for it: no loss.
    pub(super) fn adds(&mut self, at: model::Origin, below: &str) {
        if let Some(at) = at.offset() {
            self.added.insert((at, below.to_owned()));
        }
    }

    fn place(&self, lost: &Lost) -> (String, Option<String>) {
        lost.within
            .as_ref()
            .and_then(|(at, below)| self.source.place(*at, below))
            .unwrap_or_else(|| (lost.path.clone(), None))
    }

    // An element of the source that did not fit its XSD is held as written.
    // The writer reports it where the model still has it. Where the route
    // left it out of the model, it is lost here, unless a loss around it
    // already says so.
    fn unwritten(&self, present: &std::collections::HashSet<usize>, losses: &mut Vec<Loss>) {
        let Some(root) = self.source.central().map(|r| r.element().1.at()) else {
            return;
        };
        for warning in self.source.warnings() {
            let Some(path) = warning
                .path
                .as_deref()
                .filter(|_| warning.code == "xsd.unfit")
            else {
                continue;
            };
            let reported = losses.iter().any(|l| {
                path.strip_prefix(l.path.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            });
            // The path below the root element; none for the root itself.
            let below = path
                .get(1..)
                .and_then(|p| p.find('/').and_then(|i| p.get(i..)));
            let start = match below {
                Some(below) => self.source.start_below(root, below),
                None => root.offset(),
            };
            let kept = start.is_some_and(|start| present.contains(&start));
            if !reported && !kept {
                losses.push(Loss {
                    path: path.to_owned(),
                    oz: warning.oz.clone(),
                    reason: warning.message.clone(),
                });
            }
        }
    }

    // Where the elements of the model that hold what the source kept as
    // written were read: only such an element writes it.
    fn kept(&self) -> std::collections::HashSet<usize> {
        let mut present = std::collections::HashSet::new();
        let (name, element) = self.model.element();
        model::walk(name, element, &mut |trail| {
            if let Some(offset) = trail
                .last()
                .filter(|(_, e)| e.kept().is_some())
                .and_then(|(_, e)| e.at().offset())
            {
                present.insert(offset);
            }
        });
        present
    }

    // Write the model with the target XSD: the document, and what writing
    // reported.
    fn write(&mut self) -> Result<(Document, model::To), Diagnostic> {
        let model = std::mem::replace(
            &mut self.model,
            central::Root::GAEB(central::GAEB::default()),
        );
        let written = crate::translator::Written::new(
            self.target,
            model,
            self.source.prefix.as_ref(),
            &std::sync::Arc::default(),
        );
        if let Some(invalid) = written.to.invalid.first() {
            let (path, oz) = self.place(invalid);
            return Err(Diagnostic::at(
                "phase.input",
                invalid.reason.clone(),
                path,
                oz,
            ));
        }
        let (document, to) = written.document();
        document.identified()?;
        Ok((document, to))
    }

    /// Write the model with the target XSD.
    pub(super) fn finish(mut self) -> Result<Derivation, Diagnostic> {
        let present = self.kept();
        let (document, mut to) = self.write()?;
        // An element that did not fit its XSD loses what did not fit, as the
        // source's warning names it.
        let unfit: std::collections::HashMap<&str, &str> = self
            .source
            .warnings()
            .iter()
            .filter_map(|w| Some((w.path.as_deref()?, w.message.as_str())))
            .collect();
        // The writer reports what a type cannot hold before its children:
        // report the losses in source order.
        let source = self.source;
        to.lost.append(&mut self.dropped);
        to.lost.sort_by_cached_key(|lost| {
            lost.within
                .as_ref()
                .and_then(|(at, below)| source.start_below(*at, below).or_else(|| at.offset()))
        });
        let mut losses: Vec<Loss> = to
            .lost
            .iter()
            .filter(|lost| {
                !lost.within.as_ref().is_some_and(|(at, below)| {
                    at.offset()
                        .is_some_and(|at| self.added.contains(&(at, below.clone())))
                })
            })
            .map(|lost| {
                let (path, oz) = self.place(lost);
                let reason = unfit
                    .get(path.as_str())
                    .map_or_else(|| lost.reason.clone(), |&m| m.to_owned());
                Loss { path, oz, reason }
            })
            .collect();
        losses.extend(source.outside_losses());
        self.unwritten(&present, &mut losses);
        // The writer reports an element's gaps after its children: report
        // them in document order.
        to.missing
            .sort_by_key(|m| m.within.as_ref().and_then(|(at, _)| at.offset()));
        for missing in &to.missing {
            let (path, oz) = self.place(missing);
            let (parent, name) = path.rsplit_once('/').unwrap_or(("", &path));
            let owner = parent.rsplit('/').next().unwrap_or_default();
            let owner = owner.split('[').next().unwrap_or(owner);
            let field = format!("{owner}/{name}");
            if self.route.transfer.supplied.contains(&name)
                || self.covered.iter().any(|c| c == name || *c == field)
            {
                continue;
            }
            // A gap in an element the route made is located at the source
            // element it belongs to.
            let (at, oz) = missing
                .within
                .as_ref()
                .and_then(|(at, below)| {
                    let owner = below.rsplit_once('/').map_or("", |(owner, _)| owner);
                    self.source.place_found(*at, owner)
                })
                .unwrap_or_else(|| (parent.to_owned(), oz));
            self.open.push(Diagnostic::at(
                "phase.required",
                format!("missing {field}"),
                at,
                oz,
            ));
        }
        Ok(Derivation {
            document,
            losses,
            open: self.open,
        })
    }
}

/// Write an award to the target XSD and report what did not fit or was missing.
pub(super) fn probe(target: Xsd, award: central::Award) -> model::To {
    let mut probe = central::Root::GAEB(central::GAEB {
        award: Some(Box::new(award)),
        ..Default::default()
    });
    let mut to = model::To::new(target);
    let mut w = crate::xml::Writer::new(target.namespace(), None);
    target.write(&mut probe, &mut to, &mut w);
    to
}

/// Whether the target XSD requires the award to have this child.
pub(super) fn award_requires(target: Xsd, name: &str) -> bool {
    let to = probe(target, central::Award::default());
    to.missing
        .iter()
        .any(|m| m.path.ends_with(&format!("/Award/{name}")))
}

// Whether the target XSD has AwardInfo/BoQID.
fn admits_key(target: Xsd) -> bool {
    let to = probe(
        target,
        central::Award {
            award_info: Some(Box::new(central::AwardInfo {
                boq_id: Some("0".to_owned()),
                ..Default::default()
            })),
            ..Default::default()
        },
    );
    !to.lost.iter().any(|l| l.path.ends_with("/BoQID"))
}

/// GAEB 3.2–3.4 §2.1.2 and `tgDecimal_13_2`: an amount has at most 11
/// integer digits. Caller prices or quantities that exceed it cannot be
/// written as a valid document.
pub(super) fn representable(
    source: &Document,
    at: model::Origin,
    key: &str,
    value: &BigDecimal,
) -> Result<(), Diagnostic> {
    if value.abs() < 100_000_000_000_i64 {
        return Ok(());
    }
    Err(source.at(
        crate::At::of(at),
        "phase.input",
        format!(
            "{key} {} exceeds the 11 integer digits of an amount (GAEB 3.2–3.4 §2.1.2)",
            value.to_plain_string()
        ),
    ))
}

/// The edit that makes a stated amount the computed one; an equal value
/// keeps its spelling.
pub(super) fn amount(
    source: &Document,
    at: model::Origin,
    key: &'static str,
    stated: Option<&crate::Decimal>,
    expected: Option<&BigDecimal>,
) -> Result<Option<Edit<'static>>, Diagnostic> {
    if let Some(value) = expected {
        representable(source, at, key, value)?;
    }
    if expected.is_some() && stated.map(crate::Decimal::value) == expected {
        return Ok(None);
    }
    Ok(Some(Edit::Set(
        key,
        expected.map(BigDecimal::to_plain_string),
    )))
}

/// The edit that writes `Total` and the amounts derived from it into the
/// `Totals` of a section, or clears them when the amounts are unknown.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "The two currency amounts have arbitrary precision and the same scale"
)]
pub(super) fn totals(
    source: &Document,
    at: model::Origin,
    stated: Option<&central::Totals>,
    sums: Option<&(BigDecimal, BigDecimal)>,
) -> Result<Option<Edit<'static>>, Diagnostic> {
    let Some((total, net)) = sums else {
        return Ok(stated.map(|_| {
            Edit::Child(
                "Totals",
                [
                    "Total",
                    "TotAfterDisc",
                    "TotalNet",
                    "VATAmount",
                    "TotalGross",
                ]
                .into_iter()
                .map(|tag| Edit::Set(tag, None))
                .collect(),
            )
        }));
    };
    representable(source, at, "Total", total)?;
    representable(source, at, "TotAfterDisc", net)?;
    let Some(group) = stated else {
        return Ok(Some(Edit::Child(
            "Totals",
            vec![Edit::Set("Total", Some(total.to_plain_string()))],
        )));
    };
    let mut edits = Vec::new();
    let mut set = |tag: &'static str, old: Option<&crate::Decimal>, value: &BigDecimal| {
        if old.is_none_or(|v| v.value() != value) {
            edits.push(Edit::Set(tag, Some(value.to_plain_string())));
        }
    };
    set("Total", group.total.as_ref(), total);
    if group.tot_after_disc.is_some() {
        set("TotAfterDisc", group.tot_after_disc.as_ref(), net);
    }
    if group.total_net.is_some() {
        set("TotalNet", group.total_net.as_ref(), net);
    }
    if let Some(rate) = &group.vat {
        let vat = crate::pricing::surcharge(net, rate, None);
        representable(source, at, "TotalGross", &(net + &vat))?;
        if group.vat_amount.is_some() {
            set("VATAmount", group.vat_amount.as_ref(), &vat);
        }
        set("TotalGross", group.total_gross.as_ref(), &(net + vat));
    }
    Ok(Some(Edit::Child("Totals", edits)))
}

/// A bill or category with its place in the numbering, in document order.
pub(super) struct Section<'m> {
    pub(super) at: model::Origin,
    /// The `RNoPart` of the categories down to this one.
    pub(super) path: Vec<String>,
    pub(super) id: Option<&'m str>,
    pub(super) totals: Option<&'m central::Totals>,
    pub(super) element: central::Element<'m>,
}

/// The `BoQInfo` and `BoQCtgy` elements of a model, in document order.
pub(super) fn sections<'m>(
    root: &'m central::Root,
    source: &Document,
) -> Result<Vec<Section<'m>>, Diagnostic> {
    let mut out = Vec::new();
    let mut failed = None;
    let (name, element) = root.element();
    model::walk(name, element, &mut |trail| {
        let Some(&(_, element)) = trail.last() else {
            return;
        };
        let (id, totals) = match element {
            central::Element::BoQInfo(x) => (None, x.totals.as_deref()),
            central::Element::BoQCtgy(x) => (x.id.as_deref(), x.totals.as_deref()),
            _ => return,
        };
        let mut path = Vec::new();
        for c in trail.iter().filter_map(|&(_, e)| match e {
            central::Element::BoQCtgy(c) => Some(c),
            _ => None,
        }) {
            match c
                .r_no_part
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(part) => path.push(part.to_owned()),
                None => {
                    failed.get_or_insert_with(|| {
                        source.at(
                            crate::At::of(c.at),
                            "gaeb.missing",
                            "missing RNoPart".into(),
                        )
                    });
                }
            }
        }
        out.push(Section {
            at: element.at(),
            path,
            id: id.map(str::trim),
            totals,
            element,
        });
    });
    failed.map_or(Ok(out), Err)
}

/// The adjustment of a `Totals`, at most one.
pub(super) fn adjustment(
    source: &Document,
    totals: Option<&central::Totals>,
) -> Result<Option<crate::pricing::Adjustment>, Diagnostic> {
    let Some(totals) = totals else {
        return Ok(None);
    };
    crate::translator::boq::adjustment(totals).map_err(|()| {
        source.at(
            crate::At::of(totals.at),
            "gaeb.adjustment",
            "tgTotals permits only one adjustment".into(),
        )
    })
}

/// GAEB 3.2–3.4 §2.1.2: a lot group totals the nets of its lots.
pub(super) fn lot_groups<'m>(
    root: &'m central::Root,
    source: &Document,
    nets: &std::collections::HashMap<&str, Option<BigDecimal>>,
    edits: &mut Edits<'m>,
) -> Result<(), Diagnostic> {
    let mut groups = Vec::new();
    let (name, element) = root.element();
    model::walk(name, element, &mut |trail| {
        if let Some(&(_, central::Element::LotGrp(group))) = trail.last() {
            groups.push(group);
        }
    });
    for group in groups {
        let total: Option<BigDecimal> = group
            .ref_lot_no
            .iter()
            .map(|lot| {
                lot.id_ref
                    .as_deref()
                    .and_then(|id| nets.get(id.trim()).cloned().flatten())
            })
            .sum();
        let change = adjustment(source, group.totals.as_deref())?;
        let sums = total.map(|total| {
            let net = change
                .as_ref()
                .map_or_else(|| total.clone(), |change| change.apply(&total));
            (total, net)
        });
        if let Some(edit) = totals(source, group.at, group.totals.as_deref(), sums.as_ref())? {
            plan(edits, group.at, edit);
        }
    }
    Ok(())
}

// The children of an element by the steps of their source path.
pub(super) fn steps(element: central::Element<'_>) -> Vec<(&'static str, String)> {
    let mut names: Vec<&'static str> = Vec::new();
    element.values(&mut |name, _| names.push(name));
    element.children(&mut |name, _| names.push(name));
    let mut seen = std::collections::HashMap::<&str, usize>::new();
    let mut out = Vec::new();
    for &name in &names {
        let count = names.iter().filter(|&&n| n == name).count();
        let index = seen.entry(name).or_default();
        *index = index.saturating_add(1);
        let step = if count > 1 {
            format!("/{name}[{index}]")
        } else {
            format!("/{name}")
        };
        out.push((name, step));
    }
    out
}

/// The number of a position: its category path, `RNoPart` and `RNoIndex`.
pub(super) type Number = (Vec<String>, String, Option<String>);

pub(super) enum Row<'r> {
    Item(&'r central::Item),
    Markup(&'r central::MarkupItem),
}

fn number(path: &[String], part: Option<&str>, index: Option<&str>) -> Number {
    (
        path.to_vec(),
        part.map_or_default(crate::translator::fields::token)
            .to_owned(),
        index
            .map(crate::translator::fields::token)
            .map(str::to_owned),
    )
}

fn part(group: &central::BoQCtgy) -> String {
    group
        .r_no_part
        .as_deref()
        .map_or_default(crate::translator::fields::token)
        .to_owned()
}

/// The positions of a bill body with their numbers, in document order.
pub(super) fn rows(body: Option<&central::BoQBody>) -> Vec<(Number, Row<'_>)> {
    fn visit<'r>(
        body: &'r central::BoQBody,
        path: &mut Vec<String>,
        out: &mut Vec<(Number, Row<'r>)>,
    ) {
        for member in &body.items {
            if let central::BoQBodyMember::BoQCtgy(group) = member {
                path.push(part(group));
                if let Some(inner) = group.boq_body.as_deref() {
                    visit(inner, path, out);
                }
                path.pop();
            }
        }
        for row in body.itemlist.iter().flat_map(|l| &l.items) {
            match row {
                central::ItemlistMember::Item(x) => out.push((
                    number(path, x.r_no_part.as_deref(), x.r_no_index.as_deref()),
                    Row::Item(x),
                )),
                central::ItemlistMember::MarkupItem(x) => out.push((
                    number(path, x.r_no_part.as_deref(), x.r_no_index.as_deref()),
                    Row::Markup(x),
                )),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    if let Some(body) = body {
        visit(body, &mut Vec::new(), &mut out);
    }
    out
}

/// Each position of a bill body with its number, in document order.
pub(super) fn rows_mut(
    body: &mut central::BoQBody,
    f: &mut dyn FnMut(Number, &mut central::ItemlistMember),
) {
    fn visit(
        body: &mut central::BoQBody,
        path: &mut Vec<String>,
        f: &mut dyn FnMut(Number, &mut central::ItemlistMember),
    ) {
        for member in &mut body.items {
            if let central::BoQBodyMember::BoQCtgy(group) = member {
                path.push(part(group));
                if let Some(inner) = group.boq_body.as_deref_mut() {
                    visit(inner, path, f);
                }
                path.pop();
            }
        }
        for row in body.itemlist.iter_mut().flat_map(|l| &mut l.items) {
            let n = match row {
                central::ItemlistMember::Item(x) => {
                    number(path, x.r_no_part.as_deref(), x.r_no_index.as_deref())
                }
                central::ItemlistMember::MarkupItem(x) => {
                    number(path, x.r_no_part.as_deref(), x.r_no_index.as_deref())
                }
                _ => continue,
            };
            f(n, row);
        }
    }
    visit(body, &mut Vec::new(), f);
}
