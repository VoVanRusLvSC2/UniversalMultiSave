//! NativeLib timer wait lowering. A global handle is safe to reread only if
//! its identity is constant. Evaluate mutable thresholds and modes once.
mod countdown;
use super::sections;
use crate::{calls::Syntax, tokens, Kind};
use crate::{source::ScalarText, templates::fill};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
const WAIT: &str = "libNtve_gf_WaitForTimer";
static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FrameTimer")));
type Edit = (usize, usize, String);

fn apply(body: &str, mut edits: Vec<Edit>) -> Result<String, String> {
    let source = ScalarText::new(body);
    edits.sort_unstable();
    edits.dedup();
    let mut output = String::with_capacity(body.len());
    let mut cursor = 0;
    for (a, b, value) in edits {
        if a < cursor || a > b {
            return Err("overlapping timer transformations".into());
        }
        output.push_str(source.slice(cursor, a));
        output.push_str(&value);
        cursor = b;
    }
    output.push_str(&body[source.byte(cursor)..]);
    Ok(output)
}

pub fn stable(source: &str) -> Result<HashSet<String>, String> {
    let ts = tokens(source)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut declared = HashSet::new();
    let mut invalid = HashSet::new();
    let mut depth = 0isize;
    for (i, t) in ts.iter().enumerate() {
        match t.text {
            "{" => depth += 1,
            "}" => depth -= 1,
            "timer" if ts.get(i + 1).is_some_and(|t| t.kind == Kind::Name) => {
                let name = ts[i + 1].text;
                if depth != 0
                    || !ts.get(i + 2).is_some_and(|t| matches!(t.text, ";" | "="))
                    || !declared.insert(name)
                {
                    invalid.insert(name);
                }
            }
            _ if t.kind == Kind::Name && ts.get(i + 1).is_some_and(|t| t.text == "=") => {
                let initializer = i > 0
                    && ts[i - 1].text == "timer"
                    && ts[i + 2..].iter().take(4).map(|t| t.text).eq([
                        "TimerCreate",
                        "(",
                        ")",
                        ";",
                    ]);
                if !initializer {
                    invalid.insert(t.text);
                }
            }
            _ => {}
        }
    }
    Ok(declared
        .difference(&invalid)
        .map(|&s| s.to_owned())
        .collect())
}

pub fn lower(body: &str, source: &str) -> Result<(String, usize), String> {
    if !body.contains(WAIT) {
        return Ok((body.into(), 0));
    }
    let (body, mut count) = countdown::lower(body)?;
    if !body.contains(WAIT) {
        return Ok((body, count));
    }
    let syntax = Syntax::parse(&body)?;
    let ts = &syntax.items;
    let mut globals = stable(source)?;
    for pair in ts.windows(2).filter(|pair| pair[0].text == "timer") {
        globals.remove(pair[1].text);
    }
    let text = ScalarText::new(&body);
    let identifiers: HashSet<_> = ts.iter().map(|t| t.text).collect();
    let mut edits = vec![];
    for call in syntax.calls(WAIT).filter(|c| c.name == WAIT) {
        if call.index > 0 && !matches!(ts[call.index - 1].text, ";" | "{" | "}") {
            continue;
        }
        let Some(end) = ts.get(call.after).filter(|t| t.text == ";") else {
            continue;
        };
        let [timer, limit, mode] = call.spans.as_slice() else {
            continue;
        };
        let timer = text.slice(timer.0, timer.1);
        if !globals.contains(timer) {
            continue;
        }
        let mut setup = String::new();
        let mut capture = |kind: &str, value: &str| {
            let mut var = format!("lv_ums{kind}{}", call.index);
            while identifiers.contains(var.as_str()) {
                var.push('_');
            }
            setup.push_str(&fill(
                PARTS["capture"],
                &[("type", kind), ("var", &var), ("value", value)],
            ));
            setup.push('\n');
            var
        };
        let value = text.slice(limit.0, limit.1);
        let limit = if matches!(tokens(value).collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?.as_slice(),[t] if t.kind==Kind::Number)
        {
            value.to_owned()
        } else {
            capture("fixed", value)
        };
        let values = [("timer", timer), ("limit", limit.as_str())];
        let elapsed = fill(PARTS["elapsed"], &values);
        let remaining = fill(PARTS["remaining"], &values);
        let test = match text.slice(mode.0, mode.1) {
            "true" => elapsed,
            "false" => remaining,
            expr => fill(
                PARTS["dynamic"],
                &[
                    ("flag", &capture("bool", expr)),
                    ("elapsed", &elapsed),
                    ("remaining", &remaining),
                ],
            ),
        };
        setup.push_str(&fill(PARTS["poll"], &[("test", &test)]));
        edits.push((call.start, end.end, setup));
        count += 1;
    }
    Ok((apply(&body, edits)?, count))
}

