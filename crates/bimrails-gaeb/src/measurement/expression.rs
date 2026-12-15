use super::{address, formula};
use bigdecimal::{BigDecimal, One, Signed, ToPrimitive, Zero};

pub(super) enum Value {
    Number(BigDecimal),
    Reference(String),
}

impl Value {
    pub fn resolve(&self, lookup: &impl Fn(&str) -> Option<BigDecimal>) -> Option<BigDecimal> {
        match self {
            Self::Number(n) => Some(n.clone()),
            Self::Reference(target) => lookup(target),
        }
    }

    pub fn target(&self) -> Option<&str> {
        if let Self::Reference(target) = self {
            Some(target)
        } else {
            None
        }
    }

    pub fn free(text: &str) -> Option<Self> {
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

// REB-VB 23.003 (2009) §2.1.4 excludes exponent 1 and roots of negative values.
fn power(base: &BigDecimal, exp: &BigDecimal) -> Option<BigDecimal> {
    if exp.is_one() || (base.is_zero() && !exp.is_positive()) {
        return None;
    }
    if exp.is_integer() {
        let n = exp.to_i64()?;
        if n.unsigned_abs() > 1024 {
            return None;
        }
        return checked(base.powi(n));
    }
    if base.is_negative() {
        return None;
    }
    if exp * 2 == 1 {
        return base.sqrt();
    }
    if *exp == BigDecimal::one() / 3 {
        return Some(base.cbrt());
    }
    None
}

fn combine(left: BigDecimal, symbol: char, right: &BigDecimal) -> Option<BigDecimal> {
    checked(match symbol {
        '+' => left + right,
        '-' => left - right,
        '*' => left * right,
        '/' if !right.is_zero() => left / right,
        '^' => power(&left, right)?,
        _ => return None,
    })
}

impl Expression {
    pub fn targets(&self) -> impl Iterator<Item = &str> {
        self.0.iter().filter_map(|op| {
            if let Op::Value(v) = op {
                v.target()
            } else {
                None
            }
        })
    }

    pub fn result(&self, lookup: &impl Fn(&str) -> Option<BigDecimal>) -> Option<BigDecimal> {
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
    pub fn fixed(pairs: Vec<(Value, char)>) -> Option<Self> {
        let mut output = vec![];
        let mut ops = vec![];
        let count = pairs.len();
        for (i, (value, sign)) in pairs.into_iter().enumerate() {
            output.push(Op::Value(value));
            if i + 1 == count {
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

    pub fn free(input: &str) -> Option<Self> {
        let mut parser = Parser {
            input: input.trim_end().strip_suffix('=')?,
            output: vec![],
        };
        parser.parse(0, 0)?;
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
            self.parse(0, depth + 1)?;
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
            self.parse(3, depth + 1)?;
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
            self.input = &self.input[width..];
            self.parse(priority + u8::from(symbol != '^'), depth + 1)?;
            self.output.push(Op::Binary(symbol));
        }
        Some(())
    }
}
