//! The launcher's expression calculator.

use super::*;

// ============================================================================
// Expression evaluator for the launcher's calculator
// ============================================================================

pub struct Calc;

impl Calc {
    pub fn try_eval(input: &str) -> Option<String> {
        static PCT_OF_RE: OnceLock<Regex> = OnceLock::new();
        static HAS_OP_RE: OnceLock<Regex> = OnceLock::new();
        static ONLY_NUM_RE: OnceLock<Regex> = OnceLock::new();

        let s = input.trim().to_lowercase();
        if s.is_empty() {
            return None;
        }
        let pct_re =
            PCT_OF_RE.get_or_init(|| Regex::new(r"^([\d.,]+)\s*%\s*(of|dari)\s*([\d.,]+)$").unwrap());
        if let Some(cap) = pct_re.captures(&s) {
            let a = cap[1].replace(',', ".").parse::<f64>().ok()?;
            let b = cap[3].replace(',', ".").parse::<f64>().ok()?;
            return Some(Self::fmt(a / 100.0 * b));
        }

        if !s.chars().any(|c| c.is_ascii_digit() || c == ')') {
            return None;
        }
        let op_re = HAS_OP_RE
            .get_or_init(|| Regex::new(r"[+\-*/^%()]|sqrt|sin|cos|tan|log|ln|abs|pi").unwrap());
        if !op_re.is_match(&s) {
            return None;
        }
        let num_re = ONLY_NUM_RE.get_or_init(|| Regex::new(r"^[\d.,]+$").unwrap());
        if num_re.is_match(&s) {
            return None;
        }

        let norm = s.replace('×', "*").replace('÷', "/").replace(',', ".");
        let mut p = CalcParser {
            chars: norm.chars().collect(),
            i: 0,
        };
        let v = p.expr()?;
        p.ws();
        if p.i != p.chars.len() || !v.is_finite() {
            return None;
        }
        Some(Self::fmt(v))
    }

    fn fmt(v: f64) -> String {
        if (v - v.round()).abs() < 1e-10 && v.abs() < 1e15 {
            format!("{:.0}", v.round())
        } else {
            let s = format!("{:.10}", v);
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    }
}

pub(super) struct CalcParser {
    chars: Vec<char>,
    i: usize,
}

impl CalcParser {
    fn ws(&mut self) {
        while self.i < self.chars.len() && self.chars[self.i].is_whitespace() {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.ws();
        if self.i < self.chars.len() && self.chars[self.i] == c {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        loop {
            if self.eat('+') {
                v += self.term()?;
            } else if self.eat('-') {
                v -= self.term()?;
            } else {
                return Some(v);
            }
        }
    }

    fn term(&mut self) -> Option<f64> {
        let mut v = self.pow()?;
        loop {
            if self.eat('*') {
                v *= self.pow()?;
            } else if self.eat('/') {
                v /= self.pow()?;
            } else if self.eat('%') {
                self.ws();
                if self.i < self.chars.len()
                    && (self.chars[self.i].is_ascii_digit()
                        || self.chars[self.i] == '('
                        || self.chars[self.i] == '.')
                {
                    v %= self.pow()?;
                } else {
                    v /= 100.0;
                }
            } else {
                return Some(v);
            }
        }
    }

    fn pow(&mut self) -> Option<f64> {
        let b = self.unary()?;
        if self.eat('^') {
            Some(b.powf(self.pow()?))
        } else {
            Some(b)
        }
    }

    fn unary(&mut self) -> Option<f64> {
        if self.eat('-') {
            return Some(-self.unary()?);
        }
        if self.eat('+') {
            return self.unary();
        }
        self.atom()
    }

    fn atom(&mut self) -> Option<f64> {
        self.ws();
        if self.eat('(') {
            let v = self.expr()?;
            if !self.eat(')') {
                return None;
            }
            return Some(v);
        }
        let st = self.i;
        while self.i < self.chars.len()
            && (self.chars[self.i].is_ascii_digit() || self.chars[self.i] == '.')
        {
            self.i += 1;
        }
        if self.i > st {
            let num_s: String = self.chars[st..self.i].iter().collect();
            return num_s.parse::<f64>().ok();
        }
        while self.i < self.chars.len() && self.chars[self.i].is_alphabetic() {
            self.i += 1;
        }
        let fn_name: String = self.chars[st..self.i].iter().collect();
        match fn_name.as_str() {
            "pi" => return Some(std::f64::consts::PI),
            "e" => return Some(std::f64::consts::E),
            "" => return None,
            _ => {}
        }
        let a = self.unary()?;
        match fn_name.as_str() {
            "sqrt" => Some(a.sqrt()),
            "sin" => Some((a * std::f64::consts::PI / 180.0).sin()),
            "cos" => Some((a * std::f64::consts::PI / 180.0).cos()),
            "tan" => Some((a * std::f64::consts::PI / 180.0).tan()),
            "log" => Some(a.log10()),
            "ln" => Some(a.ln()),
            "abs" => Some(a.abs()),
            "round" => Some(a.round()),
            _ => None,
        }
    }
}

