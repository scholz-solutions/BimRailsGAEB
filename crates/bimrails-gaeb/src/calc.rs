//! Arithmetic for amounts of money and quantities, with the rounding and the
//! number of digits that GAEB prescribes. `model::calculation` defines which field
//! is calculated from what.
//!
//! Every step with an amount rounds to the cent, and the next one continues with
//! the rounded value. This way the result can be checked against the printed
//! figures.

use std::fmt;
use std::ops::Deref;

use crate::format;

/// Amounts in cents are below this: GAEB allows 13 digits, including the two
/// decimals (`tgDecimal_13_2`).
const AMOUNT_LIMIT: i128 = 10_i128.pow(13);

/// Longer numbers are not read, so that the product of two numbers and 100 fits
/// into an `i128`. GAEB allows at most 16 digits.
const MAX_DIGITS: u32 = 17;

/// GAEB allows nine digits in a percentage, including six decimals
/// (`tgDecimal_9_6`).
const PERCENT_DIGITS: u32 = 9;

/// A calculated field. It cannot be set, and its value in a file only counts if the file
/// lacks something to calculate it from, as in a bid.
/// [`Document::calculate`](crate::Document::calculate) fills it.
///
/// If the file states something else than the result,
/// [`Document::notices`](crate::Document::notices) says so until the result changes. Two
/// fields with the same result are equal, whatever their files state.
#[derive(Debug, Clone, Default)]
pub struct Computed<T> {
    value: T,
    /// What the file states, and the result it was compared with.
    pub(crate) stated: Option<Box<(T, T)>>,
}

impl<T: Clone + Default + PartialEq> Computed<T> {
    pub(crate) fn new(value: T) -> Self {
        Self {
            value,
            stated: None,
        }
    }

    /// A value from a file, which counts until the first calculation.
    pub(crate) fn stated(value: T) -> Self {
        let stated = (value != T::default()).then(|| Box::new((value.clone(), T::default())));
        Self { value, stated }
    }

    /// Replaces the result and keeps what the file states.
    pub(crate) fn set(&mut self, value: T) {
        self.value = value;
    }
}

impl<T: PartialEq> PartialEq for Computed<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T: Eq> Eq for Computed<T> {}

impl<T> Deref for Computed<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

/// A number that is calculated if there is something to calculate it from, and otherwise
/// stays as it is. If a file states something else than the result, the same applies as for
/// [`Computed`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Figure(pub(crate) Computed<String>);

impl Figure {
    /// Replaces the number in a field by a result.
    pub(crate) fn put(field: &mut Option<Self>, result: Option<String>) {
        match (field, result) {
            (Some(own), Some(result)) => own.0.set(result),
            (field, result) => *field = result.map(Self::from),
        }
    }
}

impl From<String> for Figure {
    fn from(number: String) -> Self {
        Self(Computed::new(number))
    }
}

impl Deref for Figure {
    type Target = String;

    fn deref(&self) -> &String {
        &self.0
    }
}

/// A result that can be compared with what a file states.
pub(crate) trait Compare: Clone + Default + PartialEq + 'static {
    /// The parts of this value that `result` has too, but with another value: how they are
    /// here, and how they are there.
    fn differences(&self, result: &Self) -> Vec<(String, String)>;
}

impl Compare for Amount {
    fn differences(&self, result: &Self) -> Vec<(String, String)> {
        let texts = (self != result).then(|| (self.to_string(), result.to_string()));
        texts.into_iter().collect()
    }
}

/// A number. `19` and `19.00` are the same.
impl Compare for String {
    fn differences(&self, result: &Self) -> Vec<(String, String)> {
        let is_same = match (Number::parse(self), Number::parse(result)) {
            (Ok(own), Ok(result)) => own.rank() == result.rank(),
            _ => self == result,
        };
        let texts = (!is_same).then(|| (self.clone(), result.clone()));
        texts.into_iter().collect()
    }
}

impl<T: Compare> Compare for Option<T> {
    fn differences(&self, result: &Self) -> Vec<(String, String)> {
        let both = self.as_ref().zip(result.as_ref());
        both.map_or_else(Vec::new, |(own, result)| own.differences(result))
    }
}

