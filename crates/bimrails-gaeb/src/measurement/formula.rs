//! The REB standard formulas for profiles, solids, stations, means and coordinate polylines.
//! Angles are in gon (REB-VB 23.003 (2009) §2.1.4, §2.5.1 table 1).

use bigdecimal::{BigDecimal, One, Signed, Zero};

type Row = Vec<Option<BigDecimal>>;

fn pi() -> Option<BigDecimal> {
    "3.1415926535897932384626433832795028841971693993751058209749445923078164062862089986280348253421170679".parse().ok()
}

// Reduce to 0..50 gon, where the Taylor remainder after 40 terms is below 10^-120.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Fixed series length keeps n and n times its predecessor positive and within i32"
)]
fn sine(gon: &BigDecimal) -> Option<BigDecimal> {
    let mut x = gon.abs() % BigDecimal::from(400);
    let negative = gon.is_negative() != (x > 200);
    if x > 200 {
        x = BigDecimal::from(400) - x;
    }
    if x > 100 {
        x = BigDecimal::from(200) - x;
    }
    let cosine = x > 50;
    if cosine {
        x = BigDecimal::from(100) - x;
    }
    if x.is_zero() {
        return Some(BigDecimal::from(if cosine {
            if negative { -1 } else { 1 }
        } else {
            0
        }));
    }
    x = x * pi()? / 200;
    let mut term = if cosine { BigDecimal::one() } else { x.clone() };
    let mut sum = term.clone();
    let step = -x.square();
    for i in 1..=40 {
        let n = 2 * i + i32::from(!cosine);
        term = (term * &step / (n * (n - 1))).with_prec(100);
        sum += &term;
    }
    Some(
        if negative { -sum } else { sum }
            .with_prec(100)
            .normalized(),
    )
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "The reciprocal requires magnitude above one and all series denominators are positive"
)]
fn atan(value: &BigDecimal) -> Option<BigDecimal> {
    let reciprocal = value.abs() > 1;
    let mut x = if reciprocal {
        BigDecimal::one() / value.abs()
    } else {
        value.abs()
    };
    if x == 1 {
        return Some(BigDecimal::from(if value.is_negative() { -50 } else { 50 }));
    }
    // Three half-angle steps bound the argument of the arctangent series by tan(π/32).
    for _ in 0..3 {
        x = &x / (BigDecimal::one() + (x.square() + BigDecimal::one()).sqrt()?);
    }
    let step = -x.square();
    let mut sum = x.clone();
    for k in 1..=55 {
        x = (x * &step).with_prec(100);
        sum += &x / (2 * k + 1);
    }
    let result: BigDecimal = sum * 1600 / pi()?;
    let result = if reciprocal {
        BigDecimal::from(100) - result
    } else {
        result
    };
    Some(if value.is_negative() { -result } else { result })
}

// REB-VB 23.003 (2009) §2.1.4, pp. 6–8. One revolution is 400 gon.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Zero cosine and the acos endpoint at minus one are handled separately"
)]
pub(super) fn angle(name: &str, gon: &BigDecimal) -> Option<BigDecimal> {
    let quarter = BigDecimal::from(100);
    match name.to_ascii_lowercase().as_str() {
        "sin" => sine(gon),
        "cos" => sine(&(quarter - gon)),
        "tan" => {
            let cos = sine(&(quarter - gon))?;
            if cos.is_zero() {
                return None;
            }
            Some(sine(gon)? / cos)
        }
        "atan" => atan(gon),
        "asin" => Some(2 * atan(&(gon / ((BigDecimal::one() - gon.square()).sqrt()? + 1)))?),
        "acos" if *gon == -1 => Some(BigDecimal::from(200)),
        "acos" => Some(2 * atan(&((BigDecimal::one() - gon.square()).sqrt()? / (gon + 1)))?),
        _ => None,
    }
}

// REB-VB 23.003 (2009) §2.5.1, table 1, pp. 16–17. An optional final height
// multiplies the corresponding area or arc length.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Fixed-field decimal operands and positive constant divisors"
)]
fn profile(number: u8, values: &[BigDecimal]) -> Option<BigDecimal> {
    let arity = if matches!(number, 2 | 3 | 5 | 8) {
        3
    } else {
        2
    };
    let (args, extra) = values.split_at_checked(arity)?;
    let area = match (number, args) {
        (1, [a, h]) => a * h / 2,
        (2, [a, b, alpha]) => a * b * sine(alpha)? / 2,
        (3, [a, b, c]) => {
            let s: BigDecimal = (a + b + c) / 2;
            (&s * (&s - a) * (&s - b) * (&s - c)).sqrt()?
        }
        (4, [a, b]) => a * b,
        (5, [a, b, h]) => (a + b) * h / 2,
        (6, [r, alpha]) => r * alpha * pi()? / 200,
        (7, [r, alpha]) => r.square() * alpha * pi()? / 400,
        (8, [outer, inner, alpha]) => (outer.square() - inner.square()) * alpha * pi()? / 400,
        (9, [s, h]) => s * h * 2 / 3,
        (10, [r, alpha]) if *alpha < 200 => {
            r.square() * (angle("tan", &(alpha / 2))? - alpha * pi()? / 400)
        }
        _ => return None,
    };
    match extra {
        [] => Some(area),
        [height] => Some(area * height),
        _ => None,
    }
}

