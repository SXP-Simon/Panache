//! Bounded decimal polynomials and safe elementary functions. Never evaluate arbitrary TikZ code.
use super::Point;
use std::f64::consts::{E, PI, TAU};

const MAX_AST_DEPTH: usize = 24;
const MAX_AST_NODES: usize = 64;
const MAX_VALUE: f64 = 1000.0;
const MAX_TRIG_SPAN: f64 = 25.0;
const MAX_TRIG_STEP: f64 = std::f64::consts::FRAC_PI_2;
const POLE_EPS: f64 = 1e-9;
const DOMAIN_EPS: f64 = 1e-12;

pub(super) fn decimal(value: &str) -> Option<f64> {
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    if !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let n = value.parse::<f64>().ok()?;
    (n.abs() <= MAX_VALUE).then_some(n)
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

fn sample_poly_points(left: f64, right: f64, [c, b, a]: [f64; 3]) -> Option<Vec<Point>> {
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
            (y.abs() <= MAX_VALUE).then_some(Point(x as f32, y as f32))
        })
        .collect()
}

pub(super) fn sample_quadratic(domain: &str, coordinates: &str) -> Option<Vec<Point>> {
    let (left, right) = domain.split_once(':')?;
    let (left, right) = (decimal(left.trim())?, decimal(right.trim())?);
    let (x, y) = coordinates.split_once(',')?;
    if x.trim() != r"\x" || left as f32 >= right as f32 {
        return None;
    }
    let coeffs = polynomial(y.trim().strip_prefix('{')?.strip_suffix('}')?)?;
    sample_poly_points(left, right, coeffs)
}

#[derive(Clone, Copy)]
enum Func {
    Sin,
    Cos,
    Tan,
    Exp,
    Ln,
    Sqrt,
    Abs,
}

enum Expr {
    Num(f64),
    Var,
    Neg(Box<Expr>),
    Bin(char, Box<Expr>, Box<Expr>),
    Call(Func, Box<Expr>),
}

#[derive(Clone, Copy)]
struct Interval {
    lo: f64,
    hi: f64,
}

impl Interval {
    fn finite(lo: f64, hi: f64) -> Option<Self> {
        (lo.is_finite() && hi.is_finite() && lo <= hi).then_some(Self { lo, hi })
    }

    fn contains_zero(self) -> bool {
        self.lo <= POLE_EPS && self.hi >= -POLE_EPS
    }

    fn mul(self, rhs: Self) -> Option<Self> {
        let products = [
            self.lo * rhs.lo,
            self.lo * rhs.hi,
            self.hi * rhs.lo,
            self.hi * rhs.hi,
        ];
        if products.iter().any(|v| !v.is_finite()) {
            return None;
        }
        Self::finite(
            products.into_iter().fold(f64::INFINITY, f64::min),
            products.into_iter().fold(f64::NEG_INFINITY, f64::max),
        )
    }

    fn sin(self) -> Option<Self> {
        if self.hi - self.lo >= TAU {
            return Some(Self { lo: -1.0, hi: 1.0 });
        }
        let mut lo = self.lo.sin().min(self.hi.sin());
        let mut hi = self.lo.sin().max(self.hi.sin());
        if ((self.lo - std::f64::consts::FRAC_PI_2) / TAU).floor()
            != ((self.hi - std::f64::consts::FRAC_PI_2) / TAU).floor()
        {
            hi = 1.0;
        }
        if ((self.lo + std::f64::consts::FRAC_PI_2) / TAU).floor()
            != ((self.hi + std::f64::consts::FRAC_PI_2) / TAU).floor()
        {
            lo = -1.0;
        }
        Self::finite(lo, hi)
    }

    fn cos(self) -> Option<Self> {
        Self::finite(
            self.lo + std::f64::consts::FRAC_PI_2,
            self.hi + std::f64::consts::FRAC_PI_2,
        )?
        .sin()
    }
}

impl Expr {
    fn has_trig(&self) -> bool {
        match self {
            Self::Num(_) | Self::Var => false,
            Self::Neg(inner) => inner.has_trig(),
            Self::Bin(_, a, b) => a.has_trig() || b.has_trig(),
            Self::Call(Func::Sin | Func::Cos | Func::Tan, _) => true,
            Self::Call(_, inner) => inner.has_trig(),
        }
    }

