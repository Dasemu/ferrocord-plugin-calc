//! A small, safe expression evaluator (recursive descent, `f64`).
//!
//! No `eval`, no allocation proportional to anything but the input, bounded
//! input length and nesting depth.
//!
//! Grammar (lowest to highest precedence):
//!
//! ```text
//! expr    = term (("+" | "-") term)*
//! term    = unary (("*" | "/" | "%" unary | ("of"|"de") unary))*   // `%` binary = modulo
//! unary   = ("-" | "+") unary | power
//! power   = primary ("^" unary)?                                    // right associative
//! primary = number | const | func "(" expr ")" | "(" expr ")"
//! ```
//!
//! Percentages: a `%` that is not followed by an operand is a postfix
//! percent. `15% of 230` is `34.5`; `230 + 15%` is `230 + 230 * 0.15`; a lone
//! `15%` is `0.15`. A `%` followed by an operand (`7 % 3`) is the modulo.

use std::fmt;

use crate::lang::{Lang, translate};

/// Longest accepted input, in characters.
pub const MAX_LEN: usize = 500;
/// Deepest accepted nesting (each parenthesis level uses two).
pub const MAX_DEPTH: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    /// `sin`/`cos`/`tan` take radians instead of degrees.
    pub radians: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CalcError {
    Empty,
    TooLong,
    TooDeep,
    Syntax(String),
    DivByZero,
    Domain(String),
    UnknownName(String),
    NotFinite,
}

impl CalcError {
    /// The message for a toast, in the user's language.
    pub fn message(&self, lang: Lang) -> String {
        match self {
            Self::Empty => lang
                .pick("nothing to calculate", "nada que calcular")
                .into(),
            Self::TooLong => match lang {
                Lang::En => format!("expression is longer than {MAX_LEN} characters"),
                Lang::Es => format!("la expresión tiene más de {MAX_LEN} caracteres"),
            },
            Self::TooDeep => lang
                .pick(
                    "expression is nested too deeply",
                    "la expresión tiene demasiados niveles",
                )
                .into(),
            Self::Syntax(m) | Self::Domain(m) => translate(m, lang),
            Self::DivByZero => lang.pick("division by zero", "división entre cero").into(),
            Self::UnknownName(n) => match lang {
                Lang::En => format!("unknown name '{n}'"),
                Lang::Es => format!("nombre desconocido '{n}'"),
            },
            Self::NotFinite => lang
                .pick(
                    "the result is too large or undefined",
                    "el resultado es demasiado grande o indefinido",
                )
                .into(),
        }
    }
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message(Lang::En))
    }
}

impl std::error::Error for CalcError {}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Percent,
    LParen,
    RParen,
}

/// Parses a number written with `.` or `,` as the decimal separator
/// (`3.5`, `3,5`, `.5`, `1e3`). At most one separator, no grouping.
pub fn parse_number(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let mut seps = 0;
    let mut digits = 0;
    let mut norm = String::with_capacity(s.len());
    let mut in_exp = false;
    let mut prev = ' ';
    for c in s.chars() {
        match c {
            '0'..='9' => {
                if !in_exp {
                    digits += 1;
                }
                norm.push(c);
            }
            '.' | ',' if !in_exp => {
                seps += 1;
                norm.push('.');
            }
            'e' | 'E' if !in_exp && digits > 0 => {
                in_exp = true;
                norm.push('e');
            }
            '+' | '-' if in_exp && (prev == 'e') => norm.push(c),
            _ => return None,
        }
        prev = if c == 'E' { 'e' } else { c };
    }
    if seps > 1 || digits == 0 || prev == 'e' || prev == '+' || prev == '-' {
        return None;
    }
    let v: f64 = norm.parse().ok()?;
    v.is_finite().then_some(v)
}

