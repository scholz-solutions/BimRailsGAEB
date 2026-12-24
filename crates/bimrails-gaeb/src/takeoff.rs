//! Calculates quantities from the rows of a quantity takeoff (Aufmaß) by the
//! official rules REB 23.003 (Regelungen für die elektronische Bauabrechnung).
//! Nothing here depends on the model.
//!
//! A row has 80 characters in fixed columns:
//!
//! | Columns | Content |
//! |---|---|
//! | 1 to 11 | unused in GAEB files |
//! | 12 | index of a subtotal |
//! | 13 | mark, see [`Calculation::mark`] |
//! | 14 to 22 | explanation |
//! | 23 to 29 | minus sign and factor |
//! | 30 and 31 | number of the formula |
//! | 32 to 69 | five values with the signs between them, or a free expression |
//! | 70 to 75 | address, by which other rows refer to the result |
//! | 76 to 80 | free |
//!
//! Most numbers are written without a decimal point; the last three digits are
//! the decimals.
//!
//! A quantity is unknown if its rows do not follow the rules.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::ops::{Add, Div, Mul, Neg, Range, Sub};

use crate::calc::{Known, Number, Unknown};

/// The columns of the five values, counted from 0. A sign follows each one.
const VALUES: [Range<usize>; 5] = [31..40, 41..47, 48..54, 55..61, 62..68];
const BODY: Range<usize> = 31..69;
const LENGTH: usize = 80;
/// Digits behind the decimal point of numbers that are written without one.
const DECIMALS: usize = 3;
/// The number of the formula for free expressions.
const FREE: u8 = 91;

/// The address of a row: sheet, letter and digit, e.g. `27L0`. The rows of an
/// item are processed in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Address(u16, u8, u8);

impl Address {
    fn parse(text: &str) -> Option<Self> {
        let (sheet, [letter, digit]) = text.as_bytes().split_last_chunk()?;
        let is_address = sheet.len() <= 4
            && sheet.iter().all(u8::is_ascii_digit)
            && letter.is_ascii_alphabetic()
            && digit.is_ascii_digit();
        if !is_address {
            return None;
        }
        let number = |sheet, digit: &u8| 10 * sheet + u16::from(digit - b'0');
        let sheet = sheet.iter().fold(0, number);
        Some(Self(sheet, letter.to_ascii_uppercase(), *digit))
    }
}

/// Calculates the quantity of each item from its rows. An item gets `None` if
/// its rows contain no calculation, only texts for example.
///
/// All items are needed at once, because a row can use the results of another
/// item.
pub(crate) fn quantities(items: &[Vec<String>]) -> Vec<Option<Known<Number>>> {
    let (mut all, mut ranges) = (Vec::new(), Vec::new());
    for rows in items {
        let start = all.len();
        all.extend(calculations(rows));
        ranges.push(start..all.len());
    }
    let results = Results::of(&all, &ranges);
    let quantity = |range: Range<usize>| {
        let is_calculated = all[range.clone()].iter().any(|it| it.formula.is_some());
        is_calculated.then(|| results.sum(range).rounded())
    };
    ranges.iter().cloned().map(quantity).collect()
}

/// Calculates an expression that is not in a row. There is no result if it is not
/// an expression.
pub(crate) fn expression(text: &str) -> Known<Number> {
    let (text, _) = text.split_once('=').unwrap_or((text, ""));
    let formula = tokens(&format!("{text}=")).map_or(Formula::Unknown, Formula::Free);
    formula.value(&|_| Value::UNKNOWN).rounded()
}

/// A row, split into its columns.
struct Row {
    columns: Vec<char>,
    address: Option<Address>,
}

impl Row {
    fn parse(text: &str) -> Self {
        let mut columns: Vec<_> = text.chars().collect();
        columns.resize(LENGTH.max(columns.len()), ' ');
        let address = Address::parse(columns[69..75].iter().collect::<String>().trim_ascii());
        Self { columns, address }
    }

    fn text(&self, columns: Range<usize>) -> String {
        let text: String = self.columns[columns].iter().collect();
        text.trim_ascii().to_owned()
    }

    fn mark(&self) -> char {
        self.columns[12]
    }

    /// Whether the row belongs to a calculation. Rows with a text do not, nor do
    /// empty rows, unless they are marked as a sum.
    fn counts(&self) -> bool {
        self.mark() != '*' && (self.has_values() || matches!(self.mark(), 'Z' | 'P'))
    }

