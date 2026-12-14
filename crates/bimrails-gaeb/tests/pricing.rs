//! Published rounding examples and regression checks.
use bimrails_gaeb::{Decimal, line_amounts};

#[test]
fn double_rounding() {
    // GAEB 3.4 §4.6.17, p. 45.
    let qty = Decimal::parse("73.789").expect("quantity");
    let price = Decimal::parse("9.77").expect("price");
    let pct = Decimal::parse("1.5").expect("percentage");
    let values = line_amounts(&qty, &price, Some(&pct));
    assert_eq!(values.before_discount.to_string(), "720.92");
    assert_eq!(values.after_discount.to_string(), "710.11");
    assert_eq!(values.discount.to_string(), "10.81");
}
