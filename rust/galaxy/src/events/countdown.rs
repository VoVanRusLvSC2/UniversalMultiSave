//! Bind a countdown created from the immediately preceding start. A fresh,
//! otherwise unaliased timer assigned back to an initialized global can use
//! that slot directly. The normal startup pass still proves its allocation.
use crate::{calls::Syntax, frames::registrations::patch};
use std::collections::{BTreeMap, BTreeSet};

pub struct Countdown {
    pub window: String,
    pub source: String,
    pub body: String,
    pub clocks: BTreeSet<String>,
    pub code: String,
    pub frames: String,
}

#[derive(Default, PartialEq, Debug)]
struct Recipe {
    window: String,
    clock: String,
    fresh: bool,
    ctor: String,
    starts: BTreeMap<String, usize>,
    styles: BTreeSet<String>,
    links: BTreeSet<String>,
    closes: usize,
    titles: usize,
    pauses: usize,
}

fn timer(s: &str) -> Option<&str> {
    let (path, index) = s.split_once('[').map_or((s, None), |(p, i)| (p, Some(i)));
    if !path.starts_with("gv_") || !path.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
        return None;
    }
    if let Some(i) = index {
        i.strip_suffix(']')?.parse::<u32>().ok()?;
    }
    Some(path)
}
fn token_path(t: &[&str], i: usize) -> Option<(String, usize)> {
    let n = if t.get(i + 1) == Some(&"[") { 4 } else { 1 };
    let p = t.get(i..i + n)?.concat();
    timer(&p)?;
    Some((p, i + n))
}
fn literal(args: &[&str]) -> bool {
    args.iter().all(|s| {
        s.starts_with("c_")
            || s.starts_with('"')
            || s.parse::<f64>().is_ok()
            || matches!(
                *s,
                "true"
                    | "false"
                    | "StringExternal"
                    | "StringToText"
                    | "Color"
                    | "("
                    | ")"
                    | ","
                    | "-"
            )
    })
}

