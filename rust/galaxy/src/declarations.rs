//! Top-level storage declarations for custom and library scripts.
//! A declarator keeps its dimension expressions as tokens until the caller
//! has assembled the enclosing library's constant and type environment.
use crate::{calls::Syntax, decimal, Kind, Token};

#[derive(Debug, PartialEq)]
pub struct Declaration<'a> {
    pub name: &'a str,
    pub line: usize,
    pub detail: Detail<'a>,
}

#[derive(Debug, PartialEq)]
pub enum Detail<'a> {
    Record {
        start: usize,
        end: usize,
    },
    Constant(Vec<&'a str>),
    Variable {
        kind: &'a str,
        dimensions: Vec<Vec<&'a str>>,
    },
}

fn words<'a>(tokens: &[Token<'a>]) -> Vec<&'a str> {
    tokens.iter().map(|t| t.text).collect()
}

pub fn declarations(source: &str) -> Result<Vec<Declaration<'_>>, String> {
    with_aliases(source, &mut Vec::new())
}

pub(crate) fn with_aliases<'a>(
    source: &'a str,
    aliases: &mut Vec<Declaration<'a>>,
) -> Result<Vec<Declaration<'a>>, String> {
    let syntax = Syntax::parse(source)?;
    let ts = &syntax.items;
    let skip = |i: usize| syntax.closes[i].max(i) + 1;
    let mut result = Vec::new();
    let mut i = 0;
    while i < ts.len() {
        match ts[i].text {
            "include" => {
                i += 2;
                continue;
            }
            ";" => {
                i += 1;
                continue;
            }
            _ => (),
        }
        let start = i;
        let kind = ts[start].text;
        while i < ts.len() && !matches!(ts[i].text, ";" | "{") {
            i = skip(i);
        }
        if i == ts.len() {
            break;
        }
        if ts[i].text == "{" {
            if kind == "struct" && i == start + 2 {
                result.push(Declaration {
                    name: ts[start + 1].text,
                    line: ts[start + 1].line,
                    detail: Detail::Record {
                        start: ts[i].end,
                        end: ts[syntax.closes[i]].start,
                    },
                });
            }
            i = skip(i);
            continue;
        }
        let end = i;
        i += 1;
        if kind == "const" {
            if start + 4 < end && ts[start + 1].text == "int" && ts[start + 3].text == "=" {
                result.push(Declaration {
                    name: ts[start + 2].text,
                    line: ts[start + 2].line,
                    detail: Detail::Constant(words(&ts[start + 4..end])),
                });
            }
            continue;
        }
        if matches!(kind, "native" | "return") {
            continue;
        }
        let alias = kind == "typedef";
        let base = start + usize::from(alias);
        if base >= end {
            continue;
        }
        let kind = ts[base].text;
        let mut j = base + 1;
        // Handle reference types as explicit fields. Never confuse the
        // pointed-to type with a global variable.
        if matches!(kind, "funcref" | "structref" | "arrayref") && j < end && ts[j].text == "<" {
            while j < end && ts[j].text != ">" {
                j += 1;
            }
            j += 1;
        }
        let mut dimensions = Vec::new();
        while j < end && ts[j].text == "[" {
            dimensions.push(words(&ts[j + 1..syntax.closes[j]]));
            j = skip(j);
        }
        if j + 1 < end && ts[j + 1].text == "(" {
            continue;
        }
        while j < end && ts[j].kind == Kind::Name {
            let target = if alias { &mut *aliases } else { &mut result };
            target.push(Declaration {
                name: ts[j].text,
                line: ts[j].line,
                detail: Detail::Variable {
                    kind,
                    dimensions: dimensions.clone(),
                },
            });
            j += 1;
            // Do not mistake commas in initializers for new declarators.
            while j < end && ts[j].text != "," {
                j = skip(j);
            }
            j += 1;
        }
    }
    Ok(result)
}

fn digit(c: char) -> Option<i64> {
    if c.is_ascii_digit() {
        return Some(i64::from(c as u8 - b'0'));
    }
    if !decimal(c) {
        return None;
    }
    // Unicode Nd characters occur in contiguous sets of ten, including
    // adjacent mathematical digit alphabets. Preserve the lexical contract.
    let mut previous = c as u32;
    while previous > 0 && char::from_u32(previous - 1).is_some_and(decimal) {
        previous -= 1;
    }
    Some(i64::from((c as u32 - previous) % 10))
}

pub fn extent<S: AsRef<str>>(expr: &[S], lookup: impl Fn(&str) -> Option<i64>) -> Option<i32> {
    if expr.len().is_multiple_of(2) {
        return None;
    }
    let mut size = 0i64;
    for i in (0..expr.len()).step_by(2) {
        let key = expr[i].as_ref();
        let value = if !key.is_empty() && key.chars().count() < 10 && key.chars().all(decimal) {
            key.chars()
                .try_fold(0i64, |value, c| Some(value * 10 + digit(c)?))?
        } else {
            lookup(key)?
        };
        let op = if i == 0 { "+" } else { expr[i - 1].as_ref() };
        size = match op {
            "+" => size.checked_add(value)?,
            "-" => size.checked_sub(value)?,
            _ => return None,
        };
    }
    i32::try_from(size).ok().filter(|n| *n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_global_variables_and_constants() {
        let src="// Ж\ninclude \"a\"\nstruct T { int x; }; const int N=2+1;\nT[N][2] a = build(1,nested(2,3)), b;\nvoid f(){ int local; } native void g(); funcref<F> target;";
        let vars = declarations(src).unwrap();
        assert_eq!(
            vars.iter().map(|v| v.name).collect::<Vec<_>>(),
            ["T", "N", "a", "b", "target"]
        );
        assert_eq!(vars[0].line, 3);
        assert!(
            matches!(vars[0].detail,Detail::Record{start,end} if src.chars().skip(start).take(end-start).collect::<String>()==" int x; ")
        );
        assert_eq!(vars[1].detail, Detail::Constant(vec!["2", "+", "1"]));
        assert_eq!(
            vars[2].detail,
            Detail::Variable {
                kind: "T",
                dimensions: vec![vec!["N"], vec!["2"]]
            }
        );
        assert_eq!(vars[3].detail, vars[2].detail);
        assert!(declarations("int ok; int[broken x;").is_err());
    }
    #[test]
    fn checked_dimensions() {
        let get = |key: &str| if key == "N" { Some(9) } else { None };
        assert_eq!(extent(&["N", "-", "2", "+", "٥"], get), Some(12));
        assert_eq!(extent(&["N", "-", "9"], get), None);
        assert_eq!(extent(&["N", "*", "2"], get), None);
        assert_eq!(extent(&["unknown"], get), None);
        assert_eq!(extent(&["N", "+", "1"], |_| Some(i32::MAX as i64)), None);
    }
}
