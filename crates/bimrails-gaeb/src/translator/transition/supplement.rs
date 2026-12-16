//! X86 to X83 supplement invitation for selected positions and the descriptions they reference.
use super::{
    Derivation, Input, Node, Writer,
    contract::{items, nodes},
    member,
};
use crate::{
    Diagnostic, IssueData,
    award::supplement::{self, FILED, SOURCE, Selection},
    translator::{
        error,
        fields::{supplement_number, token},
    },
};
use std::collections::{BTreeSet, HashSet};

impl crate::Translated<'_, crate::Award> {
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

type Element<'a> = Node<'a, 'a>;

fn related(node: Element<'_>, selected: &Selection) -> bool {
    supplement_number(node).is_some_and(|number| selected.numbers.contains(&number))
}

fn reference(node: Element<'_>) -> Result<&str, Diagnostic> {
    node.attribute("IDRef")
        .map(token)
        .ok_or_else(|| error(node, "phase.reference", "missing IDRef (GAEB tgRefItem)"))
}

// A referenced description travels with the position. A reference to another
// position cannot implicitly extend the owner's selection (GAEB tgRefItem).
fn retained<'a>(
    root: Element<'a>,
    selected: &Selection,
    requested: &BTreeSet<String>,
) -> Result<HashSet<Element<'a>>, Diagnostic> {
    let ns = root.tag_name().namespace();
    let mut keep = HashSet::new();
    let mut descriptions = HashSet::new();
    for item in items(root).filter(|n| selected.positions.contains(&n.range().start)) {
        keep.extend(item.ancestors());
        for link in item
            .descendants()
            .filter(|n| n.tag_name().namespace() == ns)
        {
            match link.tag_name().name() {
                "RefPerfNo" => {
                    descriptions.insert(reference(link)?);
                }
                "RefItem" | "RefBaseItem" | "RefRNo" if !requested.contains(reference(link)?) => {
                    return Err(error(
                        link,
                        "phase.reference",
                        &format!("referenced item is outside the selection ({SOURCE})"),
                    ));
                }
                _ => {}
            }
        }
    }
    for description in nodes(root, "PerfDescr") {
        if description
            .attribute("ID")
            .is_some_and(|id| descriptions.remove(token(id)))
            || related(description, selected)
        {
            keep.extend(description.ancestors());
        }
    }
    if !descriptions.is_empty() {
        return Err(error(
            root,
            "phase.reference",
            "missing performance description (GAEB tgRefItem)",
        ));
    }
    Ok(keep)
}

impl<'a> Writer<'a> {
    pub(super) fn supplement(
        &mut self,
        root: Element<'a>,
        requested: &BTreeSet<String>,
    ) -> Result<(), Diagnostic> {
        let selected = supplement::select(self.source.content.positions(), requested)
            .map_err(|issue| self.source.diagnostic(issue))?;
        if !selected.covers(requested) {
            return Err(Diagnostic {
                rule_source: Some(SOURCE),
                ..Diagnostic::unlocated("phase.id", "unknown item ID")
            });
        }
        if requested.is_empty() {
            self.open.push(error(
                root,
                "phase.items",
                &format!("no supplement positions selected ({SOURCE})"),
            ));
        }
        let keep = retained(root, &selected, requested)?;
        let ns = root.tag_name().namespace();
        let lots: HashSet<_> = keep
            .iter()
            .filter(|n| n.tag_name().name() == "BoQCtgy")
            .filter_map(|n| n.attribute("ID").map(token))
            .collect();
        for n in root
            .descendants()
            .filter(|n| n.tag_name().namespace() == ns)
        {
            match n.tag_name().name() {
                "COInfo" if related(n, &selected) => {
                    // tgCOInfo/CODate dates the award, not the request.
                    self.replace(n, "COPhase", Some("CallChangOrder"));
                    self.replace(n, "COStatus", Some(FILED));
                    self.replace(n, "CODate", None);
                }
                "COInfo" => {
                    self.skipped.insert(n);
                }
                "BoQCtgy" | "Itemlist" | "Item" | "MarkupItem" | "PerfDescr"
                    if !keep.contains(&n) =>
                {
                    self.skipped.insert(n);
                }
                "BoQCtgy" | "BoQInfo" if !related(n, &selected) => {
                    self.skipped.extend(member(n, "CONo"));
                    self.skipped.extend(member(n, "COStatus"));
                }
                "Remark" if !related(n, &selected) => {
                    self.skipped.insert(n);
                }
                "RefLotNo" if !lots.contains(reference(n)?) => {
                    self.skipped.insert(n);
                }
                // X83 tgLotGrp requires a RefLotNo within each retained group.
                "LotGrp"
                    if !nodes(n, "RefLotNo").any(|link| {
                        link.attribute("IDRef")
                            .is_some_and(|id| lots.contains(token(id)))
                    }) =>
                {
                    self.skipped.insert(n);
                }
                _ => {}
            }
        }
        Ok(())
    }
}