// REB-VB 23.003 (2009) §2.5.1, table 1, pp. 17–19.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Formula 24 guards both variable divisors, all other divisors are positive constants"
)]
fn solid(number: u8, values: &[BigDecimal]) -> Option<BigDecimal> {
    match (number, values) {
        (11, [outer, inner, alpha, h]) => Some(
            (outer + inner) * ((outer - inner).square() + h.square()).sqrt()? * alpha * pi()? / 400,
        ),
        (12, [outer, inner, alpha, h]) => {
            Some((outer.square() + outer * inner + inner.square()) * alpha * h * pi()? / 1200)
        }
        (13, [a, h, h1, h2, h3]) => Some(a * h * (h1 + h2 + h3) / 6),
        (14 | 15, [a, b, height, c, d]) => Some(
            (a * b * 2 + c * d * 2 + a * d + c * b) * height / if number == 14 { 12 } else { 6 },
        ),
        (24, [b, h, m, n]) if !m.is_zero() && !n.is_zero() => {
            let delta = m.square() - n.square();
            Some(b * h / 2 * (b / n * delta.sqrt()? + h / m * delta))
        }
        _ => None,
    }
}

fn packed(row: &Row) -> Option<Vec<BigDecimal>> {
    let last = row.iter().rposition(Option::is_some)?;
    row.get(..=last)?.iter().cloned().collect()
}

// REB-VB 23.003 (2009) §2.5.1, table 1, p. 19. Duplicate stations are valid.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Trapezoid areas use arbitrary precision decimals and a fixed divisor of two"
)]
fn stations(number: u8, values: &[Row]) -> Option<BigDecimal> {
    if values.len() < 2 {
        return None;
    }
    let mut total = BigDecimal::zero();
    let mut previous = None;
    for row in values {
        let args = packed(row)?;
        let (station, area) = match (number, args.as_slice()) {
            (23, [s, areas @ ..]) if (1..=4).contains(&areas.len()) => {
                (s, areas.iter().sum::<BigDecimal>())
            }
            (25, [s, h, a, b]) => (s, (a + b) * h / 2),
            _ => return None,
        };
        if let Some((start, last_area)) = previous {
            if *station < start {
                return None;
            }
            total += (station - start) * (&area + last_area) / 2;
        }
        previous = Some((station.clone(), area));
    }
    Some(total)
}

// REB-VB 23.003 (2009) §2.5.1, table 1, p. 19, FN 31–32.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "The REB term count is bounded and zero is rejected before division"
)]
fn mean(number: u8, values: &[Row]) -> Option<BigDecimal> {
    let mut total = BigDecimal::zero();
    let mut count = 0_u64;
    for row in values {
        for value in packed(row)? {
            if count >= 100 {
                return None;
            }
            total += if number == 31 { value } else { value.square() };
            count += 1;
        }
    }
    if count == 0 {
        return None;
    }
    let average = total / count;
    if number == 31 {
        Some(average)
    } else {
        average.sqrt()
    }
}

pub(super) fn calculate(number: u8, values: &[Row]) -> Option<BigDecimal> {
    match (number, values) {
        (1..=10, [row]) => profile(number, &packed(row)?),
        (11..=15 | 24, [row]) => solid(number, &packed(row)?),
        (23 | 25, rows) => stations(number, rows),
        (31 | 32, rows) => mean(number, rows),
        _ => None,
    }
}

type Point<'a> = (&'a BigDecimal, &'a BigDecimal, char);

fn coordinates<'a>(rows: &'a [Row], signs: &[[char; 5]]) -> Option<Vec<Point<'a>>> {
    if rows.len() != signs.len() {
        return None;
    }
    let paired = rows.first()?.get(3)?.is_some();
    let mut points = Vec::new();
    for (index, (row, sign)) in rows.iter().zip(signs).enumerate() {
        let [depth, Some(y), Some(z), next_y, next_z] = row.as_slice() else {
            return None;
        };
        let last = index.checked_add(1)? == rows.len();
        if !last && depth.is_some() {
            return None;
        }
        points.push((y, z, sign[2]));
        match (next_y, next_z) {
            (Some(y), Some(z)) if paired => points.push((y, z, sign[4])),
            (None, None) if last || !paired => (),
            _ => return None,
        }
    }
    Some(points)
}

// REB-VB 23.003 (2009) §2.1.2 and §2.5.1, table 1, pp. 18, 20.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Decimal coordinate products use arbitrary precision coefficients and a fixed divisor of two"
)]
pub(super) fn points(number: u8, values: &[Row], signs: &[[char; 5]]) -> Option<BigDecimal> {
    let points = coordinates(values, signs)?;
    let &(first_y, first_z, _) = points.first()?;
    let &(last_y, last_z, last_sign) = points.last()?;
    if last_sign == '-' || points.len() < 2 {
        return None;
    }
    if number == 22 && (points.len() < 4 || first_y != last_y || first_z != last_z) {
        return None;
    }
    let mut total = BigDecimal::zero();
    for (&(y, z, sign), &(next_y, next_z, _)) in points.iter().zip(points.iter().skip(1)) {
        match (number, sign) {
            (21, '-') => (),
            (21, _) => total += ((next_y - y).square() + (next_z - z).square()).sqrt()?,
            (22, '-') => return None,
            (22, _) => total += (y + next_y) * (z - next_z) / 2,
            _ => return None,
        }
    }
    if let Some(depth) = values.last()?.first()? {
        total *= depth;
    }
    Some(total)
}
