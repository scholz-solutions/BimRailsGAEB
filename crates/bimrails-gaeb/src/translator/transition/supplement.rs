use super::{
    Derivation, Inputs, Node, Strategy, Writer,
    contract::{items, nodes},
    member,
};
use crate::{
    Diagnostic, Document, IssueData,
    award::supplement::{self, FILED, SOURCE, Selection},
    translator::{
        award::{text, token},
        error,
    },
};
use std::collections::{BTreeSet, HashSet};

impl Document {
    /// Request prices for selected X86 supplement positions, identified by their IDs.
    /// An empty selection leaves the X83 invitation open.
    ///
    /// # Errors
    /// Rejects other phases, unknown IDs, main contract items and broken references.
    pub fn request_supplement(
        &self,
        data: &IssueData<'_>,
        items: &BTreeSet<String>,
    ) -> Result<Derivation, Diagnostic> {
        let route = self.route("83")?;
        if !matches!(route.strategy, Strategy::Invitation { supplement: true }) {
            return Err(self.at(
                0,
                "phase.transition",
                format!("expected an X86 contract ({SOURCE})"),
            ));
        }
        self.project(
            route,
            data,
            Inputs {
                supplement: Some(items),
                ..Inputs::default()
            },
        )
    }
}

type Element<'a> = Node<'a, 'a>;

fn related(node: Element<'_>, selected: &Selection) -> bool {
    text(node, "CONo")
        .and_then(|n| n.trim().parse::<u16>().ok())
        .is_some_and(|number| selected.numbers.contains(&number))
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
            .map_err(|issue| self.source.at(issue.offset, issue.code, issue.message))?;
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
                "LotGrp" if lots.is_empty() => {
                    self.skipped.insert(n);
                }
                _ => {}
            }
        }
        Ok(())
    }
}