    fn has_values(&self) -> bool {
        !self.text(BODY).is_empty()
    }

    fn formula(&self) -> Option<u8> {
        self.text(29..31).parse().ok()
    }

    fn cells(&self) -> Cells {
        VALUES.map(|columns| {
            let sign = self.columns[columns.end];
            let text = self.text(columns);
            Cell {
                operand: (!text.is_empty()).then(|| Operand::parse(&text, DECIMALS)),
                sign,
            }
        })
    }

    /// The factor with the minus sign.
    fn factor(&self) -> Value {
        let text = self.text(23..29);
        let factor = if text.is_empty() {
            Value::ONE
        } else {
            Value::parse(&text, DECIMALS)
        };
        match self.columns[22] {
            ' ' | '+' => factor,
            '-' => -factor,
            _ => Value::UNKNOWN,
        }
    }

    /// Whether the calculation that starts with `first` ends in this row.
    fn is_last(&self, first: &Self) -> bool {
        match self.formula() {
            Some(FREE) => self.text(BODY).contains('='),
            Some(0) if std::ptr::eq(self, first) && self.is_single_value() => true,
            Some(0 | 21..=23 | 25 | 30..=32) => self.cells().iter().any(|cell| cell.sign == '='),
            _ => true,
        }
    }

    /// A single value needs no sign `=` behind it.
    fn is_single_value(&self) -> bool {
        let [first, others @ ..] = self.cells();
        let is_empty = |cell: &Cell| cell.operand.is_none() && cell.sign == ' ';
        first.operand.is_some() && first.sign == ' ' && others.iter().all(is_empty)
    }
}

/// A calculation of one or more rows, or only a sum.
struct Calculation {
    /// Consecutive calculations with the same index have a common subtotal.
    index: char,
    /// - `H`: an auxiliary value, which is not part of any sum
    /// - `Z`: the row stands for the subtotal instead of its own result
    /// - `P`: the row stands for the sum of the item so far
    mark: char,
    factor: Value,
    /// `None` if there is only a mark for a sum.
    formula: Option<Formula>,
    address: Option<Address>,
}

impl Calculation {
    /// Whether the result is part of sums.
    fn counts(&self) -> bool {
        self.mark != 'H'
    }
}

/// Puts the rows of an item in order and combines them to calculations.
fn calculations(rows: &[String]) -> Vec<Calculation> {
    let rows = rows.iter().map(|text| Row::parse(text));
    let mut rows: Vec<_> = rows.filter(Row::counts).collect();
    if rows.iter().all(|row| row.address.is_some()) {
        rows.sort_by_key(|row| row.address);
    }
    let (mut calculations, mut rest) = (Vec::new(), &rows[..]);
    while let Some(first) = rest.first() {
        let mut count = 1;
        let mut is_complete = !first.has_values() || first.is_last(first);
        while !is_complete
            && let Some(row) = rest.get(count)
            && row.has_values()
            && row.formula() == first.formula()
        {
            count += 1;
            is_complete = row.is_last(first);
        }
        let (own, others) = rest.split_at(count);
        rest = others;
        let last = own.last().unwrap_or(first);
        calculations.push(Calculation {
            index: last.columns[11],
            mark: last.mark(),
            factor: first.factor(),
            formula: first.has_values().then(|| formula(own, is_complete)),
            address: last.address,
        });
    }
    calculations
}

fn formula(rows: &[Row], is_complete: bool) -> Formula {
    let number = rows.first().and_then(Row::formula);
    let found = match number.filter(|_| is_complete) {
        Some(FREE) => {
            // The end of a row separates tokens like a space.
            let texts: Vec<_> = rows.iter().map(|row| row.text(BODY)).collect();
            tokens(&texts.join(" ")).map(Formula::Free)
        }
        Some(number) => {
            let rows = rows.iter().map(Row::cells).collect();
            Some(Formula::Numbered(number, rows))
        }
        None => None,
    };
    found.unwrap_or(Formula::Unknown)
}

/// The results of all calculations.
struct Results<'a> {
    calculations: &'a [Calculation],
    values: Vec<State>,
}

#[derive(Clone, Copy)]
enum State {
    New,
    /// The results it needs are being calculated.
    Open,
    Done(Value),
}

