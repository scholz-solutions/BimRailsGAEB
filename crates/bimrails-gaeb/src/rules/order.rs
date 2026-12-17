//! Rules on call orders and delivery indicators in the trade phases X93, X94 and X96.
//! GAEB 3.1 §7.1, 3.2–3.4 §9.1.
use super::{Findings, generated};
use crate::{At, Profile, generated::central};

pub(super) fn check(root: &central::Root, profile: Profile, out: &mut Findings) {
    if profile.family != crate::Family::Order {
        return;
    }
    let Some(order) = root.gaeb().and_then(|g| g.order.as_deref()) else {
        return;
    };
    let start = out.len();
    if let Some(info) = &order.order_info
        && info.call_order.as_deref() == Some("V")
    {
        out.report(At::child(info.at, "CallOrder"), &generated::ORDER_CALL);
    }
    for item in &order.order_item {
        if item.delivery_chara.is_some() {
            out.report(
                At::child(item.at, "DeliveryChara"),
                &generated::ORDER_DELIVERY,
            );
        }
    }
    out.sort_from(start);
}