fn inspect(s: &str, out: &mut Recipe, proof: Option<&Recipe>, original: bool) -> Option<String> {
    let ast = Syntax::parse(s).ok()?;
    let t = &ast.items;
    let words = t.iter().map(|x| x.text).collect::<Vec<_>>();
    let mut edits = vec![];
    let mut current = String::new();
    let mut next = 0;
    let mut alias = None;
    let mut seen = 0;
    let mut consumed = 0;
    for c in ast.calls("") {
        let op = c.name.strip_prefix("UMSX_").unwrap_or(c.name);
        let start = matches!(op, "Start" | "TimerStart") && c.name != "Start";
        if !start
            && !op.starts_with("TimerWindow")
            && !matches!(op, "TimerPause" | "TimerLastStarted" | "TimerRestart")
        {
            continue;
        }
        if op == "TimerLastStarted" {
            seen += 1;
            continue;
        }
        if op == "TimerWindowLastCreated" {
            continue;
        }
        let args = c
            .spans
            .iter()
            .map(|(a, b)| {
                let i = t.binary_search_by_key(a, |v| v.start).ok()?;
                let j = t.binary_search_by_key(b, |v| v.end).ok()?;
                Some(words[i..=j].concat())
            })
            .collect::<Option<Vec<_>>>()?;
        let first = args.first()?.as_str();
        // Generated workers start their own lazy time base. It is not a map
        // publication, and must never become the target of an authored pause.
        if !original
            && start
            && !proof?.starts.contains_key(first)
            && matches!(&words[..c.index],[..,"if","(",guard,"==","null",")","{",lhs,"=","TimerCreate","(",")",";"]
                if *guard==first && *lhs==first)
        {
            continue;
        }
        let j = c.after + 1;
        let after = t.get(c.after)?.end;
        let standalone =
            c.index > 0 && matches!(words[c.index - 1], ";" | "{" | "}") && words[c.after] == ";";
        let mut inject = String::new();
        if start {
            if !standalone || args.len() != 4 {
                return None;
            }
            next = j;
            current = first.into();
            alias = None;
            if first == "TimerCreate()" {
                let mut a = j;
                if matches!(
                    words.get(a),
                    Some(&"TimerWindowCreate" | &"UMSX_TimerWindowCreate")
                ) {
                    a = ast.closing_token(a + 1)? + 2;
                }
                let (p, b) = token_path(&words, a)?;
                if words.get(b..b + 5) != Some(&["=", "TimerLastStarted", "(", ")", ";"][..])
                    || out.fresh
                {
                    return None;
                }
                // The initializer and this single assignment are the only
                // writes to this slot. A different element may have listeners.
                out.fresh = true;
                current = p.clone();
                alias = Some((a, b + 5));
                consumed += 1;
                if a == j {
                    next = b + 5
                }
                edits.push((c.spans[0].0, c.spans[0].1, p));
                edits.push((t[a].start, t[b + 4].end, String::new()));
            }
            timer(&current)?;
            *out.starts.entry(current.clone()).or_default() += 1;
            if let Some(r) = proof.filter(|v| v.pauses > 0) {
                let n = r.starts.keys().position(|k| k == &current)? + 1;
                inject = format!(r#" DataTableSetInt(true,"UMS.interval.last",{n});"#);
            }
        } else if op == "TimerWindowCreate" {
            if !standalone
                || next != c.index
                || !out.ctor.is_empty()
                || args.len() != 4
                || first != "TimerLastStarted()"
                || !literal(&words[c.index + 6..c.after - 1])
            {
                return None;
            }
            consumed += 1;
            out.clock = current.clone();
            out.ctor = args[1..].join(",");
            out.links.insert(current.clone());
            edits.push((c.spans[0].0, c.spans[0].1, current.clone()));
            if words.get(j + 1..j + 6) == Some(&["=", "TimerWindowLastCreated", "(", ")", ";"][..])
            {
                out.window = words[j].into();
                timer(&out.window)?;
            } else if alias.is_some_and(|(a, _)| a == j) {
                inject =
                    r#" DataTableSetInt(true,"UMS.interval.window",TimerWindowLastCreated());"#
                        .into();
            } else {
                return None;
            }
            if proof.is_some() {
                inject.push_str(r#" DataTableSetInt(true,"UMS.interval.style",0);"#);
            }
        } else if op == "TimerWindowDestroy" && first == "TimerWindowLastCreated()" && standalone {
            out.closes += 1;
            edits.push((
                c.spans[0].0,
                c.spans[0].1,
                r#"DataTableGetInt(true,"UMS.interval.window")"#.into(),
            ));
            inject = r#" DataTableSetInt(true,"UMS.interval.window",0);"#.into();
        } else if op == "TimerPause" && first == "TimerLastStarted()" {
            consumed += 1;
            out.pauses += 1;
            if proof.is_some() {
                edits.push((c.spans[0].0, c.spans[0].1, "UMS_IntervalLast()".into()));
            }
        } else if op.starts_with("TimerWindow") {
            if !standalone || first != proof.map_or(&out.window, |r| &r.window) {
                return None;
            }
            match op {
                "TimerWindowSetTimer" if args.len() == 2 => {
                    let owner = &args[1];
                    timer(owner)?;
                    out.links.insert(owner.clone());
                    inject = format!(
                        r#" DataTableSetTimer(true,"UMS49.Clock."+IntToString({first}),{owner});"#
                    );
                }
                "TimerWindowSetTitle" => out.titles += 1,
                "TimerWindowShow" => {}
                "TimerWindowSetColor" | "TimerWindowSetFormat"
                    if literal(&words[c.index + 4..c.after - 1]) =>
                {
                    let line = format!("{op}({});", args.join(","));
                    if let Some(r) = proof {
                        let bit = 1 << r.styles.iter().position(|x| x == &line)?;
                        inject = format!(
                            r#" DataTableSetInt(true,"UMS.interval.style",DataTableGetInt(true,"UMS.interval.style")|{bit});"#
                        );
                    }
                    out.styles.insert(line);
                }
                _ => return None,
            }
        } else if op == "TimerRestart" && proof.is_some_and(|r| r.pauses > 0) {
            return None;
        }
        if !original && !inject.is_empty() {
            edits.push((after, after, inject));
        }
    }
    if seen != consumed {
        return None;
    }
    patch(s, edits).ok()
}

pub fn plan(
    original: &str,
    code: &str,
    frames: &str,
    libs: &[(String, String)],
) -> Option<Countdown> {
    if !original.contains("TimerWindowCreate")
        || original.contains("UMS_Interval")
        || libs
            .iter()
            .any(|(_, s)| s.contains("TimerWindow") || s.contains("TimerStart("))
    {
        return None;
    }
    let mut r = Recipe::default();
    let source = inspect(original, &mut r, None, true)?;
    let anonymous = r.window.is_empty();
    if r.ctor.is_empty()
        || (!r.fresh && r.titles == 0)
        || r.closes != usize::from(anonymous)
        || r.styles.len() > 16
        || r.links.iter().any(|name| !r.starts.contains_key(name))
    {
        return None;
    }
    // Only the fresh slot may be coalesced. Reject aliases, comparisons,
    // variable indexes and subscriptions on that slot, including reads before
    // the very first start. The startup proof validates the allocation loop.
    let words = Syntax::parse(&source).ok()?;
    let w = words.items.iter().map(|t| t.text).collect::<Vec<_>>();
    if [
        "TimerCreate",
        "TimerLastStarted",
        "TimerStart",
        "TimerWindowCreate",
        "TimerWindowSetTimer",
        "TimerWindowLastCreated",
    ]
    .iter()
    .any(|n| {
        w.windows(2)
            .any(|p| p[1] == *n && matches!(p[0], "timer" | "void" | "int"))
    }) {
        return None;
    }
    if r.fresh {
        let root = timer(&r.clock)?;
        for (i, _) in w.iter().enumerate().filter(|(_, name)| **name == root) {
            let (path, end) = token_path(&w, i).unwrap_or_default();
            if w.get(i + 1) == Some(&";")
                || (end > 0 && w.get(end..end + 3) == Some(&["=", "TimerCreate", "("][..]))
            {
                continue;
            }
            if path == r.clock {
                if i < 2 || !matches!(w[i - 2], "TimerStart" | "TimerWindowCreate") {
                    return None;
                }
            } else if path.is_empty()
                && w.get(i + 1) == Some(&"[")
                && w.get(i + 4..i + 7) != Some(&["=", "TimerCreate", "("][..])
            {
                return None;
            }
        }
    }
    if !anonymous {
        for (i, _) in w.iter().enumerate().filter(|(_, n)| **n == r.window) {
            if w.get(i + 1) == Some(&";")
                || w.get(i + 1..i + 3).is_some_and(|p| {
                    p[0] == "=" && matches!(p[1], "c_timerWindowNone" | "TimerWindowLastCreated")
                })
            {
                continue;
            }
            if i < 2 || w[i - 1] != "(" || !w[i - 2].starts_with("TimerWindow") {
                return None;
            }
        }
    }
    let mut after = Recipe::default();
    let mut code = inspect(code, &mut after, Some(&r), false)?;
    let frames = inspect(frames, &mut after, Some(&r), false)?;
    if after != r {
        return None;
    }
    let mut clocks = BTreeSet::new();
    for path in r.starts.keys() {
        clocks.insert(if path.contains('[') {
            format!("{}[i0]", timer(path)?)
        } else {
            path.clone()
        });
    }
    let mut body = String::new();
    if r.pauses > 0 {
        let prefix = code.len() - code.trim_start_matches('\u{feff}').len();
        code.insert_str(prefix, "timer UMS_IntervalLast();\n");
        body.push_str("timer UMS_IntervalLast() {\n    int last=DataTableGetInt(true,\"UMS.interval.last\");\n");
        for (i, path) in r.starts.keys().enumerate() {
            body += &format!("    if (last=={}) {{ return {path}; }}\n", i + 1);
        }
        body.push_str("    return null;\n}\n");
    }
    let mut select = String::new();
    let mut resolve = String::new();
    for (i, path) in r.links.iter().enumerate() {
        select += &format!("            if (bound=={path}) {{ link={}; }}\n", i + 1);
        resolve += &format!("        if (link=={}) {{ bound={path}; }}\n", i + 1);
    }
    let mut style = String::new();
    for (i, row) in r.styles.iter().enumerate() {
        style += &format!("        if ((style&{})!=0) {{ {row} }}\n", 1u32 << i);
    }
    let write = if anonymous {
        r#"DataTableSetInt(true,"UMS.interval.window",id);"#.into()
    } else {
        format!("{}=id;", r.window)
    };
    body += &galaxy!("IntervalWindow")
        .replace("@select", &select)
        .replace("@resolve", &resolve)
        .replace("@style", &style)
        .replace("@args", &r.ctor)
        .replace(
            "@read",
            if anonymous {
                r#"DataTableGetInt(true,"UMS.interval.window")"#
            } else {
                &r.window
            },
        )
        .replace("@write", &write)
        .replace("@max", &r.starts.len().to_string())
        .replace("@count", &r.links.len().to_string())
        .replace("@bits", &((1u32 << r.styles.len()) - 1).to_string())
        .replace(
            "@save",
            if anonymous {
                "UMS_WindowState(k,id,true);"
            } else {
                ""
            },
        )
        .replace(
            "@load",
            if anonymous {
                "UMS_WindowState(k,id,false);"
            } else {
                ""
            },
        );
    Some(Countdown {
        window: r.window,
        source,
        body,
        clocks,
        code,
        frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusive_initial_clock_can_be_reused_but_subscribed_timer_cannot() {
        let src = r#"timer[2] gv_t; int gv_w;
void Run(){
TimerStart(TimerCreate(),30.0,false,c_timeGame);
gv_t[0]=TimerLastStarted();
TimerWindowCreate(TimerLastStarted(),StringExternal("a"),true,false);
gv_w=TimerWindowLastCreated();
TimerPause(TimerLastStarted(),true);
TimerStart(gv_t[1],40.0,false,c_timeReal);
TimerWindowSetTimer(gv_w,gv_t[1]);
TimerWindowSetFormat(gv_w,StringToText("custom"));
TimerWindowSetColor(gv_w,c_timerWindowColorTime,Color(0,100,0),20.0);
TriggerAddEventTimer(gt_X,gv_t[1]);
}"#;
        let p = plan(src, src, "", &[]).unwrap();
        assert!(p.source.contains("TimerStart(gv_t[0]") && p.body.contains("bound=gv_t[1];"));
        assert!(p.code.contains("TimerPause(UMS_IntervalLast()") && !p.body.contains('@'));
        let bad = src.replace("gt_X,gv_t[1]", "gt_X,gv_t[0]");
        assert!(plan(&bad, &bad, "", &[]).is_none());
    }
}