impl<'a> Results<'a> {
    /// `items` are the ranges of the calculations of each item.
    fn of(calculations: &'a [Calculation], items: &[Range<usize>]) -> Self {
        // What each address stands for: a single result or a sum. If an address
        // occurs twice, it is unknown which one is meant.
        let mut meanings: HashMap<Address, Option<Range<usize>>> = HashMap::new();
        for item in items {
            for number in item.clone() {
                if let Some(address) = calculations[number].address {
                    let meaning = summands(calculations, item.start, number);
                    let meaning = meaning.unwrap_or(number..number + 1);
                    (meanings.entry(address))
                        .and_modify(|meaning| *meaning = None)
                        .or_insert(Some(meaning));
                }
            }
        }
        let mut results = Self {
            calculations,
            values: vec![State::New; calculations.len()],
        };
        for number in 0..calculations.len() {
            results.calculate(number, &meanings);
        }
        results
    }

    /// Calculates a result after all others that it depends on. This does not
    /// call itself, because long chains would need too much memory.
    fn calculate(&mut self, number: usize, meanings: &HashMap<Address, Option<Range<usize>>>) {
        let meaning = |address: &Address| meanings.get(address).cloned().flatten();
        let mut waiting = vec![number];
        while let Some(&number) = waiting.last() {
            let it = &self.calculations[number];
            let needed = || it.formula.iter().flat_map(Formula::addresses);
            match self.values[number] {
                State::New => {
                    self.values[number] = State::Open;
                    let all = self.calculations;
                    let others = needed().filter_map(|address| meaning(&address));
                    let others = others.flat_map(|range| {
                        let is_single = range.len() == 1;
                        range.filter(move |i| is_single || all[*i].counts())
                    });
                    waiting.extend(others.filter(|i| matches!(self.values[*i], State::New)));
                }
                State::Open => {
                    let result = |address: Address| {
                        meaning(&address).map_or(Value::UNKNOWN, |range| self.meant(range))
                    };
                    let formula = it.formula.as_ref();
                    let value = formula.map_or(Value::ZERO, |it| it.value(&result));
                    self.values[number] = State::Done(it.factor * value);
                    waiting.pop();
                }
                State::Done(_) => {
                    waiting.pop();
                }
            }
        }
    }

    /// The result of a calculation. It is unknown if the calculation is still
    /// open, because then it depends on itself.
    fn value(&self, number: usize) -> Value {
        match self.values[number] {
            State::Done(value) => value,
            State::New | State::Open => Value::UNKNOWN,
        }
    }

    /// The value behind an address. An auxiliary value counts only here.
    fn meant(&self, range: Range<usize>) -> Value {
        if range.len() == 1 {
            self.value(range.start)
        } else {
            self.sum(range)
        }
    }

    fn sum(&self, range: Range<usize>) -> Value {
        let summands = range.filter(|i| self.calculations[*i].counts());
        summands.fold(Value::ZERO, |sum, i| sum + self.value(i))
    }
}

/// The calculations whose sum the calculation `number` stands for, if it is
/// marked as a sum. `start` is the first calculation of its item.
fn summands(calculations: &[Calculation], start: usize, number: usize) -> Option<Range<usize>> {
    let it = &calculations[number];
    if !matches!(it.mark, 'Z' | 'P') {
        return None;
    }
    let ends = |above: &Calculation| match it.mark {
        'Z' => above.index != it.index || matches!(above.mark, 'Z' | 'P'),
        _ => above.mark == 'P',
    };
    let first = calculations[start..number].iter().rposition(ends);
    let first = first.map_or(start, |i| start + i + 1);
    Some(first..number + 1)
}

// The formulas: section 2.5.1 of the rules numbers them, and section 2.1.4
// describes free expressions.

/// A place for a value in a row, and the sign behind it.
#[derive(Clone, Copy)]
struct Cell {
    operand: Option<Operand>,
    sign: char,
}

/// The five places of a row.
type Cells = [Cell; 5];

/// What a calculation consists of.
enum Formula {
    /// One of the numbered formulas with its rows.
    Numbered(u8, Vec<Cells>),
    /// A free expression.
    Free(Vec<Token>),
    /// The rows do not follow the rules.
    Unknown,
}

enum Token {
    Operand(Operand),
    /// Name of an angle function in lower case.
    Function(String),
    /// A sign; `^` stands for `**`.
    Sign(char),
}

