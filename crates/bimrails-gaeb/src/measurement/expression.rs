//! Arithmetic expressions in REB takeoff rows, parsed and evaluated in exact decimals.
//! Free formulas (FN 91) and fixed-field chains (FN 00, FN 30) share one
//! evaluator; powers follow REB-VB 23.003 (2009) §2.1.4.

use super::{Edition, address, formula};
use bigdecimal::{BigDecimal, One, Signed, ToPrimitive, Zero};

pub(super) enum Value {
    Number(BigDecimal),
    Reference(String),
}

impl Value {
    pub(crate) fn resolve(
        &self,
        lookup: &impl Fn(&str) -> Option<BigDecimal>,
    ) -> Option<BigDecimal> {
        match self {
            Self::Number(n) => Some(n.clone()),
            Self::Reference(target) => lookup(target),
        }
    }

    pub(crate) fn target(&self) -> Option<&str> {
        if let Self::Reference(target) = self {
            Some(target)
        } else {
            None
        }
    }

    pub(crate) fn free(text: &str) -> Option<Self> {
        if let Some(key) = address(text) {
            return Some(Self::Reference(key));
        }
        let number = crate::Decimal::parse(&text.replace(',', "."))?;
        Some(Self::Number(number.value().clone()))
    }
}

enum Op {
    Value(Value),
    Angle(String),
    Binary(char),
    Negate,
}

pub(super) struct Expression(Vec<Op>);

fn checked(n: BigDecimal) -> Option<BigDecimal> {
    (n.fractional_digit_count().unsigned_abs() <= 4096 && n.digits() <= 4096).then_some(n)
}

// REB-VB 23.003 (2009) §2.4: no rounding before the position total.
// An exact decimal quotient needs at most one extra place per denominator bit.
// Scaling the dividend prevents BigDecimal truncating it at context precision.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Zero divisors are rejected before expanding precision and testing the exact quotient"
)]
fn divide(left: &BigDecimal, right: &BigDecimal) -> Option<BigDecimal> {
    if right.is_zero() {
        return None;
    }
    let quotient = left / right;
    if &quotient * right == *left {
        return Some(quotient);
    }
    let bits = i64::try_from(right.as_bigint_and_scale().0.bits()).ok()?;
    let expanded = left.with_scale(left.fractional_digit_count() + bits) / right;
    if &expanded * right == *left {
        Some(expanded.normalized())
    } else {
        Some(quotient)
    }
}

// BigDecimal::powi rounds even integer products to context precision.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Each arbitrary precision product is checked before the next iteration"
)]
fn integer_power(base: &BigDecimal, mut n: u64) -> Option<BigDecimal> {
    let mut factor = base.normalized();
    let mut value = BigDecimal::one();
    while n > 0 {
        if n & 1 == 1 {
            value = checked(value * &factor)?;
        }
        n >>= 1;
        if n > 0 {
            factor = checked(factor.square())?;
        }
    }
    Some(value)
}

fn exact_root(base: &BigDecimal, degree: u32) -> Option<BigDecimal> {
    let (radicand, scale) = base.normalized().into_bigint_and_scale();
    if scale.checked_rem(i64::from(degree))? != 0 {
        return None;
    }
    let root_scale = scale.checked_div(i64::from(degree))?;
    let digits = radicand.to_biguint()?;
    let root = digits.nth_root(degree);
    (root.pow(degree) == digits).then(|| BigDecimal::new(root.into(), root_scale))
}

// A finite decimal exponent reduces to a fraction with only factors 2 and 5
// in the denominator. Preserve perfect roots even beyond context precision.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "The integer degree does not increase decimal scale"
)]
fn exact_fraction(base: &BigDecimal, fraction: &BigDecimal) -> Option<BigDecimal> {
    let mut value = base.clone();
    let mut numerator = fraction.normalized();
    while !numerator.is_integer() {
        let degree = if numerator.as_bigint_and_scale().0.bit(0) {
            2
        } else {
            5
        };
        value = exact_root(&value, degree)?;
        numerator = (numerator * degree).normalized();
    }
    integer_power(&value, numerator.to_u64()?)
}

