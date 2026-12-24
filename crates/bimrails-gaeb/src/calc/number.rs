//! Exact arithmetic with the numbers and amounts in cents.

use std::fmt;

use crate::xml::trim;

/// An amount of money in the currency of the bill, exact to the cent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Amount(i64);

/// As in the XML, e.g. `-1234.50`.
impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let cents = self.0.unsigned_abs();
        write!(f, "{sign}{}.{:02}", cents / 100, cents % 100)
    }
}

/// Something is no number, or an amount has more digits than GAEB allows. No
/// amount that depends on it is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unknown;

pub(crate) type Known<T> = Result<T, Unknown>;

/// An amount has at most 13 digits (`tgDecimal_13_2`).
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

    /// This many percent of the amount.
    pub(crate) fn percent(self, percent: Number) -> Known<Self> {
        let product = i128::from(self.0) * percent.digits;
        Self::from_cents(divide(product, 100 * percent.unit()))
    }

    /// The amount less this many percent.
    pub(crate) fn less_percent(self, percent: Number) -> Known<Self> {
        let whole = 100 * percent.unit();
        let product = i128::from(self.0) * (whole - percent.digits);
        Self::from_cents(divide(product, whole))
    }

    /// The amount after its total has become `net`. A total of zero says nothing
    /// about its parts.
    pub(crate) fn in_proportion(self, net: Self, total: Self) -> Known<Self> {
        if total == Self::ZERO {
            return Ok(self);
        }
        let total = i128::from(total.0);
        let product = i128::from(self.0) * i128::from(net.0) * total.signum();
        Self::from_cents(divide(product, total.abs()))
    }

    /// The part of this amount that `part` is of `total`, which is not zero:
    /// the whole cents below it, and what remains.
    pub(crate) fn share(self, part: Self, total: Self) -> (i128, i128) {
        let total = i128::from(total.0);
        let product = i128::from(self.0) * i128::from(part.0) * total.signum();
        let total = total.abs();
        (product.div_euclid(total), product.rem_euclid(total))
    }
}

/// Commercial rounding, which GAEB and the tax law demand: a half is rounded
/// away from zero. The divisor is positive.
fn divide(dividend: i128, divisor: i128) -> i128 {
    dividend.signum() * ((2 * dividend.abs() + divisor) / (2 * divisor))
}

/// A decimal number: digits, of which `scale` are after the point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Number {
    digits: i128,
    scale: u32,
}

/// So the product of two numbers and a hundred fits into an `i128`; GAEB allows
/// at most 16 digits.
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

    /// Reads an `xs:decimal`. Zeros at the end do not count, so equal numbers
    /// are equal.
    pub(crate) fn parse(text: &str) -> Known<Self> {
        let text = trim(text);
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

    /// The product as an amount.
    pub(crate) fn times(self, other: Self) -> Known<Amount> {
        let product = self.digits * other.digits * 100;
        Amount::from_cents(divide(product, self.unit() * other.unit()))
    }
}

/// The shortest text, e.g. `19` for `19.00`.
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