    fn eval(&self, x: f64) -> Option<f64> {
        let value = match self {
            Self::Num(n) => *n,
            Self::Var => x,
            Self::Neg(inner) => -inner.eval(x)?,
            Self::Bin(op, left, right) => {
                let a = left.eval(x)?;
                let b = right.eval(x)?;
                match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => {
                        if !b.is_finite() || b.abs() < POLE_EPS {
                            return None;
                        }
                        a / b
                    }
                    '^' => {
                        if a < 0.0 {
                            let rounded = b.round();
                            if (b - rounded).abs() != 0.0 || !(-64.0..=64.0).contains(&rounded) {
                                return None;
                            }
                            a.powi(rounded as i32)
                        } else if a == 0.0 && b <= 0.0 {
                            return None;
                        } else {
                            a.powf(b)
                        }
                    }
                    _ => return None,
                }
            }
            Self::Call(func, inner) => {
                let u = inner.eval(x)?;
                match func {
                    Func::Sin => u.sin(),
                    Func::Cos => u.cos(),
                    Func::Tan => {
                        if u.cos().abs() < 1e-6 {
                            return None;
                        }
                        u.tan()
                    }
                    Func::Exp => u.exp(),
                    Func::Ln => {
                        if u <= 0.0 {
                            return None;
                        }
                        u.ln()
                    }
                    Func::Sqrt => {
                        if u < 0.0 {
                            return None;
                        }
                        u.sqrt()
                    }
                    Func::Abs => u.abs(),
                }
            }
        };
        value.is_finite().then_some(value)
    }

    /// Conservative interval evaluation to reject touch-zero poles, non-monotonic tan crossings,
    /// invalid log/sqrt subintervals, and high-frequency trig aliasing.
    fn eval_interval(&self, x: Interval, check_trig_step: bool) -> Result<Interval, bool> {
        match self {
            Self::Num(n) => Interval::finite(*n, *n).ok_or(false),
            Self::Var => Ok(x),
            Self::Neg(inner) => {
                let u = inner.eval_interval(x, check_trig_step)?;
                Interval::finite(-u.hi, -u.lo).ok_or(false)
            }
            Self::Bin(op, left, right) => {
                let a = left.eval_interval(x, check_trig_step)?;
                let b = right.eval_interval(x, check_trig_step)?;
                match op {
                    '+' => Interval::finite(a.lo + b.lo, a.hi + b.hi).ok_or(false),
                    '-' => Interval::finite(a.lo - b.hi, a.hi - b.lo).ok_or(false),
                    '*' => a.mul(b).ok_or(false),
                    '/' => {
                        if b.contains_zero() {
                            return Err(false);
                        }
                        let inv = Interval::finite(1.0 / b.hi, 1.0 / b.lo).ok_or(false)?;
                        a.mul(inv).ok_or(false)
                    }
                    '^' => {
                        if b.lo <= 0.0 && a.contains_zero() {
                            return Err(false);
                        }
                        if b.lo == b.hi && (b.lo - b.lo.round()).abs() == 0.0 {
                            let n = b.lo.round() as i32;
                            if !(-64..=64).contains(&n) {
                                return Err(false);
                            }
                            if n == 0 {
                                return if a.contains_zero() {
                                    Err(false)
                                } else {
                                    Ok(Interval { lo: 1.0, hi: 1.0 })
                                };
                            }
                            if n > 0 && n % 2 == 0 {
                                let lo = if a.lo <= 0.0 && a.hi >= 0.0 {
                                    0.0
                                } else {
                                    a.lo.abs().min(a.hi.abs()).powi(n)
                                };
                                let hi = a.lo.abs().max(a.hi.abs()).powi(n);
                                return Interval::finite(lo, hi).ok_or(false);
                            }
                            if n > 0 {
                                return Interval::finite(a.lo.powi(n), a.hi.powi(n)).ok_or(false);
                            }
                            if a.contains_zero() || (n % 2 == 0 && a.lo < 0.0 && a.hi > 0.0) {
                                return Err(false);
                            }
                            let p0 = a.lo.powi(n);
                            let p1 = a.hi.powi(n);
                            return Interval::finite(p0.min(p1), p0.max(p1)).ok_or(false);
                        }
                        if a.lo < -DOMAIN_EPS {
                            return Err(false);
                        }
                        let a_lo = a.lo.max(0.0);
                        let a_hi = a.hi.max(0.0);
                        if a_lo == 0.0 && b.lo <= 0.0 {
                            return Err(false);
                        }
                        let corners = [
                            a_lo.powf(b.lo),
                            a_lo.powf(b.hi),
                            a_hi.powf(b.lo),
                            a_hi.powf(b.hi),
                        ];
                        if corners.iter().any(|v| !v.is_finite()) {
                            return Err(false);
                        }
                        Interval::finite(
                            corners.into_iter().fold(f64::INFINITY, f64::min),
                            corners.into_iter().fold(f64::NEG_INFINITY, f64::max),
                        )
                        .ok_or(false)
                    }
                    _ => Err(false),
                }
            }
            Self::Call(func, inner) => {
                let u = inner.eval_interval(x, check_trig_step)?;
                match func {
                    Func::Sin => {
                        if check_trig_step && u.hi - u.lo > MAX_TRIG_STEP {
                            return Err(true);
                        }
                        u.sin().ok_or(false)
                    }
                    Func::Cos => {
                        if check_trig_step && u.hi - u.lo > MAX_TRIG_STEP {
                            return Err(true);
                        }
                        u.cos().ok_or(false)
                    }
                    Func::Tan => {
                        if check_trig_step && u.hi - u.lo > MAX_TRIG_STEP {
                            return Err(true);
                        }
                        let k0 = (u.lo / PI + 0.5).floor();
                        let k1 = (u.hi / PI + 0.5).floor();
                        if k0 != k1 || u.lo.cos().abs() < 1e-6 || u.hi.cos().abs() < 1e-6 {
                            return Err(false);
                        }
                        Interval::finite(u.lo.tan(), u.hi.tan()).ok_or(false)
                    }
                    Func::Exp => Interval::finite(u.lo.exp(), u.hi.exp()).ok_or(false),
                    Func::Ln => {
                        if u.lo <= 0.0 {
                            return Err(false);
                        }
                        Interval::finite(u.lo.ln(), u.hi.ln()).ok_or(false)
                    }
                    Func::Sqrt => {
                        if u.lo < -DOMAIN_EPS {
                            return Err(false);
                        }
                        Interval::finite(u.lo.max(0.0).sqrt(), u.hi.max(0.0).sqrt()).ok_or(false)
                    }
                    Func::Abs => {
                        let lo = if u.lo <= 0.0 && u.hi >= 0.0 {
                            0.0
                        } else {
                            u.lo.abs().min(u.hi.abs())
                        };
                        let hi = u.lo.abs().max(u.hi.abs());
                        Interval::finite(lo, hi).ok_or(false)
                    }
                }
            }
        }
    }

    fn verify_interval(&self, x0: f64, x1: f64, depth: usize) -> Option<()> {
        let interval = Interval::finite(x0, x1)?;
        match self.eval_interval(interval, depth == 0) {
            Ok(_) => Some(()),
            Err(true) => None,
            Err(false) if depth < 6 => {
                let xm = 0.5 * (x0 + x1);
                if self.eval(xm)?.abs() > MAX_VALUE {
                    return None;
                }
                self.verify_interval(x0, xm, depth + 1)?;
                self.verify_interval(xm, x1, depth + 1)
            }
            Err(false) => None,
        }
    }
}