// Scale to an even exponent before the integer square root, retaining
// twelve guard digits beyond the 100-digit precision used for REB functions.
fn guard_sqrt(value: &BigDecimal) -> Option<BigDecimal> {
    let scale = value
        .fractional_digit_count()
        .checked_add(224)?
        .checked_sub(i64::try_from(value.digits()).ok()?)?;
    let (radicand, even) = value
        .with_scale(scale.checked_add(scale.rem_euclid(2))?)
        .into_bigint_and_scale();
    Some(BigDecimal::new(
        radicand.to_biguint()?.sqrt().into(),
        even / 2,
    ))
}

// REB-VB 23.003 (2009) §2.1.4, p. 7 allows decimal exponents as written.
// Work from the least significant bit using x^((b+f)/2) = sqrt(x^b * x^f).
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Fixed nonzero divisors and bounded precision in the root iteration"
)]
fn fractional_power(base: &BigDecimal, fraction: &BigDecimal) -> Option<BigDecimal> {
    const BITS: u64 = 384;
    if base.is_zero() || base.is_one() {
        return Some(base.clone());
    }
    if *fraction == BigDecimal::one() / 3 {
        return Some(exact_root(base, 3).unwrap_or_else(|| base.cbrt()));
    }
    if let Some(exact) = exact_fraction(base, fraction) {
        return Some(exact);
    }
    let (coefficient, scale) = fraction.as_bigint_and_exponent();
    let bits = BigDecimal::new(coefficient << BITS, scale)
        .with_scale(0)
        .into_bigint_and_scale()
        .0;
    let mut value = BigDecimal::one();
    for bit in bits.trailing_zeros().unwrap_or(BITS)..BITS {
        if bits.bit(bit) {
            value *= base;
        }
        value = guard_sqrt(&value)?;
    }
    Some(value.with_prec(100).normalized())
}

// REB-VB 23.003 (2009) §2.1.4 excludes exponent 1 and roots of negative values.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Integer exponent subtraction and bounded arbitrary precision factors"
)]
fn power(base: &BigDecimal, exp: &BigDecimal) -> Option<BigDecimal> {
    let magnitude = exp.abs();
    if exp.is_one() || magnitude > 1024 || (base.is_zero() && !exp.is_positive()) {
        return None;
    }
    let n = magnitude.to_u64()?;
    let mut value = integer_power(base, n)?;
    if !magnitude.is_integer() {
        if base.is_negative() {
            return None;
        }
        value = checked(value * fractional_power(base, &(magnitude - n))?)?;
    }
    if exp.is_negative() {
        divide(&BigDecimal::one(), &value)
    } else {
        Some(value)
    }
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "Operands passed the precision bound and division is guarded separately"
)]
fn combine(left: BigDecimal, symbol: char, right: &BigDecimal) -> Option<BigDecimal> {
    checked(match symbol {
        '+' => left + right,
        '-' => left - right,
        '*' => left * right,
        '/' => divide(&left, right)?,
        '^' => power(&left, right)?,
        _ => return None,
    })
}

