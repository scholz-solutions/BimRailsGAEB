//! Numbers for calculating quantities. REB 23.003 rounds nothing but the final
//! quantity, so they are fractions as long as possible.

use std::f64::consts::PI;
use std::ops::{Add, Div, Mul, Neg, Sub};

use super::Address;
use crate::calc::{Known, Quantity, Unknown};

/// A number, or [`Value::UNKNOWN`]. Everything calculated from an unknown value
/// is unknown too.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Value {
    /// A reduced fraction with a positive denominator.
    Exact(i128, i128),
    /// The result of a root or an angle function, or a fraction with too many
    /// digits. Not a number if the value is unknown.
    Near(f64),
}

impl Value {
    pub(crate) const UNKNOWN: Self = Self::Near(f64::NAN);
    pub(crate) const ZERO: Self = Self::Exact(0, 1);
    pub(crate) const ONE: Self = Self::Exact(1, 1);
    pub(crate) const TWO: Self = Self::Exact(2, 1);
    /// The straight angle in gon.
    const HALF_TURN: f64 = 200.0;

    pub(crate) fn is_unknown(self) -> bool {
        matches!(self, Self::Near(number) if number.is_nan())
    }

    pub(crate) fn whole(number: i128) -> Self {
        Self::Exact(number, 1)
    }

    /// Parses digits with a comma or point. Without one, the last `decimals`
    /// digits are the decimals.
    pub(crate) fn parse(text: &str, decimals: usize) -> Self {
        let (whole, fraction) = text.split_once([',', '.']).unwrap_or((text, ""));
        let digits = format!("{whole}{fraction}");
        // Longer numbers do not occur, and the fraction has to fit.
        let is_number =
            (1..=30).contains(&digits.len()) && digits.bytes().all(|digit| digit.is_ascii_digit());
        let has_mark = whole.len() < text.len();
        let decimals = if has_mark { fraction.len() } else { decimals };
        let power = u32::try_from(decimals).ok().filter(|_| is_number);
        match (digits.parse(), power) {
            (Ok(digits), Some(power)) => Self::fraction(digits, 10_i128.pow(power)),
            _ => Self::UNKNOWN,
        }
    }

    fn fraction(numerator: i128, denominator: i128) -> Self {
        let (mut divisor, mut rest) = (numerator.unsigned_abs(), denominator.unsigned_abs());
        while rest != 0 {
            (divisor, rest) = (rest, divisor % rest);
        }
        match i128::try_from(divisor) {
            Ok(divisor) if divisor > 0 && denominator != 0 => {
                let divisor = divisor * denominator.signum();
                Self::Exact(numerator / divisor, denominator / divisor)
            }
            _ => Self::UNKNOWN,
        }
    }

    fn near(number: f64) -> Self {
        if number.is_finite() {
            Self::Near(number)
        } else {
            Self::UNKNOWN
        }
    }

    #[expect(clippy::cast_precision_loss, reason = "used where digits get lost")]
    fn float(self) -> f64 {
        match self {
            Self::Exact(numerator, denominator) => numerator as f64 / denominator as f64,
            Self::Near(number) => number,
        }
    }

    /// Calculates with fractions if both are and the result fits, and otherwise
    /// with floating point numbers.
    fn with(
        self,
        other: Self,
        exact: impl Fn((i128, i128), (i128, i128)) -> Option<(i128, i128)>,
        near: impl Fn(f64, f64) -> f64,
    ) -> Self {
        if let (Self::Exact(a, b), Self::Exact(c, d)) = (self, other)
            && let Some((numerator, denominator)) = exact((a, b), (c, d))
        {
            return Self::fraction(numerator, denominator);
        }
        Self::near(near(self.float(), other.float()))
    }

    pub(crate) fn squared(self) -> Self {
        self * self
    }

    pub(crate) fn root(self) -> Self {
        Self::near(self.float().sqrt())
    }

    pub(crate) fn power(self, exponent: Self) -> Self {
        // The rules forbid the exponent 1, because `125 ** 1/3` is a mistake.
        if self.is_unknown() || exponent.is_unknown() || matches!(exponent, Self::Exact(1, 1)) {
            return Self::UNKNOWN;
        }
        match exponent {
            Self::Exact(count @ 0..=30, 1) => (0..count).fold(Self::ONE, |power, _| power * self),
            Self::Exact(count @ -30..0, 1) => {
                Self::ONE / (count..0).fold(Self::ONE, |power, _| power * self)
            }
            _ => Self::near(self.float().powf(exponent.float())),
        }
    }

