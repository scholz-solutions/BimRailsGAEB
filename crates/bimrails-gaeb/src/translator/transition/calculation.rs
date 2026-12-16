//! Import of X52 calculation data into an existing X80 (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2).
use super::{Derivation, Node, Writer, contract::nodes, framework::content, member, parse};
use crate::{
    Diagnostic, Document, IssueData,
    translator::{
        costs::cost_key,
        error,
        fields::{position_number, required},
        positions,
        text::label,
        tree::{Place, Tree},
        written,
    },
};
use std::collections::{HashMap, HashSet};

type Element<'a> = Node<'a, 'a>;

// Copy writer output to `place`. Its names are unprefixed GAEB names.
fn graft(tree: &mut Tree, parts: &[Tree], ns: &str, place: Place) {
    let mut place = place;
    for part in parts {
        for node in part.children(part.root()) {
            let copy = tree.graft(part, node, place);
            if tree.parent(copy).is_some_and(|p| !tree.is_default(p, ns)) {
                tree.set_attribute(copy, "xmlns", ns);
            }
            place = Place::After(copy);
        }
    }
}

fn written_part(result: Result<Tree, String>) -> Result<Tree, Diagnostic> {
    result.map_err(|e| Diagnostic::unlocated("phase.write", e))
}

pub(super) fn missing_bill() -> Diagnostic {
    Diagnostic::unlocated(
        "phase.bill",
        "expected existing X80 of same version (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2)",
    )
}

impl crate::Translated<'_, crate::Award> {
    /// Import X52 calculation data into this existing X80 (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2).
    /// Replace approaches per position and cost key, retaining unmentioned costs.
    ///
    /// # Errors
    /// Rejects inconsistent calculations, conflicting cost types and invalid headers.
    pub fn import_calculation(
        &self,
        data: &IssueData<'_>,
        calculation: &Document,
    ) -> Result<Derivation, crate::Error> {
        let route = calculation.authorize(crate::transition::CALCULATION)?;
        let bill = self.source.identified()?;
        let costs = calculation.identified()?;
        if bill.phase != route.target || bill.version != costs.version {
            return Err(missing_bill().into());
        }
        if let Some(issue) = self.check_calculation(calculation)?.into_iter().next() {
            return Err(issue.into());
        }
        let xml = parse(self.source)?;
        let root = xml.root_element();
        let other = parse(calculation)?;
        let mut writer = self
            .source
            .writer(data, self.source.target(root, route.target)?, route);
        if data.boq_id.is_some() {
            writer.key_override(root)?;
        }
        let header = required(root, "GAEBInfo")?;
        writer.header(header)?;
        let mut tree = Tree::read(&xml);
        let ns = bill.namespace;
        let info = tree.new_in(Tree::node(root), ns, "GAEBInfo");
        tree.attach(info, Place::Before(Tree::node(header)));
        tree.detach(Tree::node(header));
        let fields = written_part(writer.out.take())?;
        graft(&mut tree, &[fields], ns, Place::End(info));
        let changes = &mut tree;
        let left = required(required(root, "Award")?, "BoQ")?;
        let right = required(required(other.root_element(), "Award")?, "BoQ")?;
        writer.types(
            required(left, "BoQInfo")?,
            required(right, "BoQInfo")?,
            changes,
        )?;
        let mut lines = HashMap::new();
        for line in positions(left, bill.namespace) {
            lines.insert(position_number(line, bill.namespace)?, line);
        }
        for item in positions(right, costs.namespace) {
            if let Some(&line) = lines.get(&position_number(item, costs.namespace)?) {
                writer.approaches(line, item, changes)?;
                writer.additions(line, item, changes)?;
            }
        }
        Ok(Derivation {
            document: written(&tree)?,
            // The import edits the existing X80 and keeps all its other content.
            losses: Vec::new(),
            open: writer.open,
        })
    }
}

// X80 tgBoQInfo / tgItem place costs before measurement and sustainability data.
fn append(parent: Element<'_>, parts: &[Tree], tree: &mut Tree) {
    let after = ["QtyDetermInfo", "QtyDeterm", "Sustainability"]
        .into_iter()
        .find_map(|tag| member(parent, tag));
    let place = after.map_or(Place::End(Tree::node(parent)), |next| {
        Place::Before(Tree::node(next))
    });
    let ns = parent.tag_name().namespace().unwrap_or_default();
    graft(tree, parts, ns, place);
}