impl Expression {
    pub(crate) fn targets(&self) -> impl Iterator<Item = &str> {
        self.0.iter().filter_map(|op| {
            if let Op::Value(v) = op {
                v.target()
            } else {
                None
            }
        })
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Negation changes only the sign of the arbitrary precision coefficient"
    )]
    pub(crate) fn result(
        &self,
        lookup: &impl Fn(&str) -> Option<BigDecimal>,
    ) -> Option<BigDecimal> {
        let mut stack = vec![];
        for op in &self.0 {
            let value = match op {
                Op::Value(v) => v.resolve(lookup)?,
                Op::Angle(name) => formula::angle(name, &stack.pop()?)?,
                Op::Binary(symbol) => {
                    let right = stack.pop()?;
                    combine(stack.pop()?, *symbol, &right)?
                }
                Op::Negate => -stack.pop()?,
            };
            stack.push(value);
        }
        if stack.len() == 1 { stack.pop() } else { None }
    }

    // Both FN 00 and FN 91 give multiplication precedence over addition.
    pub(crate) fn fixed(pairs: Vec<(Value, char)>) -> Option<Self> {
        let mut output = vec![];
        let mut ops = vec![];
        let count = pairs.len();
        for (i, (value, sign)) in pairs.into_iter().enumerate() {
            output.push(Op::Value(value));
            if i.checked_add(1)? == count {
                if sign != '=' && !(count == 1 && sign == ' ') {
                    return None;
                }
                break;
            }
            let priority = precedence(sign)?;
            while ops.last().is_some_and(|&c| precedence(c) >= Some(priority)) {
                output.push(Op::Binary(ops.pop()?));
            }
            ops.push(sign);
        }
        output.extend(ops.into_iter().rev().map(Op::Binary));
        Some(Self(output))
    }

    pub(crate) fn free(input: &str, edition: Edition) -> Option<Self> {
        let mut parser = Parser {
            input: input.trim_end().strip_suffix('=')?,
            output: vec![],
        };
        parser.parse(0, 0)?;
        // REB-VB 23.003 (2009) §4.1 p. 28: previously supply angle values directly.
        if edition == Edition::Reb1979 && parser.output.iter().any(|op| matches!(op, Op::Angle(_)))
        {
            return None;
        }
        parser
            .input
            .trim()
            .is_empty()
            .then_some(Self(parser.output))
    }
}

fn precedence(c: char) -> Option<u8> {
    match c {
        '+' | '-' => Some(1),
        '*' | '/' => Some(2),
        '^' => Some(3),
        _ => None,
    }
}

struct Parser<'a> {
    input: &'a str,
    output: Vec<Op>,
}

impl Parser<'_> {
    fn consume(&mut self, token: &str) -> bool {
        self.input = self.input.trim_start();
        if let Some(rest) = self.input.strip_prefix(token) {
            self.input = rest;
            true
        } else {
            false
        }
    }

    fn atom(&mut self, depth: u8) -> Option<()> {
        self.input = self.input.trim_start();
        let len = self
            .input
            .bytes()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b',' | b'.'))
            .count();
        let (word, rest) = self.input.split_at(len);
        self.input = rest;
        if self.consume("(") {
            self.parse(0, depth.checked_add(1)?)?;
            if !self.consume(")") {
                return None;
            }
            if !word.is_empty() {
                self.output.push(Op::Angle(word.to_owned()));
            }
        } else {
            self.output.push(Op::Value(Value::free(word)?));
        }
        Some(())
    }

    fn parse(&mut self, min: u8, depth: u8) -> Option<()> {
        if depth >= 64 {
            return None;
        }
        if min == 0 && self.consume("-") {
            self.parse(3, depth.checked_add(1)?)?;
            self.output.push(Op::Negate);
        } else {
            if min == 0 {
                self.consume("+");
            }
            self.atom(depth)?;
        }
        loop {
            self.input = self.input.trim_start();
            let (symbol, width) = if self.input.starts_with("**") {
                ('^', 2)
            } else if let Some(c @ ('+' | '-' | '*' | '/')) = self.input.chars().next() {
                (c, 1)
            } else {
                break;
            };
            let priority = precedence(symbol)?;
            if priority < min {
                break;
            }
            self.input = self.input.get(width..)?;
            self.parse(
                priority.checked_add(u8::from(symbol != '^'))?,
                depth.checked_add(1)?,
            )?;
            self.output.push(Op::Binary(symbol));
        }
        Some(())
    }
}
