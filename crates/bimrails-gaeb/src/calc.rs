//! Arithmetic for amounts of money, and the types of calculated values. Nothing
//! here depends on GAEB; `model::calculation` defines which field is calculated
//! from what.
//!
//! | Calculation | Function |
//! |---|---|
//! | quantity times price | [`Number::times`] |
//! | percentage, e.g. a markup or a tax | [`Amount::percent`] |
//! | discount as a percentage or an amount | [`Reduction`] |
//! | sum, kept separate for each tax rate | [`Parts::add`] |
//! | the same discount for all tax rates | [`Parts::split`] |
//! | taxes of a sum | [`Parts::taxes`] |
//!
//! Every step rounds to the cent, and the next one continues with the rounded
//! value. This way the result can be checked against the printed figures.

use std::fmt;
use std::ops::Deref;

/// A calculated field. It cannot be set, and its value in a file is ignored.
/// [`Document::calculate`](crate::Document::calculate) fills it.
///
/// Two `Computed` values always compare equal, because they add nothing to the
/// fields they are calculated from. A document therefore equals itself before
/// and after the calculation.
#[derive(Debug, Clone, Default)]
pub struct Computed<T>(T);

impl<T> Computed<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(value)
    }

    /// Returns the calculated value.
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

/// A discount, or an agreed amount instead of the calculated one.
#[derive(Clone, Copy)]
pub(crate) enum Reduction {
    None,
    Percent(Number),
    Amount(Amount),
    /// Replaces the amount, e.g. by a lump sum.
    To(Amount),
}

impl Reduction {
    /// A reduction by a percentage, or none if there is no percentage.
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

/// An amount of money in the currency of the bill, stored in cents.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Amount(i64);

/// Formats the amount as in the XML, e.g. `-1234.50`.
impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let cents = self.0.unsigned_abs();
        write!(f, "{sign}{}.{:02}", cents / 100, cents % 100)
    }
}

/// The amount cannot be calculated: an input is not a number, or a result has
/// more digits than GAEB allows. Everything calculated from it is unknown too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unknown;

pub(crate) type Known<T> = Result<T, Unknown>;

/// GAEB allows 13 digits, including the two decimals (`tgDecimal_13_2`).
const LIMIT: i128 = 10_i128.pow(13);

impl Amount {
    pub(crate) const ZERO: Self = Self(0);

    /// The amount in cents.
    #[must_use]
    pub fn cents(self) -> i64 {
        self.0
    }

    pub(crate) fn from_cents(cents: i128) -> Known<Self> {
        let cents = Some(cents).filter(|c| c.abs() < LIMIT);
        let cents = cents.and_then(|c| i64::try_from(c).ok());
        cents.map(Self).ok_or(Unknown)
    }

    pub(crate) fn plus(self, other: Self) -> Known<Self> {
        Self::from_cents(i128::from(self.0) + i128::from(other.0))
    }

    pub(crate) fn minus(self, other: Self) -> Known<Self> {
        Self::from_cents(i128::from(self.0) - i128::from(other.0))
    }

    /// Returns `percent` percent of the amount.
    pub(crate) fn percent(self, percent: Number) -> Known<Self> {
        let product = i128::from(self.0) * percent.digits;
        Self::from_cents(divide(product, 100 * percent.unit()))
    }

    /// Returns the amount reduced by `percent` percent.
    pub(crate) fn less_percent(self, percent: Number) -> Known<Self> {
        let whole = 100 * percent.unit();
        let product = i128::from(self.0) * (whole - percent.digits);
        Self::from_cents(divide(product, whole))
    }

    /// Scales the amount by `net / total`. A `total` of zero gives no ratio, so
    /// the amount stays as it is.
    pub(crate) fn in_proportion(self, net: Self, total: Self) -> Known<Self> {
        if total == Self::ZERO {
            return Ok(self);
        }
        let total = i128::from(total.0);
        let product = i128::from(self.0) * i128::from(net.0) * total.signum();
        Self::from_cents(divide(product, total.abs()))
    }

    /// Returns the share `part / total` of this amount as whole cents, rounded
    /// down, and the remainder of the division. `total` must not be zero.
    pub(crate) fn share(self, part: Self, total: Self) -> (i128, i128) {
        let total = i128::from(total.0);
        let product = i128::from(self.0) * i128::from(part.0) * total.signum();
        let total = total.abs();
        (product.div_euclid(total), product.rem_euclid(total))
    }
}

/// A calculated quantity, stored in thousandths of the unit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Quantity(i64);

/// Formats the quantity as in the XML, e.g. `-1234.500`.
impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let thousandths = self.0.unsigned_abs();
        write!(f, "{sign}{}.{:03}", thousandths / 1000, thousandths % 1000)
    }
}

/// GAEB allows quantities with 11 digits, including the three decimals
/// (`tgDecimal_11_3`).
const QUANTITY_LIMIT: i128 = 10_i128.pow(11);

impl Quantity {
    /// The quantity in thousandths of the unit.
    #[must_use]
    pub fn thousandths(self) -> i64 {
        self.0
    }

    /// Returns the quotient, rounded to three decimals. The denominator must be
    /// positive.
    pub(crate) fn from_fraction(numerator: i128, denominator: i128) -> Known<Self> {
        let (whole, rest) = (numerator / denominator, numerator % denominator);
        // Only the rest is multiplied, which keeps the numbers small.
        let (Some(whole), Some(rest)) = (whole.checked_mul(1000), rest.checked_mul(2000)) else {
            return Err(Unknown);
        };
        let double = denominator.checked_mul(2).ok_or(Unknown)?;
        let rest = rest.signum() * ((rest.abs() + denominator) / double);
        let thousandths = Some(whole + rest).filter(|it| it.abs() < QUANTITY_LIMIT);
        let thousandths = thousandths.and_then(|it| i64::try_from(it).ok());
        thousandths.map(Self).ok_or(Unknown)
    }
}