struct ExprParser<'a> {
    src: &'a str,
    at: usize,
    nodes: usize,
    allow_var: bool,
}

impl<'a> ExprParser<'a> {
    fn parse(src: &'a str, allow_var: bool) -> Option<Expr> {
        let mut p = Self {
            src,
            at: 0,
            nodes: 0,
            allow_var,
        };
        let expr = p.parse_add(0, true)?;
        p.skip_ws();
        (p.at == p.src.len()).then_some(expr)
    }

    fn bump_node(&mut self) -> Option<()> {
        self.nodes += 1;
        (self.nodes <= MAX_AST_NODES).then_some(())
    }

    fn skip_ws(&mut self) {
        let rest = &self.src[self.at..];
        let trimmed = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
        self.at += rest.len() - trimmed.len();
    }

    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.at).copied()
    }

    fn rest(&self) -> &'a str {
        &self.src[self.at..]
    }

    fn starts_func(&self) -> Option<Func> {
        for (name, func) in [
            ("sin", Func::Sin),
            ("cos", Func::Cos),
            ("tan", Func::Tan),
            ("exp", Func::Exp),
            ("ln", Func::Ln),
            ("sqrt", Func::Sqrt),
            ("abs", Func::Abs),
        ] {
            if let Some(after) = self.rest().strip_prefix(name)
                && !after
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphabetic)
            {
                return Some(func);
            }
        }
        None
    }

    fn starts_implicit_factor(&self) -> bool {
        let r = self.rest();
        if r.starts_with(r"\x") || r.starts_with(r"\pi") || r.starts_with('(') {
            return true;
        }
        if let Some(after) = r.strip_prefix("pi")
            && !after
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
        {
            return true;
        }
        if let Some(after) = r.strip_prefix('e')
            && !after
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
        {
            return true;
        }
        self.starts_func().is_some()
    }

    fn parse_add(&mut self, depth: usize, allow_leading_plus: bool) -> Option<Expr> {
        if depth > MAX_AST_DEPTH {
            return None;
        }
        let mut left = self.parse_mul(depth, allow_leading_plus)?;
        loop {
            self.skip_ws();
            let op = match self.peek() {
                Some(b'+') => '+',
                Some(b'-') => '-',
                _ => break,
            };
            self.at += 1;
            let right = self.parse_mul(depth, false)?;
            self.bump_node()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
        Some(left)
    }

    fn parse_mul(&mut self, depth: usize, allow_leading_plus: bool) -> Option<Expr> {
        if depth > MAX_AST_DEPTH {
            return None;
        }
        let (mut left, mut can_implicit) = self.parse_unary(depth, allow_leading_plus)?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'*') => {
                    self.at += 1;
                    let (right, right_can_implicit) = self.parse_unary(depth, false)?;
                    self.bump_node()?;
                    left = Expr::Bin('*', Box::new(left), Box::new(right));
                    can_implicit = right_can_implicit;
                }
                Some(b'/') => {
                    self.at += 1;
                    let (right, right_can_implicit) = self.parse_unary(depth, false)?;
                    self.bump_node()?;
                    left = Expr::Bin('/', Box::new(left), Box::new(right));
                    can_implicit = right_can_implicit;
                }
                _ if can_implicit && self.starts_implicit_factor() => {
                    let right = self.parse_pow(depth)?;
                    self.bump_node()?;
                    left = Expr::Bin('*', Box::new(left), Box::new(right));
                    can_implicit = true;
                }
                _ => break,
            }
        }
        Some(left)
    }

    fn parse_unary(&mut self, depth: usize, allow_leading_plus: bool) -> Option<(Expr, bool)> {
        if depth > MAX_AST_DEPTH {
            return None;
        }
        self.skip_ws();
        match self.peek() {
            Some(b'-') => {
                self.at += 1;
                let expr = self.parse_pow(depth + 1)?;
                self.bump_node()?;
                Some((Expr::Neg(Box::new(expr)), true))
            }
            Some(b'+') if allow_leading_plus => {
                self.at += 1;
                let expr = self.parse_pow(depth + 1)?;
                Some((expr, true))
            }
            _ => Some((self.parse_pow(depth)?, true)),
        }
    }

    fn parse_pow(&mut self, depth: usize) -> Option<Expr> {
        if depth > MAX_AST_DEPTH {
            return None;
        }
        let base = self.parse_primary(depth)?;
        self.skip_ws();
        if self.peek() == Some(b'^') {
            self.at += 1;
            self.skip_ws();
            let exponent = if self.peek() == Some(b'-') {
                self.at += 1;
                let inner = self.parse_pow(depth + 1)?;
                self.bump_node()?;
                Expr::Neg(Box::new(inner))
            } else {
                self.parse_pow(depth + 1)?
            };
            self.bump_node()?;
            return Some(Expr::Bin('^', Box::new(base), Box::new(exponent)));
        }
        Some(base)
    }

    fn parse_primary(&mut self, depth: usize) -> Option<Expr> {
        if depth > MAX_AST_DEPTH {
            return None;
        }
        self.skip_ws();
        if let Some(rest) = self.rest().strip_prefix(r"\x")
            && !rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        {
            if !self.allow_var {
                return None;
            }
            self.at += 2;
            self.bump_node()?;
            return Some(Expr::Var);
        }
        if let Some(rest) = self.rest().strip_prefix(r"\pi")
            && !rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        {
            self.at += 3;
            self.bump_node()?;
            return Some(Expr::Num(PI));
        }
        if let Some(rest) = self.rest().strip_prefix("pi")
            && !rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        {
            self.at += 2;
            self.bump_node()?;
            return Some(Expr::Num(PI));
        }
        if let Some(rest) = self.rest().strip_prefix('e')
            && !rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        {
            self.at += 1;
            self.bump_node()?;
            return Some(Expr::Num(E));
        }
        if let Some(func) = self.starts_func() {
            let name_len = match func {
                Func::Ln => 2,
                Func::Sin | Func::Cos | Func::Tan | Func::Exp | Func::Abs => 3,
                Func::Sqrt => 4,
            };
            self.at += name_len;
            self.skip_ws();
            if self.peek() != Some(b'(') {
                return None;
            }
            self.at += 1;
            let arg = self.parse_add(depth + 1, true)?;
            self.skip_ws();
            if matches!(func, Func::Sin | Func::Cos | Func::Tan)
                && let Some(after_r) = self.rest().strip_prefix('r')
                && after_r
                    .trim_start_matches(|c: char| c.is_ascii_whitespace())
                    .starts_with(')')
            {
                self.at += 1;
                self.skip_ws();
            }
            if self.peek() != Some(b')') {
                return None;
            }
            self.at += 1;
            self.bump_node()?;
            return Some(Expr::Call(func, Box::new(arg)));
        }
        match self.peek() {
            Some(b'(') => {
                self.at += 1;
                let expr = self.parse_add(depth + 1, true)?;
                self.skip_ws();
                if self.peek() != Some(b')') {
                    return None;
                }
                self.at += 1;
                Some(expr)
            }
            Some(b'{') => {
                self.at += 1;
                let expr = self.parse_add(depth + 1, true)?;
                self.skip_ws();
                if self.peek() != Some(b'}') {
                    return None;
                }
                self.at += 1;
                Some(expr)
            }
            Some(b'0'..=b'9' | b'.') => self.parse_number(),
            _ => None,
        }
    }

    fn parse_number(&mut self) -> Option<Expr> {
        let start = self.at;
        let bytes = self.src.as_bytes();
        let mut saw_digit = false;
        let mut saw_dot = false;
        while let Some(&b) = bytes.get(self.at) {
            if b.is_ascii_digit() {
                saw_digit = true;
                self.at += 1;
            } else if b == b'.' && !saw_dot {
                saw_dot = true;
                self.at += 1;
            } else {
                break;
            }
        }
        if !saw_digit {
            return None;
        }
        // Reject scientific notation ambiguity like 1e3 instead of parsing 1 * e * 3.
        if matches!(bytes.get(self.at), Some(b'e' | b'E'))
            && matches!(bytes.get(self.at + 1), Some(b'0'..=b'9' | b'+' | b'-'))
        {
            return None;
        }
        let n = self.src[start..self.at].parse::<f64>().ok()?;
        if !n.is_finite() || n.abs() > MAX_VALUE {
            return None;
        }
        self.bump_node()?;
        Some(Expr::Num(n))
    }
}

