//! Building blocks for amounts of money. They know nothing of bills, versions or
//! phases; the model says what is calculated from what.
//!
//! | Calculation | Building block |
//! |---|---|
//! | quantity times price | [`Number::times`] |
//! | percentage, e.g. a markup or a tax | [`Amount::percent`] |
//! | reduction by a percentage or an amount | [`Reduction`] |
//! | sum, separate for each tax rate | [`Parts::add`] |
//! | the same reduction for all tax rates | [`Parts::split`] |
//! | taxes of a sum | [`Parts::taxes`] |
//!
//! Each result is rounded to the cent, and later ones build on rounded ones: so
//! everyone can check them with what is on the paper.

mod number;
mod parts;

use std::ops::Deref;

pub use number::Amount;
pub(crate) use number::{Known, Number, Unknown};
pub(crate) use parts::{Parts, Tax};

/// A field that follows from others. Nobody can enter it, and it is not read
/// from a file: [`Document::calculate`](crate::Document::calculate) fills it.
///
/// It is no information of its own. So two values that differ only in it are
/// equal, for example before and after the calculation.
#[derive(Debug, Clone, Default)]
pub struct Computed<T>(T);

impl<T> Computed<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(value)
    }

    /// The value.
    #[must_use]
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> Deref for Computed<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> PartialEq for Computed<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<T> Eq for Computed<T> {}

/// What is taken off an amount.
#[derive(Clone, Copy)]
pub(crate) enum Reduction {
    None,
    Percent(Number),
    Amount(Amount),
    /// Another amount is agreed.
    To(Amount),
}

impl Reduction {
    /// A reduction by a percentage, if there is one.
    pub(crate) fn percent(percent: Option<Number>) -> Self {
        percent.map_or(Self::None, Self::Percent)
    }

    pub(crate) fn apply(self, amount: Amount) -> Known<Amount> {
        match self {
            Self::None => Ok(amount),
            Self::Percent(percent) => amount.less_percent(percent),
            Self::Amount(reduction) => amount.minus(reduction),
            Self::To(agreed) => Ok(agreed),
        }
    }
}
