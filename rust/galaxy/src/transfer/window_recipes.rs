//! Window recipes are isolated by Recovery. Parse their calls again at the
//! compiler boundary so literal text cannot masquerade as another operation.
use crate::{calls::Syntax, source::ScalarText, Kind};
use std::collections::{BTreeMap, HashSet};

pub type Templates = BTreeMap<String, Option<String>>;
pub type Clocks = BTreeMap<String, String>;

// Only replay presentation natives. Rebinding the clock and changing
// viewer visibility have their own journal and must not run as decoration.
pub const PRESENTATION: &[(&str, usize)] = &[
    ("TimerWindowSetAnchor", 4),
    ("TimerWindowSetColor", 4),
    ("TimerWindowSetFixedHeight", 2),
    ("TimerWindowSetFormat", 2),
    ("TimerWindowSetGapWidth", 2),
    ("TimerWindowSetImageType", 3),
    ("TimerWindowSetPosition", 3),
    ("TimerWindowSetProgressColor", 3),
    ("TimerWindowSetStyle", 3),
    ("TimerWindowSetTitle", 2),
    ("TimerWindowShowBorder", 2),
    ("TimerWindowShowProgressBar", 2),
];

struct Recipe<'s> {
    source: &'s str,
    create: &'s str,
    args: [&'s str; 4],
    field: &'s str,
    bind: usize,
    last: Vec<(usize, usize)>,
    styles: Vec<Style<'s>>,
}

struct Style<'s> {
    method: &'s str,
    args: Vec<&'s str>,
    start: usize,
    end: usize,
}

fn localized(title: &str) -> bool {
    let Ok(s) = Syntax::parse(title) else {
        return false;
    };
    let t = &s.items;
    t.len() == 4
        && t[0].text == "StringExternal"
        && t[1].text == "("
        && t[2].kind == Kind::String
        && t[3].text == ")"
}

fn flag(value: &str) -> bool {
    matches!(value, "true" | "false")
}

impl Style<'_> {
    fn border(&self) -> bool {
        self.method == "TimerWindowShowBorder"
            && self.args.len() == 2
            && self.args[0] == "TimerWindowLastCreated()"
            && flag(self.args[1])
    }
}

impl<'s> Recipe<'s> {
    fn parse(source: &'s str) -> Result<Self, String> {
        let syntax = Syntax::parse(source)?;
        let text = ScalarText::new(source);
        let tokens = &syntax.items;
        let mut calls = syntax.calls("");
        let create = calls
            .next()
            .filter(|c| {
                c.index == 0
                    && c.name == "TimerWindowCreate"
                    && c.spans.len() == 4
                    && tokens.get(c.after).is_some_and(|t| t.text == ";")
            })
            .ok_or("missing timer window constructor")?;
        let assignment = calls
            .find(|c| {
                c.index > create.after + 2
                    && c.name == "TimerWindowLastCreated"
                    && c.spans.is_empty()
                    && tokens[c.index - 1].text == "="
                    && tokens.get(c.after).is_some_and(|t| t.text == ";")
            })
            .ok_or("missing timer window assignment")?;
        let field = text.slice(
            tokens[create.after + 1].start,
            tokens[assignment.index - 2].end,
        );
        let args = std::array::from_fn(|i| {
            let (a, b) = create.spans[i];
            text.slice(a, b)
        });
        let mut recipe = Self {
            source,
            create: text.slice(create.start, create.end),
            args,
            field,
            bind: text.byte(tokens[assignment.after].end),
            last: vec![],
            styles: vec![],
        };
        let mut next = assignment.after + 1;
        for c in calls {
            if c.index == next {
                if !PRESENTATION.contains(&(c.name, c.spans.len()))
                    || !tokens.get(c.after).is_some_and(|t| t.text == ";")
                {
                    return Err("unexpected statement in timer window recipe".into());
                }
                next = c.after + 1;
                recipe.styles.push(Style {
                    method: c.name,
                    args: c.spans.iter().map(|&(a, b)| text.slice(a, b)).collect(),
                    start: text.byte(c.start),
                    end: text.byte(tokens[c.after].end),
                });
            } else if c.name == "TimerWindowLastCreated" && c.spans.is_empty() {
                recipe.last.push((text.byte(c.start), text.byte(c.end)));
            }
        }
        if next != tokens.len() {
            return Err("unconsumed timer window recipe".into());
        }
        Ok(recipe)
    }

    fn tail(&self, target: &str) -> String {
        let mut cursor = self.bind;
        let mut body = String::new();
        for &(start, end) in &self.last {
            body.push_str(&self.source[cursor..start]);
            body.push_str(target);
            cursor = end;
        }
        body.push_str(&self.source[cursor..]);
        body
    }

    fn without_border(&self) -> String {
        let mut out = self.source.to_string();
        for style in self.styles.iter().rev().filter(|s| s.border()) {
            let from = self.source[..style.start].trim_end().len();
            out.replace_range(from..style.end, "");
        }
        out
    }

    fn compatible(&self, other: &Self) -> bool {
        localized(self.args[1])
            && localized(other.args[1])
            && self.args[0] == other.args[0]
            && self.args[2..] == other.args[2..]
            && self.field == other.field
            && self
                .styles
                .iter()
                .filter(|s| !s.border())
                .map(|s| (s.method, &s.args))
                .eq(other
                    .styles
                    .iter()
                    .filter(|s| !s.border())
                    .map(|s| (s.method, &s.args)))
    }

