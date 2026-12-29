//! UMS12 fingerprints the ordered worker layout, not just the set of fields.
//! Keep the 0.41 wire spelling, including string escapes and singleton tuples,
//! so moving compilation to Rust does not orphan compatible checkpoints.
use crate::keys::fingerprint;
use std::collections::HashMap;
use std::fmt::Write;
use unicode_general_category::{get_general_category, GeneralCategory::*};

pub type Worker = (u32, String, String, u32, Vec<(String, u32)>);

pub(crate) fn quoted(out: &mut String, text: &str) {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    out.push(quote);
    for ch in text.chars() {
        match ch {
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ if ch == quote || ch == '\\' => {
                out.push('\\');
                out.push(ch);
            }
            ' '..='~' => out.push(ch),
            _ if matches!(
                get_general_category(ch),
                Control
                    | Format
                    | Unassigned
                    | PrivateUse
                    | SpaceSeparator
                    | LineSeparator
                    | ParagraphSeparator
            ) =>
            {
                let n = ch as u32;
                match n {
                    0..=255 => write!(out, "\\x{n:02x}"),
                    256..=65535 => write!(out, "\\u{n:04x}"),
                    _ => write!(out, "\\U{n:08x}"),
                }
                .unwrap()
            }
            _ => out.push(ch),
        }
    }
    out.push(quote);
}

fn layout(workers: &[Worker], doodads: &[u32]) -> String {
    let mut prefix = String::new();
    if workers.iter().any(|w| {
        w.4.iter()
            .any(|(key, _)| matches!(key.as_str(), "unitgroup" | "playergroup"))
    }) {
        prefix.push_str("groups2:");
    }
    if workers.iter().any(|w| width(w, "doodad") > 0) {
        prefix.push_str("doodad47:(");
        for (i, id) in doodads.iter().enumerate() {
            if i > 0 {
                prefix.push_str(", ");
            }
            write!(prefix, "{id}").unwrap();
        }
        if doodads.len() == 1 {
            prefix.push(',');
        }
        prefix.push_str("):");
    }
    prefix
}

fn width(worker: &Worker, key: &str) -> u32 {
    worker
        .4
        .iter()
        .find(|(kind, _)| kind == key)
        .map_or(0, |(_, n)| *n)
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

fn slot(s: &str) -> bool {
    s.strip_prefix("uwDataunit")
        .and_then(|s| s.strip_suffix("[uwSlot]"))
        .is_some_and(digits)
}

fn local(s: &str) -> bool {
    let mut parts = s.split('[');
    let name = parts.next().unwrap();
    !name.is_empty()
        && name.chars().all(crate::word)
        && parts.all(|part| part.strip_suffix(']').is_some_and(digits))
}

// Older workers spilled a local unit into every slot, even where current
// lifetime analysis can clear it. These variants only affect accepted keys.
pub fn prior_units(code: &str) -> String {
    let mut saved = HashMap::new();
    for line in code.split('\n') {
        let Some((lhs, rhs)) = line
            .strip_prefix("        ")
            .and_then(|s| s.strip_suffix(';'))
            .and_then(|s| s.split_once('='))
        else {
            continue;
        };
        if local(lhs) && slot(rhs) {
            saved.insert(rhs, lhs);
        }
    }
    let mut out = String::with_capacity(code.len());
    for line in code.split_inclusive('\n') {
        let body = line.trim_start_matches(' ');
        if body.len() < line.len() {
            if let Some(var) = body
                .trim_end_matches('\n')
                .strip_suffix("=null;")
                .and_then(|key| saved.get(key))
            {
                let (head, _) = line.split_once('=').unwrap();
                write!(out, "{head}={var};").unwrap();
                if line.ends_with('\n') {
                    out.push('\n');
                }
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

fn cursor_line(line: &str) -> bool {
    let Some((body, annotation)) = line
        .strip_prefix(' ')
        .and_then(|s| s.strip_suffix('\n'))
        .and_then(|s| s.split_once(" // cursor "))
    else {
        return false;
    };
    if annotation != "resume" && !digits(annotation) {
        return false;
    }
    let body = body.trim_start_matches(' ');
    body == "uwLoop[uwSlot]=IntLoopCurrent();"
        || body
            .strip_prefix("if (uwPc>0) { IntLoopBegin(uwLoop[uwSlot],")
            .and_then(|s| s.strip_suffix("); }"))
            .is_some_and(|s| digits(s.strip_prefix('-').unwrap_or(s)))
}

fn digest(
    workers: &[Worker],
    prefix: &str,
    joins: bool,
    old_cursor: bool,
    old_units: bool,
) -> String {
    let mut buf = String::from(prefix);
    buf.push('{');
    for (i, worker) in workers.iter().enumerate() {
        let (owner, name, code, count, widths) = worker;
        if i > 0 {
            buf.push_str(", ");
        }
        write!(buf, "{owner}: (").unwrap();
        quoted(&mut buf, name);
        buf.push_str(", ");
        let stripped: String;
        let mut body = code.as_str();
        if old_cursor {
            stripped = body
                .split_inclusive('\n')
                .filter(|s| !cursor_line(s))
                .collect();
            body = &stripped;
        }
        if old_units && width(worker, "unit") > 0 {
            quoted(&mut buf, &prior_units(body));
        } else {
            quoted(&mut buf, body);
        }
        write!(buf, ", {count}, {{").unwrap();
        for (j, (kind, n)) in widths.iter().enumerate() {
            if j > 0 {
                buf.push_str(", ");
            }
            quoted(&mut buf, kind);
            write!(buf, ": {n}").unwrap();
        }
        buf.push_str("})");
    }
    buf.push('}');
    let signature = fingerprint(&buf);
    if joins {
        fingerprint(&format!("join2:{signature}"))
    } else {
        signature
    }
}

pub fn signatures(workers: &[Worker], joins: bool, doodads: &[u32]) -> Vec<String> {
    let prefix = layout(workers, doodads);
    let mut keys = vec![];
    let has_cursor = workers.iter().any(|w| w.2.contains(" // cursor "));
    let has_units = workers
        .iter()
        .any(|w| width(w, "unit") > 0 && w.2.contains("[uwSlot]=null;"));
    for cursor in [false, true] {
        if cursor && !has_cursor {
            continue;
        }
        for units in [false, true] {
            if units && !has_units {
                continue;
            }
            let key = digest(workers, &prefix, joins, cursor, units);
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_generated_cursors() {
        assert!(cursor_line(
            "  if (uwPc>0) { IntLoopBegin(uwLoop[uwSlot],-2); } // cursor resume\n"
        ));
        assert!(!cursor_line("  foo(); // cursor 5\n"));
        assert!(!cursor_line(
            "  uwLoop[uwSlot]=IntLoopCurrent(); // cursor 2"
        ));
    }
    #[test]
    fn escapes() {
        let mut out = String::new();
        quoted(&mut out, "a'\n\t\u{a0}β\\x\u{200b}");
        assert_eq!(out, "\"a'\\n\\t\\xa0β\\\\x\\u200b\"");
    }
    #[test]
    fn only_spill_known_units() {
        let body="        u[0]=uwDataunit1[uwSlot];\n  uwDataunit1[uwSlot]=null;\n  uwDataunit2[uwSlot]=null;";
        assert_eq!(prior_units(body), body.replacen("=null;", "=u[0];", 1));
    }
}
