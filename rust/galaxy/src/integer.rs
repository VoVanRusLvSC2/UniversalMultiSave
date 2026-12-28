//! Evaluate only the closed integer expression subset accepted for storage
//! dimensions. Unknown names, invalid shifts and overflow stay dynamic.
use crate::declarations::extent;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Open,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Left,
    Right,
}

impl Op {
    fn precedence(self) -> u8 {
        match self {
            Self::Open => 0,
            Self::Left | Self::Right => 1,
            Self::Add | Self::Sub => 2,
            Self::Mul | Self::Div | Self::Rem => 3,
        }
    }

    fn reduce(self, values: &mut Vec<i32>) -> Option<()> {
        let b = values.pop()?;
        let a = values.pop()?;
        let result = match self {
            Self::Add => a.checked_add(b)?,
            Self::Sub => a.checked_sub(b)?,
            Self::Mul => a.checked_mul(b)?,
            Self::Div => a.checked_div(b)?,
            Self::Rem => a.checked_rem(b)?,
            Self::Left if (0..=30).contains(&b) => a.checked_mul(1 << b)?,
            Self::Right if (0..=30).contains(&b) => a >> b,
            _ => return None,
        };
        values.push(result);
        Some(())
    }
}

/// Iterative operator stack avoids recursion on generated expressions.
/// The scanner emits two single tokens for shift operators and can split
/// hexadecimal literals into a decimal zero and a following identifier.
pub fn fold<T: AsRef<str>>(expr: &[T], lookup: impl Fn(&str) -> Option<i32>) -> Option<i32> {
    let mut ops = Vec::new();
    let mut values = Vec::new();
    let mut next_value = true;
    let mut i = 0;
    while i < expr.len() {
        let word = expr[i].as_ref();
        i += 1;
        if next_value {
            if word == "(" {
                ops.push(Op::Open);
                continue;
            }
            let literal = if word == "0"
                && expr
                    .get(i)
                    .is_some_and(|t| t.as_ref().starts_with(['x', 'X']))
            {
                let digits = &expr[i].as_ref()[1..];
                i += 1;
                i32::from_str_radix(digits, 16).ok()?
            } else if let Some(hex) = word.strip_prefix("0x").or_else(|| word.strip_prefix("0X")) {
                i32::from_str_radix(hex, 16).ok()?
            } else if word.chars().all(|c| c.is_ascii_digit()) {
                word.parse::<i32>().ok()?
            } else if let Some(n) = lookup(word) {
                n
            } else {
                // Keep support for non-ASCII decimal literals in editor exports.
                extent(&[word], |_| None)?
            };
            values.push(literal);
            next_value = false;
            continue;
        }
        if word == ")" {
            loop {
                let op = ops.pop()?;
                if op == Op::Open {
                    break;
                }
                op.reduce(&mut values)?;
            }
            continue;
        }
        let op = match word {
            "+" => Op::Add,
            "-" => Op::Sub,
            "*" => Op::Mul,
            "/" => Op::Div,
            "%" => Op::Rem,
            "<<" => Op::Left,
            ">>" => Op::Right,
            "<" | ">" if expr.get(i)?.as_ref() == word => {
                i += 1;
                if word == "<" {
                    Op::Left
                } else {
                    Op::Right
                }
            }
            _ => return None,
        };
        while ops
            .last()
            .is_some_and(|top| top.precedence() >= op.precedence())
        {
            ops.pop()?.reduce(&mut values)?;
        }
        ops.push(op);
        next_value = true;
    }
    if next_value {
        return None;
    }
    while let Some(op) = ops.pop() {
        op.reduce(&mut values)?;
    }
    if values.len() == 1 {
        values.pop()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn value(text: &str) -> Option<i32> {
        let words = crate::tokens(text)
            .map(|t| t.unwrap().text)
            .collect::<Vec<_>>();
        fold(&words, |name| (name == "size").then_some(4))
    }
    #[test]
    fn arithmetic_matches_recovery_dimensions() {
        assert_eq!(value("(size+2)*3"), Some(18));
        assert_eq!(value("size+2*3"), Some(10));
        assert_eq!(value("0x10 >> 1 + 1"), Some(4));
        assert_eq!(value("1 << size - 1"), Some(8));
        assert_eq!(value("0-7/3"), Some(-2));
        assert_eq!(value("10 % 3"), Some(1));
        assert_eq!(value("20 / 2 / 2"), Some(5));
    }
    #[test]
    fn invalid_expressions_remain_unknown() {
        for expr in [
            "",
            "2--",
            "size(1)",
            "size[2]",
            "2 4",
            "1<<31",
            "1<<32",
            "2/(1-1)",
            "1%0",
            "(1+2",
            "3)",
            "unknown",
            "2147483647+1",
            "1<2",
            "2*()",
        ] {
            assert_eq!(value(expr), None, "{expr}");
        }
    }
}
