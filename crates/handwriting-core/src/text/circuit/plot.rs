//! Only explicit decimal polynomials. Never evaluate arbitrary TikZ expressions.
use super::Point;

pub(super) fn decimal(value: &str) -> Option<f64> {
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    if !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let n = value.parse::<f64>().ok()?;
    (n.abs() <= 1000.).then_some(n)
}

fn polynomial(mut source: &str) -> Option<[f64; 3]> {
    let mut terms = [None; 3];
    loop {
        source = source.trim_start();
        let sign = if let Some(rest) = source.strip_prefix('-') {
            source = rest;
            -1.
        } else {
            source = source.strip_prefix('+').unwrap_or(source);
            1.
        };
        let end = source.find(['+', '-']).unwrap_or(source.len());
        let term = source[..end].trim();
        let (coefficient, power) = if let Some((factor, exponent)) = term.split_once(r"\x") {
            let coefficient = if factor.is_empty() {
                1.
            } else {
                decimal(factor.trim_end().strip_suffix('*')?.trim_end())?
            };
            let power = match exponent.trim() {
                "" => 1,
                "^2" | r"*\x" => 2,
                _ => return None,
            };
            (coefficient, power)
        } else {
            (decimal(term)?, 0)
        };
        if terms[power].replace(sign * coefficient).is_some() {
            return None;
        }
        source = &source[end..];
        if source.is_empty() {
            return Some(terms.map(Option::unwrap_or_default));
        }
    }
}

pub(super) fn sample(domain: &str, coordinates: &str) -> Option<Vec<Point>> {
    let (left, right) = domain.split_once(':')?;
    let (left, right) = (decimal(left.trim())?, decimal(right.trim())?);
    let (x, y) = coordinates.split_once(',')?;
    if x.trim() != r"\x" || left as f32 >= right as f32 {
        return None;
    }
    let [c, b, a] = polynomial(y.trim().strip_prefix('{')?.strip_suffix('}')?)?;
    let steps = if a == 0. { 1 } else { 64 };
    let mut xs: Vec<_> = (0..=steps)
        .map(|i| {
            let t = f64::from(i) / f64::from(steps);
            left * (1. - t) + right * t
        })
        .collect();
    if a != 0. {
        // Check the actual extremum even when it lies between the regular samples.
        let vertex = -b / (2. * a);
        if left < vertex && vertex < right {
            let i = xs.partition_point(|&x| x < vertex);
            if xs[i] != vertex {
                xs.insert(i, vertex);
            }
        }
    }
    xs.into_iter()
        .map(|x| {
            let y = (a * x + b) * x + c;
            (y.abs() <= 1000.).then_some(Point(x as f32, y as f32))
        })
        .collect()
}

pub(super) fn coordinates(raw: &str) -> Option<Vec<Point>> {
    let mut points = Vec::new();
    let mut rest = raw;
    loop {
        loop {
            rest = rest.trim_start();
            if let Some(comment) = rest.strip_prefix('%') {
                rest = comment.split_once('\n').map_or("", |(_, tail)| tail);
            } else {
                break;
            }
        }
        if rest.is_empty() {
            break;
        }
        let after_open = rest.strip_prefix('(')?;
        let (tuple, tail) = after_open.split_once(')')?;
        let (x, y) = tuple.split_once(',')?;
        if points.len() >= 128 {
            return None;
        }
        points.push(Point(decimal(x.trim())? as f32, decimal(y.trim())? as f32));
        rest = tail;
    }
    (points.len() >= 2).then_some(points)
}

pub(super) fn circle(center: Point, radius: f64) -> Option<Vec<Point>> {
    if !radius.is_finite() || !(0.05..=500.).contains(&radius) {
        return None;
    }
    let cx = f64::from(center.0);
    let cy = f64::from(center.1);
    if (cx + radius).abs() > 1000.
        || (cx - radius).abs() > 1000.
        || (cy + radius).abs() > 1000.
        || (cy - radius).abs() > 1000.
    {
        return None;
    }
    const SEGMENTS: usize = 64;
    let mut points = Vec::with_capacity(SEGMENTS + 1);
    for i in 0..SEGMENTS {
        let angle = i as f64 * std::f64::consts::TAU / SEGMENTS as f64;
        points.push(Point(
            (cx + radius * angle.cos()) as f32,
            (cy + radius * angle.sin()) as f32,
        ));
    }
    points.push(points[0]);
    Some(points)
}