impl<T: Compare, const N: usize> Compare for [T; N]
where
    Self: Default,
{
    fn differences(&self, result: &Self) -> Vec<(String, String)> {
        let both = self.iter().zip(result);
        both.flat_map(|(own, result)| own.differences(result))
            .collect()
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

/// The result cannot be calculated: an input is not a number, or a result has
/// more digits than GAEB allows. Everything calculated from it is unknown too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unknown;

pub(crate) type Known<T> = Result<T, Unknown>;

impl Amount {
    pub(crate) const ZERO: Self = Self(0);

    /// The amount in cents.
    #[must_use]
    pub fn cents(self) -> i64 {
        self.0
    }

    pub(crate) fn from_cents(cents: i128) -> Known<Self> {
        let cents = Some(cents).filter(|c| c.abs() < AMOUNT_LIMIT);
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

    /// Returns the amount reduced by `percent` percent, if there is a percentage.
    pub(crate) fn less_percent(self, percent: Option<Number>) -> Known<Self> {
        let Some(percent) = percent else {
            return Ok(self);
        };
        let whole = 100 * percent.unit();
        let product = i128::from(self.0) * (whole - percent.digits);
        Self::from_cents(divide(product, whole))
    }

    /// Returns the amount raised by `percent` percent, if there is a percentage. A
    /// negative markup has the same effect as a discount.
    pub(crate) fn plus_percent(self, percent: Option<Number>) -> Known<Self> {
        self.less_percent(percent.map(Number::negated))
    }

    /// Returns the amount in percent of `total`.
    pub(crate) fn in_percent_of(self, total: Self) -> Known<Number> {
        let dividend = 100 * 1000 * i128::from(self.0);
        Number::quantity(dividend, i128::from(total.0), PERCENT_DIGITS)?.thousandth()
    }

    /// Returns the quantity that has this total at a unit price, less a discount in
    /// percent. GAEB allows it 11 digits, including the three decimals (`tgDecimal_11_3`).
    pub(crate) fn quantity(self, price: Number, discount: Option<Number>) -> Known<Number> {
        let percent = discount.unwrap_or(Number::ZERO);
        let unit = price.unit().checked_mul(percent.unit()).ok_or(Unknown)?;
        let total = i128::from(self.0).checked_mul(unit).ok_or(Unknown)?;
        let divisor = price.digits * (100 * percent.unit() - percent.digits);
        let quantity = Number::quantity(total, divisor, 11)?;
        // The total was rounded before and after the discount, so a neighbour can fit better.
        let near = [0, -1, 1].map(|step| Number {
            digits: quantity.digits + step,
            ..quantity
        });
        let fits =
            |it: &Number| it.times(price).and_then(|it| it.less_percent(discount)) == Ok(self);
        Ok(near.into_iter().find(fits).unwrap_or(quantity))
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
}

/// Divides with commercial rounding, as GAEB and German tax law require: a half
/// is rounded away from zero. The divisor must be positive.
fn divide(dividend: i128, divisor: i128) -> i128 {
    dividend.signum() * ((2 * dividend.abs() + divisor) / (2 * divisor))
}

/// Parses an optional number.
pub(crate) fn number(text: Option<&String>) -> Known<Option<Number>> {
    text.map(|text| Number::parse(text)).transpose()
}

/// The decimal number `digits / 10^scale`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct Number {
    digits: i128,
    scale: u32,
}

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
        let (whole, fraction) = format::parts(text).ok_or(Unknown)?;
        let digits = format!("{whole}{fraction}");
        if digits.len() > MAX_DIGITS as usize {
            return Err(Unknown);
        }
        let sign = if text.starts_with('-') { -1 } else { 1 };
        Ok(Self {
            // Only zero has no digits left.
            digits: sign * digits.parse::<i128>().unwrap_or_default(),
            scale: u32::try_from(fraction.len()).map_err(|_| Unknown)?,
        })
    }

    /// Returns the quotient with three decimals. It is unknown if the divisor is
    /// zero, a number is too long to calculate with, or the result has more than
    /// `length` digits, including the decimals.
    pub(crate) fn quantity(dividend: i128, divisor: i128, length: u32) -> Known<Self> {
        // This leaves room for the factors 1000 and 2 when dividing.
        let is_short = |number: i128| number.unsigned_abs() < 1 << 110;
        if divisor == 0 || !is_short(dividend) || !is_short(divisor) {
            return Err(Unknown);
        }
        let digits = divide(1000 * dividend * divisor.signum(), divisor.abs());
        let is_short = digits.abs() < 10_i128.pow(length);
        is_short.then_some(Self { digits, scale: 3 }).ok_or(Unknown)
    }

    /// Returns `self * factor / divisor` with three decimals.
    pub(crate) fn scaled(self, factor: Self, divisor: Self) -> Known<Self> {
        let product = |numbers: [i128; 3]| {
            let mut numbers = numbers.into_iter();
            numbers.try_fold(1_i128, i128::checked_mul).ok_or(Unknown)
        };
        let dividend = product([self.digits, factor.digits, divisor.unit()])?;
        let below = product([self.unit(), factor.unit(), divisor.digits])?;
        Self::quantity(dividend, below, 13)
    }

    /// Returns the sum of two quantities.
    pub(crate) fn plus(self, other: Self) -> Known<Self> {
        let part = |it: Self, other: Self| it.digits.checked_mul(other.unit());
        let parts = part(self, other).zip(part(other, self)).ok_or(Unknown)?;
        let dividend = parts.0.checked_add(parts.1).ok_or(Unknown)?;
        let divisor = self.unit().checked_mul(other.unit()).ok_or(Unknown)?;
        Self::quantity(dividend, divisor, 11)
    }

    /// Orders parsed numbers by their value.
    fn rank(self) -> i128 {
        self.digits * 10_i128.pow(MAX_DIGITS - self.scale)
    }

    /// Returns the discount in percent that has the same effect as a markup in percent
    /// and this discount.
    pub(crate) fn after_markup(self, markup: Self) -> Known<Self> {
        let percent = |it: Self, digits| Self {
            digits: 100 * it.unit() + digits,
            scale: it.scale,
        };
        let marked_up = percent(markup, markup.digits);
        // Dividing by 0.1 instead of 100 gives six decimals.
        let tenth = Self {
            digits: 1,
            scale: 1,
        };
        let left = marked_up.scaled(percent(self, -self.digits), tenth)?;
        let digits = 100 * 1000 * left.unit() - left.digits;
        let is_short = digits.abs() < 10_i128.pow(PERCENT_DIGITS);
        let discount = is_short.then_some(Self { digits, ..left });
        discount.ok_or(Unknown)?.thousandth()
    }

    /// Returns the number divided by 1000, without trailing zeros.
    fn thousandth(self) -> Known<Self> {
        let scale = self.scale + 3;
        Self::parse(&Self { scale, ..self }.to_string())
    }

    /// Returns the factor that a percentage stands for, e.g. 0.19 for 19 percent.
    pub(crate) fn hundredth(self) -> Self {
        Self {
            scale: self.scale + 2,
            ..self
        }
    }

    fn unit(self) -> i128 {
        10_i128.pow(self.scale)
    }

    pub(crate) fn negated(self) -> Self {
        Self {
            digits: -self.digits,
            ..self
        }
    }

    /// Returns the number as an amount, rounded to the cent.
    pub(crate) fn amount(self) -> Known<Amount> {
        self.times(Self::ONE)
    }

    /// Returns the product, rounded to the cent.
    pub(crate) fn times(self, other: Self) -> Known<Amount> {
        let product = self.digits * other.digits * 100;
        Amount::from_cents(divide(product, self.unit() * other.unit()))
    }
}

/// Formats the number with its decimals. A parsed one has no trailing zeros, e.g.
/// `19` for `19.00`.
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

    /// Splits `amount`, which is the sum after a discount, in the same proportions. As
    /// GAEB defines for `TotalNetPart`, the discount is distributed, and what rounding
    /// leaves over goes to the largest part, or to the one with the higher rate if two
    /// are equal. Signs do not matter for that, so that a cancellation has the same
    /// figures. If the sum is zero there are no proportions, and the whole amount gets
    /// `rate`.
    pub(crate) fn split(&self, amount: Amount, rate: Option<Number>) -> Known<Self> {
        let total = self.sum()?;
        if total == amount && !self.0.is_empty() {
            return Ok(self.clone());
        }
        if total == Amount::ZERO {
            return Ok(Self::of(rate, amount));
        }
        let discount = amount.minus(total)?;
        let mut parts = self.clone();
        for (_, part) in &mut parts.0 {
            *part = part.plus(part.in_proportion(discount, total)?)?;
        }
        let rest = amount.minus(parts.sum()?)?;
        let own = self.0.iter().zip(&mut parts.0);
        let largest = own.max_by_key(|((rate, part), _)| (part.0.abs(), rate.map(Number::rank)));
        if let Some((_, (_, part))) = largest {
            *part = part.plus(rest)?;
        }
        Ok(parts)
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
