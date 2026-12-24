//! The formulas of REB 23.003: section 2.5.1 numbers them, and section 2.1.4
//! describes free expressions.

use super::Address;
use super::value::{Operand, Value};

/// A place for a value in a row, and the sign behind it.
#[derive(Clone, Copy)]
pub(crate) struct Cell {
    pub(crate) operand: Option<Operand>,
    pub(crate) sign: char,
}

/// The five places of a row.
pub(crate) type Cells = [Cell; 5];

/// What a calculation consists of.
pub(crate) enum Formula {
    /// One of the numbered formulas with its rows.
    Numbered(u8, Vec<Cells>),
    /// A free expression.
    Free(Vec<Token>),
    /// The rows do not follow the rules.
    Unknown,
}

pub(crate) enum Token {
    Operand(Operand),
    /// Name of an angle function in lower case.
    Function(String),
    /// A sign; `^` stands for `**`.
    Sign(char),
}

/// Splits an expression into tokens, up to the sign `=`.
pub(crate) fn tokens(text: &str) -> Option<Vec<Token>> {
    let (text, _) = text.split_once('=')?;
    let is_word = |c: char| c.is_ascii_alphanumeric() || matches!(c, ',' | '.');
    let (mut tokens, mut rest) = (Vec::new(), text.trim_start());
    while let Some(sign) = rest.chars().next() {
        let length = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
        let (word, behind) = rest.split_at(length);
        rest = if word.is_empty() {
            let power = rest.strip_prefix("**");
            tokens.push(Token::Sign(if power.is_some() { '^' } else { sign }));
            power.unwrap_or(&rest[sign.len_utf8()..])
        } else {
            tokens.push(if word.bytes().all(|c| c.is_ascii_alphabetic()) {
                Token::Function(word.to_ascii_lowercase())
            } else {
                Token::Operand(Operand::parse(word, 0))
            });
            behind
        }
        .trim_start();
    }
    Some(tokens)
}

impl Formula {
    /// The addresses of the results that the formula uses.
    pub(crate) fn addresses(&self) -> Vec<Address> {
        let operands: Vec<_> = match self {
            Self::Numbered(_, rows) => (rows.iter().flatten())
                .filter_map(|cell| cell.operand)
                .collect(),
            Self::Free(tokens) => (tokens.iter())
                .filter_map(|token| match token {
                    Token::Operand(operand) => Some(*operand),
                    _ => None,
                })
                .collect(),
            Self::Unknown => Vec::new(),
        };
        let address = |operand| match operand {
            Operand::Result(address) => Some(address),
            Operand::Number(_) => None,
        };
        operands.into_iter().filter_map(address).collect()
    }

    /// Calculates the formula. `result` returns the result with an address.
    pub(crate) fn value(&self, result: &dyn Fn(Address) -> Value) -> Value {
        let value = |operand: Operand| match operand {
            Operand::Number(value) => value,
            Operand::Result(address) => result(address),
        };
        match self {
            Self::Numbered(number, rows) => {
                let rows = rows.iter().map(|cells| Row {
                    values: cells.map(|cell| cell.operand.map(value)),
                    signs: cells.map(|cell| cell.sign),
                });
                let rows: Vec<_> = rows.collect();
                // Some formulas do not use every value, but all have to be right.
                let mut values = rows.iter().flat_map(|row| row.values).flatten();
                if values.any(Value::is_unknown) {
                    return Value::UNKNOWN;
                }
                numbered(*number, &rows)
            }
            Self::Free(tokens) => Expression {
                tokens,
                value: &value,
            }
            .value(),
            Self::Unknown => Value::UNKNOWN,
        }
    }
}

/// A row with the values of its operands.
struct Row {
    values: [Option<Value>; 5],
    signs: [char; 5],
}

fn numbered(number: u8, rows: &[Row]) -> Value {
    match number {
        0 => chain(rows),
        21 => path(rows, |(y, z), (next_y, next_z)| {
            ((next_y - y).squared() + (next_z - z).squared()).root()
        }),
        22 => path(rows, |(y, z), (next_y, next_z)| {
            (y + next_y) * (z - next_z) / Value::TWO
        }),
        // Several areas or lengths at each station.
        23 => stations(rows, |[_, areas @ ..]| {
            let areas = areas.iter().flatten().copied();
            areas.reduce(|a, b| a + b).unwrap_or(Value::UNKNOWN)
        }),
        // A trapezoid at each station.
        25 => stations(rows, |values| {
            let [_, h, a, b, _] = values.map(|value| value.unwrap_or(Value::UNKNOWN));
            (a + b) / Value::TWO * h
        }),
        30 => chain(rows).root(),
        31 => mean(rows, |value| value),
        32 => mean(rows, Value::squared).root(),
        _ => rows
            .first()
            .map_or(Value::UNKNOWN, |row| figure(number, row)),
    }
}

