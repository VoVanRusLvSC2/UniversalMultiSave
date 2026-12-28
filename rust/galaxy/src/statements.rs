//! Statement structure for the suspension compiler. Store nodes in preorder
//! with exclusive subtree ends. Iterative parsing and rendering keep a deep
//! trigger tree off the native thread stack.
use crate::{calls::Syntax, Kind};

pub type Row = (String, usize, Option<usize>);

fn fragment(tree: &Syntax<'_>, a: usize, b: usize) -> String {
    let mut result = String::new();
    let ts = &tree.items;
    for i in a..b {
        let token = &ts[i];
        if i > a && token.start > ts[i - 1].end {
            let prev = &ts[i - 1];
            let tight = token.text == ";"
                || (token.text == "(" && prev.kind == Kind::Name && prev.text != "return")
                || (token.text == ")" && prev.text == "(");
            if !tight {
                result.push(' ');
            }
        }
        result.push_str(token.text);
    }
    result
}

enum Task {
    Block(usize),
    One(usize),
    Finish {
        node: usize,
        end: usize,
        braced: bool,
    },
}

pub fn parse(source: &str) -> Result<Vec<Row>, String> {
    let syntax = Syntax::parse(source)?;
    let ts = &syntax.items;
    let closes = &syntax.closes;
    let mut tasks = vec![Task::Block(ts.len())];
    let mut result: Vec<Row> = vec![];
    let mut i = 0;
    while let Some(task) = tasks.pop() {
        let end = match task {
            Task::Block(end) => {
                if i < end {
                    tasks.push(Task::Block(end));
                    tasks.push(Task::One(end));
                }
                continue;
            }
            Task::Finish { node, end, braced } => {
                let line = result[node].1;
                if braced {
                    i += 1;
                } else if i < end
                    && ts[i].text == "else"
                    && result.get(node + 1).is_some_and(|s| s.0.starts_with("if "))
                {
                    return Err(format!("Use braces around nested condition on line {line}"));
                }
                if result[node].0 == "do" {
                    if i + 1 >= end || ts[i].text != "while" || ts[i + 1].text != "(" {
                        return Err(format!("Expected while after do on line {line}"));
                    }
                    let stop = closes[i + 1] + 1;
                    result[node].0.push(' ');
                    result[node].0.push_str(&fragment(&syntax, i + 1, stop));
                    if stop >= end || ts[stop].text != ";" {
                        return Err("Missing do terminator".into());
                    }
                    i = stop + 1;
                }
                result[node].2 = Some(result.len());
                continue;
            }
            Task::One(end) => end,
        };
        let start = i;
        let line = ts[i].line;
        let mut word = ts[i].text;
        if word == "{" && closes[i] == i + 1 {
            if matches!(tasks.last(), Some(Task::Finish { braced: false, .. })) {
                result.push((String::new(), line, None));
            }
            i += 2;
            continue;
        }
        if matches!(word, "if" | "while" | "for" | "else" | "do" | "switch") {
            i += 1;
            if word == "else" && i < end && ts[i].text == "if" {
                word = "else if";
                i += 1;
            }
            let mut header = word.to_owned();
            if !matches!(word, "else" | "do") {
                if i >= end || ts[i].text != "(" {
                    return Err(format!("Expected condition on line {line}"));
                }
                let stop = closes[i] + 1;
                header.push(' ');
                header.push_str(&fragment(&syntax, i, stop));
                i = stop;
            }
            if i >= end {
                return Err(format!("Missing body on line {line}"));
            }
            let braced = ts[i].text == "{";
            tasks.push(Task::Finish {
                node: result.len(),
                end,
                braced,
            });
            result.push((header, line, None));
            if braced {
                tasks.push(Task::Block(closes[i]));
                i += 1;
            } else {
                tasks.push(Task::One(end));
            }
            continue;
        }
        loop {
            if i >= end {
                return Err(format!("Missing semicolon on line {line}"));
            }
            let text = ts[i].text;
            if text == ";" || (matches!(word, "case" | "default") && text == ":") {
                i += 1;
                result.push((fragment(&syntax, start, i), line, None));
                break;
            }
            if text == "{" {
                return Err(format!("Unsupported scope on line {line}"));
            }
            i = closes[i].max(i) + 1;
        }
    }
    Ok(result)
}

enum Emit<'a> {
    Range(usize, usize, Option<&'a str>),
    Line(String),
    BeginCase(String, usize, usize),
    EndCase(usize),
}