    /// An angle in gon, multiplied by pi and divided by 200, which gives
    /// radians.
    pub(crate) fn radians(self) -> Self {
        Self::near(self.float() * PI / Self::HALF_TURN)
    }

    /// Applies an angle function by its name in lower case. Angles are in gon.
    pub(crate) fn function(self, name: &str) -> Self {
        if let Some(result) = self.right_angle(name) {
            return result;
        }
        let (number, angle) = (self.float(), self.radians().float());
        let gon = |radians: f64| radians * Self::HALF_TURN / PI;
        Self::near(match name {
            "sin" => angle.sin(),
            "cos" => angle.cos(),
            "tan" => angle.tan(),
            "asin" => gon(number.asin()),
            "acos" => gon(number.acos()),
            "atan" => gon(number.atan()),
            _ => f64::NAN,
        })
    }

    /// The exact result of an angle function for right angles and their halves,
    /// where a floating point number would not give quite 0 or 1.
    fn right_angle(self, name: &str) -> Option<Self> {
        let Self::Exact(number, 1) = self else {
            return None;
        };
        let sine = |angle: i128| match angle.rem_euclid(400) {
            0 | 200 => Some(0),
            100 => Some(1),
            300 => Some(-1),
            _ => None,
        };
        let result = match name {
            "sin" => sine(number),
            "cos" => sine(number.checked_add(100)?),
            "tan" => match number.rem_euclid(200) {
                0 => Some(0),
                50 => Some(1),
                100 => return Some(Self::UNKNOWN),
                150 => Some(-1),
                _ => None,
            },
            "asin" if number.abs() <= 1 => Some(100 * number),
            "acos" if number.abs() <= 1 => Some(100 - 100 * number),
            "atan" if number.abs() <= 1 => Some(50 * number),
            _ => None,
        };
        result.map(Self::whole)
    }

    /// The quantity with three decimals.
    pub(crate) fn rounded(self) -> Known<Quantity> {
        match self {
            Self::Exact(numerator, denominator) => Quantity::from_fraction(numerator, denominator),
            Self::Near(number) => {
                let thousandths = number * 1000.0;
                // A half that lost its last digits still counts as one.
                let half = (thousandths * 2.0).round() / 2.0;
                let is_half = (thousandths - half).abs() <= thousandths.abs() * 1e-13;
                let rounded = if is_half { half } else { thousandths }.round();
                // Beyond this limit there are too many digits anyway.
                if rounded.is_nan() || rounded.abs() > 1e15 {
                    return Err(Unknown);
                }
                #[expect(clippy::cast_possible_truncation, reason = "a whole number in range")]
                Quantity::from_fraction(rounded as i128, 1000)
            }
        }
    }
}

impl Add for Value {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let exact = |(a, b): (i128, i128), (c, d): (i128, i128)| {
            let sum = a.checked_mul(d)?.checked_add(c.checked_mul(b)?)?;
            Some((sum, b.checked_mul(d)?))
        };
        self.with(other, exact, |a, b| a + b)
    }
}

impl Neg for Value {
    type Output = Self;

    fn neg(self) -> Self {
        match self {
            Self::Exact(numerator, denominator) => Self::Exact(-numerator, denominator),
            Self::Near(number) => Self::Near(-number),
        }
    }
}

impl Sub for Value {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        self + -other
    }
}

impl Mul for Value {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        let exact = |(a, b): (i128, i128), (c, d): (i128, i128)| {
            Some((a.checked_mul(c)?, b.checked_mul(d)?))
        };
        self.with(other, exact, |a, b| a * b)
    }
}

impl Div for Value {
    type Output = Self;

    /// Dividing by zero gives an unknown value.
    fn div(self, other: Self) -> Self {
        let exact = |(a, b): (i128, i128), (c, d): (i128, i128)| {
            Some((a.checked_mul(d)?, b.checked_mul(c)?))
        };
        self.with(other, exact, |a, b| a / b)
    }
}

/// What stands in the place of a number.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Operand {
    Number(Value),
    /// The result of the calculation with this address.
    Result(Address),
}

impl Operand {
    /// Parses a number with an optional sign, or an address.
    pub(crate) fn parse(text: &str, decimals: usize) -> Self {
        if let Some(address) = Address::parse(text) {
            return Self::Result(address);
        }
        Self::Number(match text.strip_prefix('-') {
            Some(text) => -Value::parse(text, decimals),
            None => Value::parse(text.strip_prefix('+').unwrap_or(text), decimals),
        })
    }
}