/// The formulas for a single figure. An area can have a height as an
/// additional value, which makes it a volume.
#[expect(
    clippy::many_single_char_names,
    reason = "the rules number the values, and each formula names them differently"
)]
fn figure(number: u8, row: &Row) -> Value {
    let [a, b, c, d, e] = row.values.map(|value| value.unwrap_or(Value::UNKNOWN));
    let [_, _, c_or_1, d_or_1, _] = row.values.map(|value| value.unwrap_or(Value::ONE));
    let (two, whole) = (Value::TWO, Value::whole);
    // The number of values, and the result.
    let (count, value) = match number {
        // Triangle by base and height, by two sides and the angle, by its sides
        1 => (3, a * b / two * c_or_1),
        2 => (4, a * b * c.function("sin") / two * d_or_1),
        3 => {
            let half = (a + b + c) / two;
            let area = (half * (half - a) * (half - b) * (half - c)).root();
            (4, area * d_or_1)
        }
        // Rectangle, trapezoid
        4 => (3, a * b * c_or_1),
        5 => (4, (a + b) / two * c * d_or_1),
        // Arc, sector, sector of a ring
        6 => (3, a * b.radians() * c_or_1),
        7 => (3, a.squared() * b.radians() / two * c_or_1),
        8 => {
            let squares = a.squared() - b.squared();
            (4, squares * c.radians() / two * d_or_1)
        }
        // Segment of a parabola
        9 => (3, a * b * two / whole(3) * c_or_1),
        // Area between two tangents and the arc
        10 => {
            let (half, sector) = (b / two, b.radians() / two);
            (3, a.squared() * (half.function("tan") - sector) * c_or_1)
        }
        // Lateral surface and volume of a part of a truncated cone
        11 => {
            let slant = ((a - b).squared() + d.squared()).root();
            (4, (a + b) * slant * c.radians() / two)
        }
        12 => {
            let squares = a.squared() + a * b + b.squared();
            (4, squares * c.radians() * d / whole(6))
        }
        // Prism with a sloping top
        13 => (5, a * b * (c + d + e) / whole(6)),
        // Pyramid frustum, obelisk
        14 | 15 => {
            let sum = two * a * b + two * d * e + a * e + d * b;
            (5, sum * c / whole(if number == 14 { 12 } else { 6 }))
        }
        // The hypotenuse, or another side
        20 => {
            let other = match row.signs[0] {
                '+' => b.squared(),
                '-' => -b.squared(),
                _ => Value::UNKNOWN,
            };
            (2, (a.squared() + other).root())
        }
        // Ramp
        24 => {
            let square = c.squared() - d.squared();
            let sum = a / d * square.root() + b / c * square;
            (4, a * b / two * sum)
        }
        _ => (0, Value::UNKNOWN),
    };
    // Further values mean that something else was intended.
    if row.values[count..].iter().any(Option::is_some) {
        return Value::UNKNOWN;
    }
    value
}

/// The values with the signs behind them, up to the sign `=`.
fn values(rows: &[Row]) -> Vec<(Option<Value>, char)> {
    let cells = (rows.iter()).flat_map(|row| row.values.into_iter().zip(row.signs));
    let end = cells.clone().position(|(_, sign)| sign == '=');
    cells.take(end.map_or(usize::MAX, |end| end + 1)).collect()
}

/// Values connected by signs. Products come before sums.
fn chain(rows: &[Row]) -> Value {
    let (mut sum, mut product, mut sign) = (Value::ZERO, Value::ZERO, '+');
    for (value, next) in values(rows) {
        // The places behind the last value of a row are empty.
        if value.is_none() && next == ' ' {
            continue;
        }
        let value = value.unwrap_or(Value::UNKNOWN);
        match sign {
            '+' => (sum, product) = (sum + product, value),
            '-' => (sum, product) = (sum + product, -value),
            '*' => product = product * value,
            '/' => product = product / value,
            _ => return Value::UNKNOWN,
        }
        sign = next;
    }
    sum + product
}