fn branches(
    nodes: &[Row],
    start: usize,
    stop: usize,
    selector: &str,
) -> Result<Vec<(String, usize, usize)>, String> {
    let name = selector
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .map(str::trim)
        .unwrap_or("");
    if name.is_empty() || !name.chars().all(crate::word) {
        return Err("switch selector has side effects".into());
    }
    let mut out = vec![];
    let mut labels = vec![];
    let mut i = start;
    while i < stop {
        let label = nodes[i]
            .0
            .strip_suffix(':')
            .ok_or("statement before case")?;
        let first = i + 1;
        i = first;
        while i < stop && !nodes[i].0.ends_with(':') {
            let end = nodes[i].2.unwrap_or(i + 1);
            if end <= i || end > stop {
                return Err("Invalid statement extent".into());
            }
            i = end;
        }
        if let Some(value) = label.strip_prefix("case ") {
            labels.push(format!("{selector} == {value}"));
            if first == i && i < stop {
                continue;
            }
        }
        if first == i || nodes[i - 1].0 != "break;" {
            return Err("switch fallthrough".into());
        }
        let header = if label == "default" && !out.is_empty() && labels.is_empty() && i == stop {
            "else {".to_owned()
        } else if label.starts_with("case ") {
            let prefix = if out.is_empty() { "" } else { "else " };
            let text = format!("{prefix}if ({}) {{", labels.join(" || "));
            labels.clear();
            text
        } else {
            return Err("invalid switch order".into());
        };
        out.push((header, first, i - 1));
    }
    Ok(out)
}

pub fn canonical(nodes: &[Row]) -> Result<Vec<String>, String> {
    canonical_range(nodes, 0, nodes.len())
}
pub(crate) fn canonical_range(
    nodes: &[Row],
    start: usize,
    limit: usize,
) -> Result<Vec<String>, String> {
    let mut work = vec![Emit::Range(start, limit, None)];
    let mut lines: Vec<String> = vec![];
    while let Some(task) = work.pop() {
        let (i, end, condition) = match task {
            Emit::Range(a, b, c) if a < b => (a, b, c),
            Emit::Range(..) => continue,
            Emit::Line(text) => {
                lines.push(text);
                continue;
            }
            Emit::BeginCase(head, first, last) => {
                lines.push(head);
                work.push(Emit::EndCase(lines.len()));
                work.push(Emit::Range(first, last, None));
                continue;
            }
            Emit::EndCase(checked_from) => {
                if lines[checked_from..]
                    .iter()
                    .any(|line| line.contains("break;"))
                {
                    return Err("conditional switch break".into());
                }
                lines.push("}".into());
                continue;
            }
        };
        let (header, _, children) = &nodes[i];
        let stop = children.unwrap_or(i + 1);
        if stop <= i || stop > end {
            return Err("Invalid statement extent".into());
        }
        work.push(Emit::Range(stop, end, condition));
        if let Some(test) = header.strip_prefix("do ") {
            lines.push("while (true) {".into());
            work.push(Emit::Line("}".into()));
            work.push(Emit::Line(format!("if (!{test}) {{ break; }}")));
            work.push(Emit::Range(i + 1, stop, Some(test)));
        } else if let Some(selector) = header.strip_prefix("switch ") {
            if condition.is_some()
                && nodes[i + 1..stop]
                    .iter()
                    .any(|s| crate::tokens(&s.0).flatten().any(|t| t.text == "continue"))
            {
                return Err("continue inside a switch in a do loop".into());
            }
            for (head, first, last) in branches(nodes, i + 1, stop, selector)?.into_iter().rev() {
                work.push(Emit::BeginCase(head, first, last));
            }
        } else if children.is_none() {
            if let Some(test) = condition.filter(|_| header == "continue;") {
                lines.push(format!("if (!{test}) {{ break; }}"));
            }
            lines.push(header.clone());
        } else if stop == i + 2
            && (stop == end || !nodes[stop].0.starts_with("else"))
            && header.starts_with("if ")
            && ["return ", "return;", "break;", "continue;"]
                .iter()
                .any(|s| nodes[i + 1].0.starts_with(s))
            && !(condition.is_some() && nodes[i + 1].0 == "continue;")
        {
            lines.push(format!("{header} {{ {} }}", nodes[i + 1].0));
        } else {
            lines.push(format!("{header} {{"));
            work.push(Emit::Line("}".into()));
            let inner =
                condition.filter(|_| header.starts_with("if ") || header.starts_with("else"));
            work.push(Emit::Range(i + 1, stop, inner));
        }
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deep_blocks_do_not_recurse() {
        let src = format!("{}work();{}", "if (x) {".repeat(4096), "}".repeat(4096));
        let tree = parse(&src).unwrap();
        assert_eq!(tree[0].2, Some(tree.len()));
        assert_eq!(canonical(&tree).unwrap().len(), 8193);
    }
    #[test]
    fn preserve_switch_effects_and_do_continue() {
        let src="do { if (x) continue; while (y) { continue; } } while (Ready()); switch (id) {case 1: case 2: Go(); break; default: Nothing(); break;}";
        let lines = canonical(&parse(src).unwrap()).unwrap();
        assert_eq!(lines.iter().filter(|s| s.contains("Ready()")).count(), 2);
        assert!(lines.iter().any(|s| s == "if ((id) == 1 || (id) == 2) {"));
        for bad in [
            "switch (Next()) {case 1: break;}",
            "switch (x) { case 1: Go(); }",
            "switch (x) { case 1: if (y) break; break; }",
        ] {
            assert!(canonical(&parse(bad).unwrap()).is_err());
        }
    }
    #[test]
    fn incomplete_and_ambiguous_scopes() {
        for bad in [
            "if (x)",
            "if (x) if (y) run(); else stop();",
            "do x();",
            "do {} while(x)",
            "x()",
        ] {
            assert!(parse(bad).is_err())
        }
    }
}