/// Divides with commercial rounding, as GAEB and German tax law require: a half
/// is rounded away from zero. The divisor must be positive.
fn divide(dividend: i128, divisor: i128) -> i128 {
    dividend.signum() * ((2 * dividend.abs() + divisor) / (2 * divisor))
}

/// The decimal number `digits / 10^scale`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Number {
    digits: i128,
    scale: u32,
}

/// Keeps the product of two numbers and 100 within an `i128`. GAEB allows at
/// most 16 digits.
const MAX_DIGITS: usize = 17;

impl Number {
    pub(crate) const ZERO: Self = Self {
        digits: 0,
        scale: 0,
    };

    pub(crate) const ONE: Self = Self {
        digits: 1,
        scale: 0,
    };

    /// Parses an `xs:decimal`. Trailing zeros are dropped, so `19` and `19.00`
    /// are equal.
    pub(crate) fn parse(text: &str) -> Known<Self> {
        let text = text.trim_ascii();
        let (sign, text) = match text.strip_prefix('-') {
            Some(text) => (-1, text),
            None => (1, text.strip_prefix('+').unwrap_or(text)),
        };
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let digits = format!("{whole}{}", fraction.trim_end_matches('0'));
        let is_number = !(whole.is_empty() && fraction.is_empty())
            && digits.bytes().all(|c| c.is_ascii_digit())
            && digits.trim_start_matches('0').len() <= MAX_DIGITS;
        if !is_number {
            return Err(Unknown);
        }
        let scale = u32::try_from(digits.len() - whole.len()).map_err(|_| Unknown)?;
        if scale as usize > MAX_DIGITS {
            return Err(Unknown);
        }
        let digits = digits.trim_start_matches('0');
        let digits = if digits.is_empty() { "0" } else { digits };
        let digits = digits.parse::<i128>().map_err(|_| Unknown)?;
        Ok(Self {
            digits: sign * digits,
            scale,
        })
    }

    fn unit(self) -> i128 {
        10_i128.pow(self.scale)
    }

    /// Returns the product, rounded to the cent.
    pub(crate) fn times(self, other: Self) -> Known<Amount> {
        let product = self.digits * other.digits * 100;
        Amount::from_cents(divide(product, self.unit() * other.unit()))
    }
}

/// Formats the number without trailing zeros, e.g. `19` for `19.00`.
impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.digits < 0 { "-" } else { "" };
        let (digits, unit) = (self.digits.abs(), self.unit());
        write!(f, "{sign}{}", digits / unit)?;
        match self.scale as usize {
            0 => Ok(()),
            scale => write!(f, ".{:0scale$}", digits % unit),
        }
    }
}

/// An amount split by tax rate, in the order in which the rates occur. The rate
/// is `None` where it is unknown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Parts(Vec<(Option<Number>, Amount)>);

impl Parts {
    pub(crate) fn of(rate: Option<Number>, amount: Amount) -> Self {
        Self(vec![(rate, amount)])
    }

    pub(crate) fn add(&mut self, other: &Self) -> Known<()> {
        for (rate, amount) in &other.0 {
            match self.0.iter_mut().find(|(own, _)| own == rate) {
                Some((_, own)) => *own = own.plus(*amount)?,
                None => self.0.push((*rate, *amount)),
            }
        }
        Ok(())
    }

    pub(crate) fn sum(&self) -> Known<Amount> {
        let mut amounts = self.0.iter().map(|(_, amount)| *amount);
        amounts.try_fold(Amount::ZERO, Amount::plus)
    }

    /// Splits `amount` in the same proportions. The cents left over by rounding
    /// down go to the parts with the largest remainders. If the sum is zero
    /// there are no proportions, and the whole amount gets `rate`.
    pub(crate) fn split(&self, amount: Amount, rate: Option<Number>) -> Known<Self> {
        let total = self.sum()?;
        if total == amount && !self.0.is_empty() {
            return Ok(self.clone());
        }
        if total == Amount::ZERO {
            return Ok(Self::of(rate, amount));
        }
        let shares: Vec<_> = (self.0.iter())
            .map(|(_, part)| amount.share(*part, total))
            .collect();
        let given: i128 = shares.iter().map(|(cents, _)| cents).sum();
        let left = usize::try_from(i128::from(amount.cents()) - given).unwrap_or_default();
        let mut order: Vec<_> = (0..shares.len()).collect();
        order.sort_by_key(|i| std::cmp::Reverse(shares[*i].1));
        let mut parts = Vec::new();
        for (i, (rate, _)) in self.0.iter().enumerate() {
            let is_raised = order[..left].contains(&i);
            let cents = shares[i].0 + i128::from(is_raised);
            parts.push((*rate, Amount::from_cents(cents)?));
        }
        Ok(Self(parts))
    }

    /// Returns the tax for each rate, rounded once per rate. The result is
    /// unknown if a part other than zero has no rate.
    pub(crate) fn taxes(&self) -> Known<Vec<Tax>> {
        let counts =
            |(rate, net): &&(Option<Number>, Amount)| rate.is_some() || *net != Amount::ZERO;
        let parts = self.0.iter().filter(counts);
        let taxes = parts.map(|(rate, net)| {
            let rate = rate.ok_or(Unknown)?;
            let amount = net.percent(rate)?;
            Ok(Tax {
                rate,
                net: *net,
                amount,
            })
        });
        taxes.collect()
    }
}

/// The tax for one rate.
pub(crate) struct Tax {
    pub(crate) rate: Number,
    pub(crate) net: Amount,
    pub(crate) amount: Amount,
}