fn mean(rows: &[Row], part: impl Fn(Value) -> Value) -> Value {
    let values = values(rows).into_iter().filter_map(|(value, _)| value);
    let (sum, count) = values.fold((Value::ZERO, 0), |(sum, count), value| {
        (sum + part(value), count + 1)
    });
    sum / Value::whole(count)
}

type Point = (Value, Value);

/// Adds up the parts between neighbouring points. A row has the coordinates of
/// one or two points; the sign `-` behind them interrupts the line. The first
/// value of the last row is an additional factor.
fn path(rows: &[Row], part: impl Fn(Point, Point) -> Value) -> Value {
    let (mut sum, mut last): (_, Option<Point>) = (Value::ZERO, None);
    for row in rows {
        let [_, y1, z1, y2, z2] = row.values;
        let [_, _, first, _, second] = row.signs;
        for (y, z, sign) in [(y1, z1, first), (y2, z2, second)] {
            let point = match (y, z) {
                (None, None) => continue,
                (Some(y), Some(z)) => (y, z),
                _ => return Value::UNKNOWN,
            };
            if let Some(last) = last {
                sum = sum + part(last, point);
            }
            last = (sign != '-').then_some(point);
            if sign == '=' {
                break;
            }
        }
    }
    let factor = rows.last().and_then(|row| row.values[0]);
    sum * factor.unwrap_or(Value::ONE)
}

/// Adds up the volumes between neighbouring stations: their distance times the
/// mean of their areas. The first value of a row is the station.
fn stations(rows: &[Row], area: impl Fn([Option<Value>; 5]) -> Value) -> Value {
    let station = |row: &Row| (row.values[0].unwrap_or(Value::UNKNOWN), area(row.values));
    let stations: Vec<_> = rows.iter().map(station).collect();
    let parts = stations.windows(2).map(|pair| {
        let [(from, first), (to, second)] = [pair[0], pair[1]];
        (to - from) * (first + second) / Value::TWO
    });
    parts.fold(Value::ZERO, |sum, part| sum + part)
}

/// How deep parentheses may be nested. The limit turns a broken file into an
/// unknown value instead of a stack overflow.
const MAX_DEPTH: usize = 64;

/// A free expression.
struct Expression<'a> {
    tokens: &'a [Token],
    value: &'a dyn Fn(Operand) -> Value,
}

impl Expression<'_> {
    fn value(mut self) -> Value {
        let value = self.sum(0);
        if self.tokens.is_empty() {
            value
        } else {
            Value::UNKNOWN
        }
    }

    /// Takes the next token if it is one of these signs.
    fn sign(&mut self, signs: &[char]) -> Option<char> {
        match self.tokens.split_first() {
            Some((Token::Sign(sign), rest)) if signs.contains(sign) => {
                self.tokens = rest;
                Some(*sign)
            }
            _ => None,
        }
    }

    fn sum(&mut self, depth: usize) -> Value {
        let mut sum = self.product(depth);
        while let Some(sign) = self.sign(&['+', '-']) {
            let next = self.product(depth);
            sum = sum + if sign == '-' { -next } else { next };
        }
        sum
    }

    fn product(&mut self, depth: usize) -> Value {
        let mut product = self.signed(depth);
        while let Some(sign) = self.sign(&['*', '/']) {
            let next = self.signed(depth);
            product = if sign == '/' {
                product / next
            } else {
                product * next
            };
        }
        product
    }

    fn signed(&mut self, depth: usize) -> Value {
        match self.sign(&['+', '-']) {
            Some('-') => -self.power(depth),
            _ => self.power(depth),
        }
    }

    fn power(&mut self, depth: usize) -> Value {
        if depth > MAX_DEPTH {
            return Value::UNKNOWN;
        }
        let base = self.operand(depth);
        match self.sign(&['^']) {
            Some(_) => base.power(self.signed(depth + 1)),
            None => base,
        }
    }

    fn operand(&mut self, depth: usize) -> Value {
        let function = match self.tokens.split_first() {
            Some((Token::Operand(operand), rest)) => {
                self.tokens = rest;
                return (self.value)(*operand);
            }
            Some((Token::Function(name), rest)) => {
                self.tokens = rest;
                Some(name)
            }
            _ => None,
        };
        if self.sign(&['(']).is_none() {
            return Value::UNKNOWN;
        }
        let value = self.sum(depth + 1);
        if self.sign(&[')']).is_none() {
            return Value::UNKNOWN;
        }
        function.map_or(value, |name| value.function(name))
    }
}
