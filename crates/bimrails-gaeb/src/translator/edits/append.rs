//! Adds an entry at the end of a bill or category.
//! An entry appended to a bill or category gets a `BoQBody` or `Itemlist` when the parent has none.

use super::{Content, Diagnostic, Node, Place, Tree, error, open, put};

pub(super) fn destination<'a>(node: Node<'a, 'a>, ns: &str) -> Result<Node<'a, 'a>, Diagnostic> {
    if node.has_tag_name((ns, "BoQ")) || node.has_tag_name((ns, "BoQCtgy")) {
        Ok(node)
    } else {
        Err(error(node, "edit.kind", "expected a bill or category"))
    }
}

// tgBoQBody chooses between subcategories and one Itemlist, never both.
pub(super) fn addition(
    tree: &mut Tree,
    parent: Node<'_, '_>,
    container: &str,
    content: Content<'_>,
) -> Result<(), Diagnostic> {
    let ns = parent.tag_name().namespace().unwrap_or_default();
    let owner = Tree::node(parent);
    if tree.parent(owner).is_none() {
        return Err(error(
            parent,
            "edit.conflict",
            "parent was removed in this batch",
        ));
    }
    let category = container == "BoQBody";
    let body = tree.child(owner, ns, "BoQBody");
    let list = body.and_then(|b| tree.child(b, ns, "Itemlist"));
    // X83Z 3.2 tgMastAgrItems groups framework items inside the Itemlist.
    let wrap = |tree: &mut Tree, place: Place| {
        if container == "MastAgrItems" {
            Place::End(open(tree, ns, container, place))
        } else {
            place
        }
    };
    let place = match (body, list) {
        (_, Some(list)) if !category => Place::End(list),
        (Some(body), Some(list)) => {
            if tree.has_elements(list) {
                return Err(error(
                    parent,
                    "edit.kind",
                    "category cannot coexist with an item list",
                ));
            }
            tree.detach(list);
            Place::End(body)
        }
        (Some(body), None) if category => Place::End(body),
        (Some(body), None) => Place::End(open(tree, ns, "Itemlist", Place::End(body))),
        (None, _) => {
            // tgBoQCtgy permits an absent body before totals and bid details.
            let after = tree.children(owner).find(|&n| {
                matches!(
                    tree.local(n),
                    Some("Totals" | "AlterBidStatus" | "BidUpDownReq" | "BidUpDownPct" | "LotGrp")
                )
            });
            let place = after.map_or(Place::End(owner), Place::Before);
            let body = open(tree, ns, "BoQBody", place);
            if category {
                Place::End(body)
            } else {
                Place::End(open(tree, ns, "Itemlist", Place::End(body)))
            }
        }
    };
    let place = wrap(tree, place);
    put(tree, content, place, parent)
}