fn gaps(line: Element<'_>) -> impl Iterator<Item = Element<'_>> {
    nodes(line, "TextComplement").filter(|n| n.attribute("Kind") == Some("Bidder"))
}

fn mark(gap: Element<'_>) -> Option<(bool, &str)> {
    gap.attribute("MarkLbl").map(label)
}

impl<'a> Writer<'a> {
    fn fragment(&mut self, node: Element<'a>) -> Result<Tree, Diagnostic> {
        let path: Vec<_> = node.ancestors().filter(Node::is_element).collect();
        let shape = path
            .iter()
            .rev()
            .skip(1)
            .try_fold(self.target.root, |s, n| s.child(n.tag_name().name()))
            .ok_or_else(|| error(node, "phase.content", "field unavailable in X80"))?;
        self.write_fragment(node, shape)?;
        written_part(self.out.take())
    }

    fn types(
        &mut self,
        left: Element<'a>,
        right: Element<'a>,
        changes: &mut Tree,
    ) -> Result<(), Diagnostic> {
        let mut types = HashMap::new();
        for kind in nodes(left, "CostType") {
            if types.insert(cost_key(kind), kind).is_some() {
                return Err(error(
                    kind,
                    "cost.key-duplicate",
                    "ambiguous cost type in X80",
                ));
            }
        }
        let mut xml = Vec::new();
        for kind in nodes(right, "CostType") {
            if let Some(&original) = types.get(&cost_key(kind)) {
                if ["CostDescription", "CostTypeUnit", "Markup"]
                    .iter()
                    .any(|tag| member(original, tag).map(content) != member(kind, tag).map(content))
                {
                    return Err(error(
                        kind,
                        "cost.conflict",
                        "cost type differs from existing X80 definition",
                    ));
                }
            } else {
                xml.push(self.fragment(kind)?);
            }
        }
        append(left, &xml, changes);
        Ok(())
    }

    fn approaches(
        &mut self,
        line: Element<'a>,
        item: Element<'a>,
        changes: &mut Tree,
    ) -> Result<(), Diagnostic> {
        let mut xml = Vec::new();
        let mut keys = HashSet::new();
        for term in nodes(item, "CostApproach") {
            keys.insert(cost_key(term));
            xml.push(self.fragment(term)?);
        }
        for old in nodes(line, "CostApproach").filter(|n| keys.contains(&cost_key(*n))) {
            changes.remove_indented(Tree::node(old));
        }
        append(line, &xml, changes);
        Ok(())
    }

    // GAEB 3.2 §4.6.15, 3.3/3.4 §4.6.16 and tgTextComplement:
    // numeric additions repeat their value in ComplBody. The caption and tail belong to the bill.
    fn additions(
        &mut self,
        line: Element<'a>,
        item: Element<'a>,
        changes: &mut Tree,
    ) -> Result<(), Diagnostic> {
        let ns = line.tag_name().namespace().unwrap_or_default();
        let mut requests = HashMap::new();
        for gap in gaps(line) {
            requests
                .entry(mark(gap))
                .and_modify(|g| *g = None)
                .or_insert(Some(gap));
        }
        for answer in gaps(item).filter(|n| !n.has_attribute("Empty")) {
            let Some(&Some(gap)) = requests.get(&mark(answer)) else {
                return Err(error(
                    answer,
                    "cost.complement",
                    "ambiguous bidder addition",
                ));
            };
            let mut xml = Vec::new();
            for tag in ["ComplBodyInt", "ComplBodyDec"] {
                if let Some(old) = member(gap, tag) {
                    changes.detach(Tree::node(old));
                }
                if let Some(new) = member(answer, tag) {
                    xml.push(self.fragment(new)?);
                }
            }
            changes.remove_attribute(Tree::node(gap), "Empty");
            xml.push(self.fragment(required(answer, "ComplBody")?)?);
            let body = Tree::node(required(gap, "ComplBody")?);
            graft(changes, &xml, ns, Place::Before(body));
            changes.detach(body);
        }
        Ok(())
    }
}
