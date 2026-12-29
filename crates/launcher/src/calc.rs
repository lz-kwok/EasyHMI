//! Small four-function calculator state machine for the simulated Calculator app.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalcOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl CalcOp {
    fn symbol(self) -> &'static str {
        match self {
            CalcOp::Add => "+",
            CalcOp::Sub => "-",
            CalcOp::Mul => "*",
            CalcOp::Div => "/",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalcKey {
    Digit(u8),
    Dot,
    Op(CalcOp),
    Equals,
    Clear,
    Delete,
    Percent,
    Negate,
}

#[derive(Clone, Debug)]
pub struct CalcState {
    pub display: String,
    pub expression: String,
    acc: f64,
    pending: Option<CalcOp>,
    replace: bool,
    error: bool,
}

impl Default for CalcState {
    fn default() -> Self {
        Self {
            display: "0".to_string(),
            expression: String::new(),
            acc: 0.0,
            pending: None,
            replace: false,
            error: false,
        }
    }
}

fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "Error".to_string();
    }
    if v == 0.0 {
        return "0".to_string();
    }
    let abs = v.abs();
    if abs >= 1.0e12 || abs < 1.0e-8 {
        let s = format!("{:.5e}", v);
        // Trim trailing zeroes in the mantissa: 1.23000e5 -> 1.23e5
        if let Some((mant, exp)) = s.split_once('e') {
            let mant = if mant.contains('.') {
                mant.trim_end_matches('0').trim_end_matches('.')
            } else {
                mant
            };
            return format!("{}e{}", mant, exp);
        }
        return s;
    }
    let s = format!("{:.8}", v);
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    if s == "-0" {
        "0".to_string()
    } else if s.len() > 13 {
        s[..13].to_string()
    } else {
        s
    }
}

impl CalcState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn current_value(&self) -> f64 {
        self.display.parse::<f64>().unwrap_or(0.0)
    }

    fn apply(a: f64, op: CalcOp, b: f64) -> f64 {
        match op {
            CalcOp::Add => a + b,
            CalcOp::Sub => a - b,
            CalcOp::Mul => a * b,
            CalcOp::Div => {
                if b == 0.0 {
                    f64::NAN
                } else {
                    a / b
                }
            }
        }
    }

    pub fn key(&mut self, key: CalcKey) {
        if key == CalcKey::Clear {
            self.reset();
            return;
        }
        if self.error && !matches!(key, CalcKey::Digit(_) | CalcKey::Dot) {
            // Allow the user to recover with C, DEL or a fresh digit.
            if matches!(key, CalcKey::Delete) {
                self.reset();
            }
            return;
        }

        match key {
            CalcKey::Clear => self.reset(),
            CalcKey::Digit(d) => {
                let ch = char::from(b'0' + d.min(9));
                if self.error {
                    self.reset();
                }
                if self.replace {
                    self.display.clear();
                    self.display.push(ch);
                    self.replace = false;
                    if self.pending.is_none() {
                        self.expression.clear();
                    }
                } else if self.display == "0" {
                    self.display.clear();
                    self.display.push(ch);
                } else if self.display.len() < 12 {
                    self.display.push(ch);
                }
            }
            CalcKey::Dot => {
                if self.error {
                    self.reset();
                }
                if self.replace {
                    self.display = "0.".to_string();
                    self.replace = false;
                    if self.pending.is_none() {
                        self.expression.clear();
                    }
                } else if !self.display.contains('.') && self.display.len() < 12 {
                    self.display.push('.');
                }
            }
            CalcKey::Op(op) => {
                if self.error {
                    return;
                }
                let val = self.current_value();
                if let Some(prev) = self.pending {
                    if !self.replace {
                        let result = Self::apply(self.acc, prev, val);
                        if result.is_finite() {
                            self.acc = result;
                            self.display = fmt_num(result);
                        } else {
                            self.error = true;
                            self.display = "Error".to_string();
                            self.expression = "Cannot divide by zero".to_string();
                            self.pending = None;
                            self.replace = true;
                            return;
                        }
                    }
                } else {
                    self.acc = val;
                }
                self.pending = Some(op);
                self.replace = true;
                self.expression = format!("{} {}", self.display, op.symbol());
            }
            CalcKey::Equals => {
                if self.error {
                    return;
                }
                let Some(op) = self.pending else {
                    return;
                };
                let val = self.current_value();
                let result = Self::apply(self.acc, op, val);
                self.expression =
                    format!("{} {} {} =", fmt_num(self.acc), op.symbol(), fmt_num(val));
                if result.is_finite() {
                    self.display = fmt_num(result);
                    self.acc = result;
                } else {
                    self.display = "Error".to_string();
                    self.error = true;
                }
                self.pending = None;
                self.replace = true;
            }
            CalcKey::Delete => {
                if self.error {
                    self.reset();
                    return;
                }
                if self.replace {
                    return;
                }
                self.display.pop();
                if self.display.is_empty() || self.display == "-" {
                    self.display = "0".to_string();
                }
            }
            CalcKey::Percent => {
                if self.error {
                    return;
                }
                let v = self.current_value() / 100.0;
                self.display = fmt_num(v);
                self.replace = true;
            }
            CalcKey::Negate => {
                if self.error {
                    return;
                }
                if self.display == "0" {
                    return;
                }
                if let Some(rest) = self.display.strip_prefix('-') {
                    self.display = rest.to_string();
                } else {
                    self.display.insert(0, '-');
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digits(st: &mut CalcState, s: &str) {
        for ch in s.chars() {
            if ch == '.' {
                st.key(CalcKey::Dot);
            } else {
                st.key(CalcKey::Digit(ch as u8 - b'0'));
            }
        }
    }

    #[test]
    fn addition_and_chaining() {
        let mut c = CalcState::default();
        digits(&mut c, "12");
        c.key(CalcKey::Op(CalcOp::Add));
        digits(&mut c, "30");
        c.key(CalcKey::Equals);
        assert_eq!(c.display, "42");
        c.key(CalcKey::Op(CalcOp::Mul));
        digits(&mut c, "2");
        c.key(CalcKey::Equals);
        assert_eq!(c.display, "84");
    }

    #[test]
    fn decimal_multiply_and_divide_by_zero() {
        let mut c = CalcState::default();
        digits(&mut c, "1.5");
        c.key(CalcKey::Op(CalcOp::Mul));
        digits(&mut c, "4");
        c.key(CalcKey::Equals);
        assert_eq!(c.display, "6");
        c.key(CalcKey::Op(CalcOp::Div));
        digits(&mut c, "0");
        c.key(CalcKey::Equals);
        assert_eq!(c.display, "Error");
        c.key(CalcKey::Digit(7));
        assert_eq!(c.display, "7");
    }

    #[test]
    fn percent_delete_and_negate() {
        let mut c = CalcState::default();
        digits(&mut c, "250");
        c.key(CalcKey::Percent);
        assert_eq!(c.display, "2.5");
        digits(&mut c, "1");
        c.key(CalcKey::Delete);
        assert_eq!(c.display, "0");
        digits(&mut c, "8");
        c.key(CalcKey::Negate);
        assert_eq!(c.display, "-8");
        c.key(CalcKey::Clear);
        assert_eq!(c.display, "0");
        assert!(c.expression.is_empty());
    }
}
