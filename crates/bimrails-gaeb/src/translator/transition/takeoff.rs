use super::{
    Derivation, Input, Node, Step, Writer, contract::Change, escape, field, member, scalar,
};
use crate::{
    Diagnostic, IssueData,
    translator::{
        error,
        fields::{required, text},
        items,
    },
};
use std::collections::HashSet;

impl<T: crate::TakeoffSource> crate::Translated<'_, T> {
    /// Extract X31 from embedded measurements. Supply the REB method only when
    /// absent in the source, e.g. `REB23003-2009`.
    ///
    /// # Errors
    /// Rejects incompatible phases, conflicting methods and unreadable bills.
    pub fn prepare_measurements(
        &self,
        issue: &IssueData<'_>,
        method: Option<&str>,
    ) -> Result<Derivation, crate::Error> {
        self.source
            .transfer(crate::transition::TAKEOFF, issue, Input::Takeoff(method))
    }
}

// X31 tgPrjInfoQD carries references, not the LV project description.
fn project(root: Node<'_, '_>) -> String {
    let mut xml = String::new();
    if let Some(info) = member(root, "PrjInfo") {
        for (source, target) in [("NamePrj", "RefPrjName"), ("PrjID", "RefPrjID")] {
            if let Some(value) = text(info, source) {
                field(&mut xml, target, &value);
            }
        }
    }
    if xml.is_empty() {
        xml
    } else {
        format!("<PrjInfo>{xml}</PrjInfo>")
    }
}

impl<'a> Writer<'a> {
    // GAEB 3.2–3.4 §§7.1–7.3. Item/Qty is the LV quantity. Only
    // Item/QtyDeterm carries the separate takeoff quantity and REB rows.
    pub(super) fn takeoffs(
        &mut self,
        root: Node<'a, 'a>,
        method: Option<&str>,
    ) -> Result<(), Diagnostic> {
        let profile = self.source.identified()?;
        let group = required(root, profile.family.as_str())?;
        let bill = required(group, "BoQ")?;
        let header = required(bill, "BoQInfo")?;
        self.changes
            .entry(root)
            .or_default()
            .insert("QtyDeterm", Change::Copy(vec![group]));
        self.generated(group, "PrjInfo", project(root));
        // Only two references survive, so markup inside the source PrjInfo
        // has no place in the result.
        if let Some(info) = member(root, "PrjInfo") {
            let ns = info.tag_name().namespace();
            for child in info.descendants().skip(1) {
                if !child.is_text()
                    && (!child.is_element() || child.tag_name().namespace() != ns)
                    && child
                        .parent()
                        .is_some_and(|p| p.tag_name().namespace() == ns)
                {
                    self.foreign(child);
                }
            }
        }
        self.takeoff_method(group, header, method)?;
        self.replace(group, "DP", Some(self.route.target));

        // X31 tgBoQQD moves the layout and catalogues out of BoQInfo.
        let key = member(group, "AwardInfo").and_then(|n| text(n, "BoQID"));
        if self.data.boq_id.is_some() && self.data.boq_id != key.as_deref() {
            return Err(error(group, "phase.key", "X31 cannot replace BoQID"));
        }
        self.replace(bill, "RefBoQID", key.as_deref());
        self.replace(bill, "RefBoQName", text(header, "Name").as_deref());
        self.copy_fields(bill, header);
        self.measured_items(bill, profile.namespace);
        Ok(())
    }

    fn measured_items(&mut self, bill: Node<'a, 'a>, ns: &'static str) {
        let mut keep = HashSet::new();
        for item in items(bill, ns) {
            if member(item, "QtyDeterm").is_none() {
                self.skipped.insert(item);
                continue;
            }
            // tgItemQD puts CtlgAssign after QtyDeterm, unlike tgItem.
            self.changes.entry(item).or_default();
            for node in item.ancestors() {
                if !keep.insert(node) {
                    break;
                }
            }
        }
        if keep.is_empty() {
            self.open.push(error(
                bill,
                "phase.measurements",
                "no embedded Item/QtyDeterm (GAEB §7.3)",
            ));
        }
        self.skipped.extend(
            bill.descendants()
                .filter(|n| n.has_tag_name((ns, "BoQCtgy")) && !keep.contains(n)),
        );
    }

    // GAEB 3.2 §7.4, 3.3–3.4 §7.5: one REB edition per document.
    fn takeoff_method(
        &mut self,
        group: Node<'a, 'a>,
        header: Node<'a, 'a>,
        supplied: Option<&str>,
    ) -> Result<(), Diagnostic> {
        let info = member(header, "QtyDetermInfo");
        let known = info.and_then(|n| text(n, "MethodDescription"));
        let method = match known.as_deref().or(supplied) {
            Some(m @ ("REB23003-1979" | "REB23003-2009")) if supplied.is_none_or(|v| v == m) => m,
            Some(_) => {
                return Err(error(
                    info.unwrap_or(header),
                    "phase.method",
                    "conflicting or unsupported REB method",
                ));
            }
            None => {
                self.open.push(error(
                    header,
                    "phase.method",
                    "missing MethodDescription (GAEB §7.2.1)",
                ));
                self.generated(group, "QtyDetermInfo", "<QtyDetermInfo/>".into());
                return Ok(());
            }
        };
        if let Some(node) = info {
            self.copy(group, header, "QtyDetermInfo");
            if known.is_none() {
                self.replace(node, "MethodDescription", Some(method));
            }
        } else {
            self.generated(
                group,
                "QtyDetermInfo",
                format!(
                    "<QtyDetermInfo><MethodDescription>{method}</MethodDescription></QtyDetermInfo>"
                ),
            );
        }
        Ok(())
    }

    /// Whether the node outside the GAEB element tree is carried into an X31.
    pub(super) fn takeoff_extension(
        &mut self,
        node: Node<'a, 'a>,
        stack: &mut Vec<Step<'a>>,
    ) -> bool {
        if !matches!(self.route.strategy, super::Strategy::Takeoff) {
            return false;
        }
        if node.is_comment() {
            stack.push(Step::Xml(crate::translator::raw(node).to_owned()));
            return true;
        }
        // GAEB 3.4 §7.6 describes this BVBS extension, which is not an
        // element of tgQDetermItem in the official standalone XSD.
        if node.has_tag_name(("BVBS", "Explanation"))
            && node
                .parent_element()
                .is_some_and(|p| p.tag_name().name() == "QDetermItem")
        {
            let value = scalar(node).unwrap_or_default();
            stack.push(Step::Xml(format!(
                r#"<BVBS:Explanation xmlns:BVBS="BVBS">{}</BVBS:Explanation>"#,
                escape(&value)
            )));
            self.open.push(error(
                node,
                "phase.extension",
                "BVBS:Explanation outside X31 schema (GAEB §7.6)",
            ));
            return true;
        }
        false
    }
}