    fn layout(&self) -> Option<String> {
        let [style, anchor] = self.styles.as_slice() else {
            return None;
        };
        let [handle, name, enabled] = style.args.as_slice() else {
            return None;
        };
        let [other, point, x, y] = anchor.args.as_slice() else {
            return None;
        };
        let numbered = |s: &str| {
            let digits = s.strip_prefix('-').unwrap_or(s);
            !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit())
        };
        let identifier = |s: &str| s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
        if style.method != "TimerWindowSetStyle"
            || anchor.method != "TimerWindowSetAnchor"
            || *handle != "TimerWindowLastCreated()"
            || handle != other
            || !flag(enabled)
            || !name.starts_with("c_timerWindowStyle")
            || !identifier(name)
            || !point.starts_with("c_anchor")
            || !identifier(point)
            || !numbered(x)
            || !numbered(y)
        {
            return None;
        }
        Some(format!("{name},{enabled},{point},{x},{y}"))
    }
}

pub fn merge(items: Vec<(String, String)>) -> Result<Templates, String> {
    let mut templates = Templates::new();
    for (field, body) in items {
        let current = Recipe::parse(&body)?;
        if current.field != field {
            return Err(format!(
                "constructor assigned to {} instead of {field}",
                current.field
            ));
        }
        let mut family = field;
        for i in 0..family.matches('[').count() {
            family = family.replace(&format!("[i{i}]"), "[]");
        }
        // Once two creators disagree, further observations cannot make the
        // family unique. A separate ownership proof can still resolve it.
        if let Some(entry) = templates.get_mut(&family) {
            if let Some(previous) = entry.as_ref().filter(|x| *x != &body) {
                let earlier = Recipe::parse(previous)?;
                *entry = earlier
                    .compatible(&current)
                    .then(|| earlier.without_border());
            }
        } else {
            templates.insert(family, Some(body));
        }
    }
    Ok(templates)
}

pub fn startup(
    origins: &Clocks,
    templates: &Templates,
    started: &HashSet<String>,
) -> Result<(Clocks, Clocks), String> {
    let mut clocks = Clocks::new();
    let mut layouts = Clocks::new();
    for (family, origin) in origins {
        let Some(Some(recipe)) = templates.get(family) else {
            continue;
        };
        let path = family.replace("[]", "[i0]");
        if !started.contains(origin) || path.ends_with("[i0]") != origin.ends_with("[i0]") {
            continue;
        }
        let parsed = Recipe::parse(recipe)?;
        if parsed.field != path
            || parsed.args[0] != origin
            || !localized(parsed.args[1])
            || !flag(parsed.args[2])
            || !flag(parsed.args[3])
        {
            continue;
        }
        match parsed.styles.as_slice() {
            [] => {}
            [border] if border.border() => {}
            _ => {
                let Some(layout) = parsed.layout() else {
                    continue;
                };
                layouts.insert(path.clone(), layout);
            }
        }
        clocks.insert(path, origin.clone());
    }
    Ok((clocks, layouts))
}

pub fn guarded(recipe: &str, target: &str) -> Result<String, String> {
    let parsed = Recipe::parse(recipe)?;
    let owner = parsed.args[0];
    let create = parsed.create;
    let tail = parsed.tail(target);
    Ok(format!("if ({owner}!=null) {{ {target}={create}; }} if ({target}>0) {{ {tail} }} else {{ DataTableSetString(true,\"UMS.VerifyError\",\"Window creation failed \"+k); }}"))
}

pub(super) fn styling<'s>(
    recipe: &'s str,
    target: &str,
) -> Result<(&'s str, &'s str, String), String> {
    let parsed = Recipe::parse(recipe)?;
    Ok((parsed.args[0], parsed.args[1], parsed.tail(target)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_actual_calls_are_rebound() {
        let src = r#"TimerWindowCreate(clock, StringExternal("夜); 标题"), true, false); w = TimerWindowLastCreated(); TimerWindowSetFormat(TimerWindowLastCreated(),StringToText("TimerWindowLastCreated()"));"#;
        let stmt = guarded(src, "gv_id").unwrap();
        assert!(stmt.contains("夜); 标题"));
        assert!(stmt
            .contains(r#"TimerWindowSetFormat(gv_id,StringToText("TimerWindowLastCreated()"))"#));
        assert!(guarded(&format!("{src} Reward();"), "gv_id").is_err());
        for command in [
            "TimerWindowSetReward(w,1)",
            "TimerWindowSetTimer(w,clock)",
            "TimerWindowSetStyle(w,1)",
        ] {
            assert!(guarded(&format!("{src} {command};"), "gv_id").is_err());
        }
    }

    #[test]
    fn conflicting_clocks_remain_ambiguous_after_a_third_visit() {
        let mk = |clock: &str, title: &str| {
            ("w".to_string(),format!("TimerWindowCreate({clock},StringExternal(\"{title}\"),true,false); w=TimerWindowLastCreated();"))
        };
        assert!(merge(vec![mk("a", "A"), mk("a", "B")]).unwrap()["w"].is_some());
        assert!(merge(vec![mk("a", "A"), mk("b", "B"), mk("a", "A")]).unwrap()["w"].is_none());
    }
}