pub(super) fn sample(domain: &str, coordinates: &str) -> Option<(Vec<Point>, bool)> {
    let (left_raw, right_raw) = domain.split_once(':')?;
    let (left_raw, right_raw) = (left_raw.trim(), right_raw.trim());
    let (x, y) = coordinates.split_once(',')?;
    if x.trim() != r"\x" {
        return None;
    }
    let inner = y.trim().strip_prefix('{')?.strip_suffix('}')?;

    if let (Some(left), Some(right)) = (decimal(left_raw), decimal(right_raw)) {
        if left as f32 >= right as f32 {
            return None;
        }
        if let Some(coeffs) = polynomial(inner) {
            return sample_poly_points(left, right, coeffs).map(|pts| (pts, false));
        }
    }

    let left_expr = ExprParser::parse(left_raw, false)?;
    let right_expr = ExprParser::parse(right_raw, false)?;
    let left = left_expr.eval(0.0)?;
    let right = right_expr.eval(0.0)?;
    if left.abs() > MAX_VALUE || right.abs() > MAX_VALUE || left as f32 >= right as f32 {
        return None;
    }

    let expr = ExprParser::parse(inner, true)?;
    if expr.has_trig() && right - left > MAX_TRIG_SPAN {
        return None;
    }

    let steps = 96usize;
    let mut xs: Vec<f64> = (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            left * (1.0 - t) + right * t
        })
        .collect();
    if left < 0.0 && 0.0 < right {
        let i = xs.partition_point(|&v| v < 0.0);
        if xs[i] != 0.0 {
            xs.insert(i, 0.0);
        }
    }

    let mut points = Vec::with_capacity(xs.len());
    for &xv in &xs {
        let yv = expr.eval(xv)?;
        if yv.abs() > MAX_VALUE {
            return None;
        }
        points.push(Point(xv as f32, yv as f32));
    }
    for pair in xs.windows(2) {
        let (x0, x1) = (pair[0], pair[1]);
        expr.verify_interval(x0, x1, 0)?;
        let ym = expr.eval(0.5 * (x0 + x1))?;
        if ym.abs() > MAX_VALUE {
            return None;
        }
    }
    Some((points, true))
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
