//! Rewrites `GAEBInfo` `Version` and `VersDate` for the target edition.

use super::{Loss, Node, Plan, Tree, path, scalar};

impl Plan<'_> {
    pub(super) fn identity(&mut self, node: Node<'_, '_>, old: &str, new: &'static str) {
        let value = scalar(node).unwrap_or_default();
        if value.trim_ascii() != old || old.len() != new.len() {
            // The unrestricted 2007-06 VersDate can equal the target month.
            // On return the target month would be read as a release identifier.
            self.losses.push(Loss {
                path: path(node),
                reason: "header value does not identify a reversible GAEB edition".into(),
                offset: node.range().start,
                original: crate::translator::raw(node).as_bytes().to_vec(),
            });
        }
        if value.trim_ascii() != new {
            self.tree.set_text(Tree::node(node), new);
        }
    }
}
