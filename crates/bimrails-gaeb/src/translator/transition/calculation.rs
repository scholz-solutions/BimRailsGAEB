//! Import of X52 calculation data into an existing X80 (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2).
use super::{Derivation, Node, Writer, contract::nodes, framework::content, member, parse};
use crate::{
    Diagnostic, Document, IssueData,
    translator::{
        costs::cost_key,
        edits::append::{at_end, wrap},
        error,
        fields::{position_number, required},
        positions,
        rewrite::{self, Edit},
        text::label,
    },
};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

type Element<'a> = Node<'a, 'a>;
type Changes = Vec<(Range<usize>, String)>;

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
        let mut changes = vec![(
            header.range(),
            wrap(root, "GAEBInfo", &std::mem::take(&mut writer.xml)),
        )];
        let left = required(required(root, "Award")?, "BoQ")?;
        let right = required(required(other.root_element(), "Award")?, "BoQ")?;
        writer.types(
            required(left, "BoQInfo")?,
            required(right, "BoQInfo")?,
            &mut changes,
        )?;
        let mut lines = HashMap::new();
        for line in positions(left, bill.namespace) {
            lines.insert(position_number(line, bill.namespace)?, line);
        }
        for item in positions(right, costs.namespace) {
            if let Some(&line) = lines.get(&position_number(item, costs.namespace)?) {
                writer.approaches(line, item, &mut changes)?;
                writer.additions(line, item, &mut changes)?;
            }
        }
        let edits = changes
            .iter()
            .map(|(range, value)| Edit {
                range: range.clone(),
                value,
            })
            .collect();
        Ok(Derivation {
            document: rewrite::write(self.source, edits)?,
            // The import splices the existing X80 and keeps every other byte.
            losses: Vec::new(),
            open: writer.open,
        })
    }
}

// X80 tgBoQInfo / tgItem place costs before measurement and sustainability data.
fn append(parent: Element<'_>, xml: String, changes: &mut Changes) -> Result<(), Diagnostic> {
    if !xml.is_empty() {
        let after = ["QtyDetermInfo", "QtyDeterm", "Sustainability"]
            .into_iter()
            .find_map(|tag| member(parent, tag));
        if let Some(next) = after {
            let at = next.range().start;
            changes.push((at..at, xml));
        } else {
            changes.push(at_end(parent, xml)?);
        }
    }
    Ok(())
}

fn gaps(line: Element<'_>) -> impl Iterator<Item = Element<'_>> {
    nodes(line, "TextComplement").filter(|n| n.attribute("Kind") == Some("Bidder"))
}

fn mark(gap: Element<'_>) -> Option<(bool, &str)> {
    gap.attribute("MarkLbl").map(label)
}

impl<'a> Writer<'a> {
    fn fragment(&mut self, parent: Element<'a>, node: Element<'a>) -> Result<String, Diagnostic> {
        let path: Vec<_> = node.ancestors().filter(Node::is_element).collect();
        let shape = path
            .iter()
            .rev()
            .skip(1)
            .try_fold(self.target.root, |s, n| s.child(n.tag_name().name()))
            .ok_or_else(|| error(node, "phase.content", "field unavailable in X80"))?;
        self.write_fragment(node, shape)?;
        let mut xml = std::mem::take(&mut self.xml);
        let ns = self.target.profile.namespace;
        if parent.default_namespace() != Some(ns) {
            xml.insert_str(
                node.tag_name().name().len().saturating_add(1),
                &format!(r#" xmlns="{ns}""#),
            );
        }
        Ok(xml)
    }

    fn types(
        &mut self,
        left: Element<'a>,
        right: Element<'a>,
        changes: &mut Changes,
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
        let mut xml = String::new();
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
                xml.push_str(&self.fragment(left, kind)?);
            }
        }
        append(left, xml, changes)
    }

    fn approaches(
        &mut self,
        line: Element<'a>,
        item: Element<'a>,
        changes: &mut Changes,
    ) -> Result<(), Diagnostic> {
        let mut xml = String::new();
        let mut keys = HashSet::new();
        for term in nodes(item, "CostApproach") {
            keys.insert(cost_key(term));
            xml.push_str(&self.fragment(line, term)?);
        }
        for old in nodes(line, "CostApproach").filter(|n| keys.contains(&cost_key(*n))) {
            changes.push((old.range(), String::new()));
        }
        append(line, xml, changes)
    }

    // GAEB 3.2 §4.6.15, 3.3/3.4 §4.6.16 and tgTextComplement:
    // numeric additions repeat their value in ComplBody. The caption and tail belong to the bill.
    fn additions(
        &mut self,
        line: Element<'a>,
        item: Element<'a>,
        changes: &mut Changes,
    ) -> Result<(), Diagnostic> {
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
            let mut xml = String::new();
            for tag in ["ComplBodyInt", "ComplBodyDec"] {
                if let Some(old) = member(gap, tag) {
                    changes.push((old.range(), String::new()));
                }
                if let Some(new) = member(answer, tag) {
                    xml.push_str(&self.fragment(gap, new)?);
                }
            }
            if let Some(empty) = gap.attribute_node("Empty") {
                changes.push((empty.range(), String::new()));
            }
            xml.push_str(&self.fragment(gap, required(answer, "ComplBody")?)?);
            changes.push((required(gap, "ComplBody")?.range(), xml));
        }
        Ok(())
    }
}