/// Splits an expression into tokens, up to the sign `=`.
fn tokens(text: &str) -> Option<Vec<Token>> {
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
    fn addresses(&self) -> Vec<Address> {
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
    fn value(&self, result: &dyn Fn(Address) -> Value) -> Value {
        let value = |operand: Operand| match operand {
            Operand::Number(value) => value,
            Operand::Result(address) => result(address),
        };
        match self {
            Self::Numbered(number, rows) => {
                let rows = rows.iter().map(|cells| Operands {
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
struct Operands {
    values: [Option<Value>; 5],
    signs: [char; 5],
}

fn numbered(number: u8, rows: &[Operands]) -> Value {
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
fn figure(number: u8, row: &Operands) -> Value {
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
fn values(rows: &[Operands]) -> Vec<(Option<Value>, char)> {
    let cells = (rows.iter()).flat_map(|row| row.values.into_iter().zip(row.signs));
    let end = cells.clone().position(|(_, sign)| sign == '=');
    cells.take(end.map_or(usize::MAX, |end| end + 1)).collect()
}

/// Values connected by signs. Products come before sums.
fn chain(rows: &[Operands]) -> Value {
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

fn mean(rows: &[Operands], part: impl Fn(Value) -> Value) -> Value {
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
fn path(rows: &[Operands], part: impl Fn(Point, Point) -> Value) -> Value {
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
fn stations(rows: &[Operands], area: impl Fn([Option<Value>; 5]) -> Value) -> Value {
    let station = |row: &Operands| (row.values[0].unwrap_or(Value::UNKNOWN), area(row.values));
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

/// A number, or [`Value::UNKNOWN`]. The rules round nothing but the final
/// quantity, so numbers are fractions as long as possible. Everything calculated
/// from an unknown value is unknown too.
#[derive(Debug, Clone, Copy)]
enum Value {
    /// A reduced fraction with a positive denominator.
    Exact(i128, i128),
    /// The result of a root or an angle function, or a fraction with too many
    /// digits. Not a number if the value is unknown.
    Near(f64),
}

impl Value {
    const UNKNOWN: Self = Self::Near(f64::NAN);
    const ZERO: Self = Self::Exact(0, 1);
    const ONE: Self = Self::Exact(1, 1);
    const TWO: Self = Self::Exact(2, 1);
    /// The straight angle in gon.
    const HALF_TURN: f64 = 200.0;

    fn is_unknown(self) -> bool {
        matches!(self, Self::Near(number) if number.is_nan())
    }

    fn whole(number: i128) -> Self {
        Self::Exact(number, 1)
    }

    /// Parses digits with a comma or point. Without one, the last `decimals`
    /// digits are the decimals.
    fn parse(text: &str, decimals: usize) -> Self {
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

    fn squared(self) -> Self {
        self * self
    }

    fn root(self) -> Self {
        Self::near(self.float().sqrt())
    }

    fn power(self, exponent: Self) -> Self {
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
    fn radians(self) -> Self {
        Self::near(self.float() * PI / Self::HALF_TURN)
    }

    /// Applies an angle function by its name in lower case. Angles are in gon.
    fn function(self, name: &str) -> Self {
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
    fn rounded(self) -> Known<Number> {
        let is_short = |number: i128| number.unsigned_abs() < 1 << 110;
        match self {
            Self::Exact(numerator, denominator) if is_short(numerator) && is_short(denominator) => {
                Number::quantity(numerator, denominator)
            }
            _ => {
                let thousandths = self.float() * 1000.0;
                // A half that lost its last digits still counts as one.
                let half = (thousandths * 2.0).round() / 2.0;
                let is_half = (thousandths - half).abs() <= thousandths.abs() * 1e-13;
                let rounded = if is_half { half } else { thousandths }.round();
                // Beyond this limit there are too many digits anyway.
                if rounded.is_nan() || rounded.abs() > 1e15 {
                    return Err(Unknown);
                }
                #[expect(clippy::cast_possible_truncation, reason = "a whole number in range")]
                Number::quantity(rounded as i128, 1000)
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
enum Operand {
    Number(Value),
    /// The result of the calculation with this address.
    Result(Address),
}

impl Operand {
    /// Parses a number with an optional sign, or an address.
    fn parse(text: &str, decimals: usize) -> Self {
        if let Some(address) = Address::parse(text) {
            return Self::Result(address);
        }
        Self::Number(match text.strip_prefix('-') {
            Some(text) => -Value::parse(text, decimals),
            None => Value::parse(text.strip_prefix('+').unwrap_or(text), decimals),
        })
    }
}