/// A resumed worker must compare against the timer from its original event.
/// Snapshot the comparison results for one proven finite timer array.
pub fn context(
    actions: &str,
    widths: &HashMap<String, usize>,
) -> Result<(String, Vec<String>), String> {
    let syntax = Syntax::parse(actions)?;
    let ts = &syntax.items;
    let mut init = vec![];
    let mut edits = vec![];
    let mut target = None;
    for event in syntax
        .calls("EventTimer")
        .filter(|c| c.name == "EventTimer" && c.spans.is_empty())
    {
        let Some([eq, base, open, idx, close]) = ts.get(event.after..event.after + 5) else {
            continue;
        };
        if eq.text != "=="
            || !base.text.starts_with("gv_")
            || open.text != "["
            || close.text != "]"
            || !matches!(idx.kind, Kind::Name | Kind::Number)
        {
            continue;
        }
        let mut path = format!("{}[i0]", base.text);
        let mut end = event.after + 5;
        while ts.get(end).is_some_and(|t| t.text == ".")
            && ts.get(end + 1).is_some_and(|t| t.text.starts_with("lv_"))
        {
            path.push('.');
            path.push_str(ts[end + 1].text);
            end += 2;
        }
        let Some(&size) = widths.get(&path).filter(|&&n| (1..=30).contains(&n)) else {
            continue;
        };
        if let Some(first) = &target {
            if first != &path {
                continue;
            }
        } else {
            init.push(PARTS["mask"].to_owned());
            for i in 0..size {
                let timer = path.replace("[i0]", &format!("[{i}]"));
                init.push(fill(
                    PARTS["compare"],
                    &[("timer", &timer), ("index", &i.to_string())],
                ));
            }
            target = Some(path);
        }
        edits.push((
            event.start,
            ts[end - 1].end,
            fill(PARTS["test"], &[("index", idx.text)]),
        ));
    }
    Ok((apply(actions, edits)?, init))
}

#[cfg(test)]
mod mask_tests {
    use super::*;
    #[test]
    fn one_saved_mask_is_shared_only_by_the_same_array() {
        let src="if(EventTimer()==gv_slots[i].lv_t || EventTimer()==gv_slots[j].lv_t || EventTimer()==gv_other[k]){ Do(); }";
        let widths = HashMap::from([
            ("gv_slots[i0].lv_t".to_owned(), 4),
            ("gv_other[i0]".to_owned(), 2),
        ]);
        let (body, init) = context(src, &widths).unwrap();
        assert_eq!(init.len(), 5);
        assert!(init[4].contains("gv_slots[3].lv_t"));
        assert_eq!(body.matches("uwTimerMask").count(), 2);
        assert!(body.contains("EventTimer()==gv_other[k]"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thresholds_and_flags_are_captured_once() {
        let body = "libNtve_gf_WaitForTimer(t,Limit(),Elapsed());";
        let src = "timer t=TimerCreate();";
        let (out, count) = lower(body, src).unwrap();
        assert_eq!(count, 1);
        assert!(out.find("Limit()").unwrap() < out.find("Elapsed()").unwrap());
        assert_eq!(out.matches("Limit()").count(), 1);
        assert_eq!(out.matches("Elapsed()").count(), 1);
        assert!(out.contains("TimerGetRemaining(t)"));
        assert!(out.contains("TimerGetElapsed(t)"));
        assert_eq!(lower(&format!("timer t;{body}"), src).unwrap().1, 0);
        assert_eq!(
            lower(body, &format!("{src} void G(){{t=TimerCreate();}}"))
                .unwrap()
                .1,
            0
        );
    }
}