/// Length in chars of the number literal starting at `chars[0]`, 0 if none.
pub fn number_len(chars: &[char]) -> usize {
    let mut i = 0;
    let mut digits = 0;
    let mut seps = 0;
    while i < chars.len() {
        match chars[i] {
            '0'..='9' => digits += 1,
            '.' | ',' => {
                seps += 1;
                // "1.2.3" or "1,5,2" stay in one token so they are rejected
                // as a malformed number instead of two numbers.
            }
            _ => break,
        }
        i += 1;
    }
    if digits == 0 {
        return 0;
    }
    let _ = seps;
    // exponent: e, optional sign, at least one digit
    if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
        let mut j = i + 1;
        if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
            j += 1;
        }
        if j < chars.len() && chars[j].is_ascii_digit() {
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            i = j;
        }
    }
    i
}

fn lex(src: &str) -> Result<Vec<Tok>, CalcError> {
    let chars: Vec<char> = src.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            c if c.is_whitespace() => i += 1,
            '0'..='9' | '.' | ',' => {
                let n = number_len(&chars[i..]);
                if n == 0 {
                    return Err(CalcError::Syntax(format!("unexpected '{c}'")));
                }
                let text: String = chars[i..i + n].iter().collect();
                let v = parse_number(&text)
                    .ok_or_else(|| CalcError::Syntax(format!("invalid number '{text}'")))?;
                toks.push(Tok::Num(v));
                i += n;
            }
            '+' => {
                toks.push(Tok::Plus);
                i += 1;
            }
            '-' | '\u{2212}' => {
                toks.push(Tok::Minus);
                i += 1;
            }
            '*' | '\u{d7}' => {
                // `**` is accepted as a power operator.
                if c == '*' && chars.get(i + 1) == Some(&'*') {
                    toks.push(Tok::Caret);
                    i += 2;
                } else {
                    toks.push(Tok::Star);
                    i += 1;
                }
            }
            '/' | '\u{f7}' => {
                toks.push(Tok::Slash);
                i += 1;
            }
            '^' => {
                toks.push(Tok::Caret);
                i += 1;
            }
            '%' => {
                toks.push(Tok::Percent);
                i += 1;
            }
            '(' => {
                toks.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                toks.push(Tok::RParen);
                i += 1;
            }
            c if c.is_alphabetic() => {
                let start = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let name: String = chars[start..i].iter().collect();
                toks.push(Tok::Ident(name.to_lowercase()));
            }
            other => return Err(CalcError::Syntax(format!("unexpected '{other}'"))),
        }
    }
    Ok(toks)
}

/// A parsed term; `pct` is true when it is exactly one postfix percentage
/// (so `a + b%` can mean "b percent of a").
#[derive(Clone, Copy)]
struct Val {
    v: f64,
    pct: bool,
}

struct Parser<'a> {
    toks: &'a [Tok],
    pos: usize,
    depth: usize,
    opts: Options,
}

fn is_of(t: &Tok) -> bool {
    matches!(t, Tok::Ident(n) if n == "of" || n == "de")
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn enter(&mut self) -> Result<(), CalcError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            Err(CalcError::TooDeep)
        } else {
            Ok(())
        }
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    fn expr(&mut self) -> Result<f64, CalcError> {
        self.enter()?;
        let mut acc = self.term()?.v;
        while let Some(t) = self.peek() {
            let plus = match t {
                Tok::Plus => true,
                Tok::Minus => false,
                _ => break,
            };
            self.pos += 1;
            let r = self.term()?;
            let rhs = if r.pct { acc * r.v } else { r.v };
            acc = if plus { acc + rhs } else { acc - rhs };
        }
        self.leave();
        Ok(acc)
    }

    /// Is the `%` at `self.pos` a binary modulo (an operand follows)?
    fn percent_is_modulo(&self) -> bool {
        match self.toks.get(self.pos + 1) {
            Some(Tok::Num(_)) | Some(Tok::LParen) => true,
            Some(t @ Tok::Ident(_)) => !is_of(t),
            _ => false,
        }
    }

    fn term(&mut self) -> Result<Val, CalcError> {
        let mut x = self.unary()?;
        let mut left = if matches!(self.peek(), Some(Tok::Percent)) && !self.percent_is_modulo() {
            self.pos += 1;
            x /= 100.0;
            Val { v: x, pct: true }
        } else {
            Val { v: x, pct: false }
        };
        loop {
            match self.peek() {
                Some(Tok::Star) => {
                    self.pos += 1;
                    let r = self.unary()?;
                    left = Val {
                        v: left.v * r,
                        pct: false,
                    };
                }
                Some(Tok::Slash) => {
                    self.pos += 1;
                    let r = self.unary()?;
                    if r == 0.0 {
                        return Err(CalcError::DivByZero);
                    }
                    left = Val {
                        v: left.v / r,
                        pct: false,
                    };
                }
                Some(Tok::Percent) => {
                    // A postfix percent was handled above, so this one is a
                    // modulo (or a dangling `%`, reported by `unary`).
                    self.pos += 1;
                    let r = self.unary()?;
                    if r == 0.0 {
                        return Err(CalcError::DivByZero);
                    }
                    left = Val {
                        v: left.v % r,
                        pct: false,
                    };
                }
                Some(t) if is_of(t) => {
                    if !left.pct {
                        return Err(CalcError::Syntax(
                            "'of' needs a percentage before it (15% of 230)".into(),
                        ));
                    }
                    self.pos += 1;
                    let r = self.unary()?;
                    left = Val {
                        v: left.v * r,
                        pct: false,
                    };
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<f64, CalcError> {
        self.enter()?;
        let v = match self.peek() {
            Some(Tok::Minus) => {
                self.pos += 1;
                -self.unary()?
            }
            Some(Tok::Plus) => {
                self.pos += 1;
                self.unary()?
            }
            _ => self.power()?,
        };
        self.leave();
        Ok(v)
    }

    fn power(&mut self) -> Result<f64, CalcError> {
        let base = self.primary()?;
        if matches!(self.peek(), Some(Tok::Caret)) {
            self.pos += 1;
            let exp = self.unary()?;
            if base == 0.0 && exp < 0.0 {
                return Err(CalcError::DivByZero);
            }
            let r = base.powf(exp);
            if !r.is_finite() {
                return if base < 0.0 && exp.fract() != 0.0 {
                    Err(CalcError::Domain(
                        "a negative number has no real fractional power".into(),
                    ))
                } else {
                    Err(CalcError::NotFinite)
                };
            }
            return Ok(r);
        }
        Ok(base)
    }

    fn primary(&mut self) -> Result<f64, CalcError> {
        let Some(tok) = self.peek().cloned() else {
            return Err(CalcError::Syntax("the expression ends too early".into()));
        };
        self.pos += 1;
        match tok {
            Tok::Num(v) => Ok(v),
            Tok::LParen => {
                let v = self.expr()?;
                self.expect_rparen()?;
                Ok(v)
            }
            Tok::Ident(name) => {
                if let Some(c) = constant(&name) {
                    return Ok(c);
                }
                if !is_function(&name) {
                    return Err(CalcError::UnknownName(name));
                }
                if !matches!(self.peek(), Some(Tok::LParen)) {
                    return Err(CalcError::Syntax(format!(
                        "'{name}' needs parentheses: {name}(x)"
                    )));
                }
                self.pos += 1;
                let arg = self.expr()?;
                self.expect_rparen()?;
                apply(&name, arg, self.opts)
            }
            Tok::RParen => Err(CalcError::Syntax("unexpected ')'".into())),
            Tok::Plus | Tok::Minus => Err(CalcError::Syntax("unexpected sign".into())),
            Tok::Star | Tok::Slash | Tok::Caret | Tok::Percent => Err(CalcError::Syntax(
                "an operator is missing its left value".into(),
            )),
        }
    }

    fn expect_rparen(&mut self) -> Result<(), CalcError> {
        match self.peek() {
            Some(Tok::RParen) => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(CalcError::Syntax("missing ')'".into())),
        }
    }
}

fn constant(name: &str) -> Option<f64> {
    match name {
        "pi" | "\u{3c0}" => Some(std::f64::consts::PI),
        "e" => Some(std::f64::consts::E),
        _ => None,
    }
}

fn is_function(name: &str) -> bool {
    matches!(
        name,
        "sqrt" | "raiz" | "abs" | "round" | "floor" | "ceil" | "ln" | "log" | "sin" | "cos" | "tan"
    )
}

/// Trig results that are float noise around zero (sin(180) = 1.2e-16).
fn snap(x: f64) -> f64 {
    if x.abs() < 1e-12 { 0.0 } else { x }
}

fn apply(name: &str, x: f64, opts: Options) -> Result<f64, CalcError> {
    let r = match name {
        "sqrt" | "raiz" => {
            if x < 0.0 {
                return Err(CalcError::Domain("sqrt of a negative number".into()));
            }
            x.sqrt()
        }
        "abs" => x.abs(),
        "round" => x.round(),
        "floor" => x.floor(),
        "ceil" => x.ceil(),
        "ln" | "log" => {
            if x <= 0.0 {
                return Err(CalcError::Domain(format!("{name} needs a positive number")));
            }
            if name == "ln" { x.ln() } else { x.log10() }
        }
        "sin" | "cos" | "tan" => {
            let rad = if opts.radians { x } else { x.to_radians() };
            match name {
                "sin" => snap(rad.sin()),
                "cos" => snap(rad.cos()),
                _ => {
                    if !opts.radians && ((x - 90.0) % 180.0).abs() < 1e-9 {
                        return Err(CalcError::Domain("tan is undefined there".into()));
                    }
                    snap(rad.tan())
                }
            }
        }
        _ => return Err(CalcError::UnknownName(name.to_owned())),
    };
    if r.is_finite() {
        Ok(r)
    } else {
        Err(CalcError::NotFinite)
    }
}

/// Evaluates `src`.
pub fn eval(src: &str, opts: Options) -> Result<f64, CalcError> {
    let src = src.trim();
    if src.is_empty() {
        return Err(CalcError::Empty);
    }
    if src.chars().count() > MAX_LEN {
        return Err(CalcError::TooLong);
    }
    let toks = lex(src)?;
    let mut p = Parser {
        toks: &toks,
        pos: 0,
        depth: 0,
        opts,
    };
    let v = p.expr()?;
    if let Some(t) = p.peek() {
        return Err(CalcError::Syntax(match t {
            Tok::RParen => "unexpected ')'".to_owned(),
            Tok::Num(_) => "unexpected number (is an operator missing?)".to_owned(),
            Tok::Ident(n) => format!("unexpected '{n}'"),
            _ => "unexpected symbol".to_owned(),
        }));
    }
    if v.is_finite() {
        Ok(v)
    } else {
        Err(CalcError::NotFinite)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str) -> f64 {
        eval(s, Options::default()).unwrap()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn err(s: &str) -> CalcError {
        eval(s, Options::default()).unwrap_err()
    }

    #[test]
    fn precedence_mul_before_add() {
        assert_eq!(ev("2+3*4"), 14.0);
        assert_eq!(ev("(2+3)*4"), 20.0);
        assert_eq!(ev("10-4-3"), 3.0);
        assert_eq!(ev("100/10/5"), 2.0);
    }

    #[test]
    fn power_is_right_associative_and_beats_unary_minus() {
        assert_eq!(ev("2^3^2"), 512.0);
        assert_eq!(ev("-2^2"), -4.0);
        assert_eq!(ev("2^-1"), 0.5);
        assert_eq!(ev("2**3"), 8.0);
        assert_eq!(ev("2*3^2"), 18.0);
    }

    #[test]
    fn unary_signs() {
        assert_eq!(ev("--5"), 5.0);
        assert_eq!(ev("-(2+3)"), -5.0);
        assert_eq!(ev("+4"), 4.0);
        assert_eq!(ev("3 - -2"), 5.0);
    }

    #[test]
    fn modulo() {
        assert_eq!(ev("7 % 3"), 1.0);
        assert_eq!(ev("7%3"), 1.0);
        assert_eq!(ev("10 % (2+1)"), 1.0);
        assert_eq!(ev("2 + 7 % 4 * 2"), 8.0);
        assert_eq!(err("5 % 0"), CalcError::DivByZero);
    }

    #[test]
    fn percent_of() {
        assert!(close(ev("15% of 230"), 34.5));
        assert!(close(ev("15 % of 230"), 34.5));
        assert!(close(ev("15% de 230"), 34.5));
        assert!(close(ev("15% of 230 + 5"), 39.5));
    }

    #[test]
    fn percent_add_subtract() {
        assert!(close(ev("230 + 15%"), 264.5));
        assert!(close(ev("200 - 10%"), 180.0));
        assert!(close(ev("100 - 10% - 5%"), 85.5));
        assert!(close(ev("50%"), 0.5));
        assert!(close(ev("(100+100) + 10%"), 220.0));
    }

    #[test]
    fn percent_vs_modulo_disambiguation() {
        assert_eq!(ev("10 % 4"), 2.0);
        assert!(close(ev("10% * 4"), 0.4));
        assert!(close(ev("10%+1"), 1.1));
        assert_eq!(
            err("5 of 3"),
            CalcError::Syntax("'of' needs a percentage before it (15% of 230)".into())
        );
    }

    #[test]
    fn decimal_point_and_comma() {
        assert!(close(ev("3.5 + 1.5"), 5.0));
        assert!(close(ev("3,5 + 1,5"), 5.0));
        assert!(close(ev("3,5*2"), 7.0));
        assert!(close(ev(".5 + ,5"), 1.0));
        assert!(close(ev("2,5% of 200"), 5.0));
    }

    #[test]
    fn malformed_numbers() {
        assert!(matches!(err("1.2.3"), CalcError::Syntax(_)));
        assert!(matches!(err("1,5,2"), CalcError::Syntax(_)));
        assert!(matches!(err("1 2"), CalcError::Syntax(_)));
        assert!(matches!(err("."), CalcError::Syntax(_)));
    }

    #[test]
    fn exponent_notation() {
        assert_eq!(ev("1e3"), 1000.0);
        assert_eq!(ev("2.5e-1"), 0.25);
        assert!(matches!(err("2e"), CalcError::Syntax(_)));
    }

    #[test]
    fn constants() {
        assert!(close(ev("pi"), std::f64::consts::PI));
        assert!(close(ev("e"), std::f64::consts::E));
        assert!(close(ev("2*PI"), 2.0 * std::f64::consts::PI));
        assert!(close(ev("π"), std::f64::consts::PI));
    }

    #[test]
    fn functions() {
        assert_eq!(ev("sqrt(16)"), 4.0);
        assert_eq!(ev("raiz(9)"), 3.0);
        assert_eq!(ev("abs(-3.5)"), 3.5);
        assert_eq!(ev("round(2.5)"), 3.0);
        assert_eq!(ev("round(-2.5)"), -3.0);
        assert_eq!(ev("floor(-1.2)"), -2.0);
        assert_eq!(ev("ceil(1.2)"), 2.0);
        assert!(close(ev("ln(e)"), 1.0));
        assert!(close(ev("log(1000)"), 3.0));
        assert!(close(ev("sqrt(abs(-16)) + 1"), 5.0));
    }

    #[test]
    fn trig_degrees_default() {
        assert!(close(ev("sin(30)"), 0.5));
        assert!(close(ev("cos(60)"), 0.5));
        assert!(close(ev("tan(45)"), 1.0));
        assert_eq!(ev("sin(180)"), 0.0);
        assert_eq!(ev("cos(90)"), 0.0);
        assert!(matches!(err("tan(90)"), CalcError::Domain(_)));
        assert!(matches!(err("tan(270)"), CalcError::Domain(_)));
    }

    #[test]
    fn trig_radians_setting() {
        let r = Options { radians: true };
        assert!(close(eval("sin(pi/2)", r).unwrap(), 1.0));
        assert_eq!(eval("sin(pi)", r).unwrap(), 0.0);
        assert!(close(eval("cos(0)", r).unwrap(), 1.0));
        assert!(close(eval("tan(pi/4)", r).unwrap(), 1.0));
    }

    #[test]
    fn domain_errors() {
        assert!(matches!(err("sqrt(-1)"), CalcError::Domain(_)));
        assert!(matches!(err("ln(0)"), CalcError::Domain(_)));
        assert!(matches!(err("log(-5)"), CalcError::Domain(_)));
        assert!(matches!(err("(-8)^0.5"), CalcError::Domain(_)));
        assert_eq!(err("0^-1"), CalcError::DivByZero);
    }

    #[test]
    fn division_by_zero() {
        assert_eq!(err("1/0"), CalcError::DivByZero);
        assert_eq!(err("5/(2-2)"), CalcError::DivByZero);
    }

    #[test]
    fn overflow_is_an_error() {
        assert_eq!(err("10^1000"), CalcError::NotFinite);
        assert_eq!(err("1e308*10"), CalcError::NotFinite);
    }

    #[test]
    fn syntax_errors() {
        assert_eq!(err(""), CalcError::Empty);
        assert_eq!(err("   "), CalcError::Empty);
        assert!(matches!(err("2 +"), CalcError::Syntax(_)));
        assert!(matches!(err("(2+3"), CalcError::Syntax(_)));
        assert!(matches!(err("2+3)"), CalcError::Syntax(_)));
        assert!(matches!(err("*3"), CalcError::Syntax(_)));
        assert!(matches!(err("2 $ 3"), CalcError::Syntax(_)));
        assert!(matches!(err("sqrt 4"), CalcError::Syntax(_)));
        assert!(matches!(err("()"), CalcError::Syntax(_)));
        assert_eq!(err("foo + 1"), CalcError::UnknownName("foo".into()));
        assert_eq!(err("exec(1)"), CalcError::UnknownName("exec".into()));
    }

    #[test]
    fn length_limit() {
        let ok = format!("1{}", "+1".repeat((MAX_LEN - 1) / 2));
        assert!(ok.len() <= MAX_LEN);
        assert!(eval(&ok, Options::default()).is_ok());
        let long = "1+".repeat(MAX_LEN);
        assert_eq!(err(&long), CalcError::TooLong);
    }

    #[test]
    fn depth_limit_parentheses() {
        let n = 30;
        let ok = format!("{}1{}", "(".repeat(n), ")".repeat(n));
        assert_eq!(ev(&ok), 1.0);
        let n = 200;
        let deep = format!("{}1{}", "(".repeat(n), ")".repeat(n));
        assert_eq!(err(&deep), CalcError::TooDeep);
    }

    #[test]
    fn depth_limit_unary_and_functions() {
        let minus = format!("{}1", "-".repeat(300));
        assert_eq!(err(&minus), CalcError::TooDeep);
        let f = format!("{}1{}", "abs(".repeat(60), ")".repeat(60));
        assert_eq!(err(&f), CalcError::TooDeep);
        let pow = format!("1{}", "^2".repeat(200));
        assert_eq!(err(&pow), CalcError::TooDeep);
    }

    #[test]
    fn unicode_operators() {
        assert_eq!(ev("6 \u{d7} 7"), 42.0);
        assert_eq!(ev("8 \u{f7} 2"), 4.0);
        assert_eq!(ev("5 \u{2212} 2"), 3.0);
    }

    #[test]
    fn parse_number_helper() {
        assert_eq!(parse_number("3,5"), Some(3.5));
        assert_eq!(parse_number("-"), None);
        assert_eq!(parse_number("1e3"), Some(1000.0));
        assert_eq!(parse_number("1e"), None);
        assert_eq!(parse_number("12abc"), None);
    }
}
