//! Recognize a single-owner timer + window lifetime. Reject escaping
//! references rather than substituting a later TimerLastStarted value.
use super::{apply, fill, Edit, PARTS, WAIT};
use crate::{
    calls::{Call, Syntax},
    frames::entry::ScalarText,
    Kind,
};
use std::collections::HashMap;

fn compact(text: &str) -> String {
    crate::tokens(text).flatten().map(|t| t.text).collect()
}

struct View<'s> {
    text: ScalarText<'s>,
    syntax: Syntax<'s>,
    sites: HashMap<usize, Call<'s>>,
    uses: HashMap<&'s str, Vec<usize>>,
}
impl<'s> View<'s> {
    fn parse(body: &'s str) -> Result<Self, String> {
        let syntax = Syntax::parse(body)?;
        let sites = syntax.calls("").map(|call| (call.index, call)).collect();
        let mut uses: HashMap<_, Vec<_>> = HashMap::new();
        for (i, t) in syntax
            .items
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == Kind::Name)
        {
            uses.entry(t.text).or_default().push(i);
        }
        Ok(Self {
            text: ScalarText::new(body),
            syntax,
            sites,
            uses,
        })
    }
    fn word(&self, i: usize) -> &str {
        self.syntax.items.get(i).map_or("", |t| t.text)
    }
    fn arg(&self, c: &Call<'_>, i: usize) -> &str {
        let (a, b) = c.spans[i];
        self.text.slice(a, b)
    }
    fn first(&self, c: &Call<'_>, expected: &str) -> bool {
        !c.spans.is_empty() && compact(self.arg(c, 0)) == expected
    }
    fn local(&self, name: &str, start: usize) -> Option<Edit> {
        let &[decl, assign, read] = self.uses.get(name)?.as_slice() else {
            return None;
        };
        if decl == 0
            || assign == 0
            || read != start + 2
            || self.word(decl - 1) != "timer"
            || self.word(decl + 1) != ";"
            || !matches!(self.word(assign - 1), ";" | "{" | "}")
            || !(assign + 1..assign + 6).map(|pos| self.word(pos)).eq([
                "=",
                "TimerCreate",
                "(",
                ")",
                ";",
            ])
        {
            return None;
        }
        let mut depth = 0;
        for i in assign + 6..start {
            match self.word(i) {
                "TimerLastCreated" => return None,
                "{" => depth += 1,
                "}" if depth == 0 => return None,
                "}" => depth -= 1,
                _ => {}
            }
        }
        if depth != 0 {
            return None;
        }
        let ts = &self.syntax.items;
        Some((ts[assign].start, ts[assign + 5].end, String::new()))
    }
    /// Optional array assignment immediately after creating the window.
    /// Capture the index before restoring the alias into its original field.
    fn binding(&self, left: usize, id: &str, prior: usize, edits: &mut Vec<Edit>) -> Option<usize> {
        let ts = &self.syntax.items;
        let base = ts.get(left)?;
        if base.kind != Kind::Name || self.word(left + 1) != "[" {
            return None;
        }
        let close = self.syntax.closes[left + 1];
        let mut eq = close + 1;
        while self.word(eq) == "." && ts.get(eq + 1)?.kind == Kind::Name {
            eq += 2;
        }
        if self.word(eq) != "=" {
            return None;
        }
        let rhs = self.sites.get(&(eq + 1))?;
        if rhs.name != "TimerWindowLastCreated"
            || !rhs.spans.is_empty()
            || self.word(rhs.after) != ";"
        {
            return None;
        }
        let index = self.text.slice(ts[left + 1].end, ts[close].start);
        let tail = self.text.slice(ts[close].end, ts[eq].start).trim();
        let value = fill(
            PARTS["bind"],
            &[
                ("id", id),
                ("index", index),
                ("base", base.text),
                ("tail", tail),
            ],
        );
        edits.push((base.start, rhs.end, value));
        let target = compact(self.text.slice(base.start, ts[eq].start));
        for c in self
            .sites
            .values()
            .filter(|c| c.name == "TimerWindowDestroy" && c.start < prior)
        {
            if self.first(c, &target) {
                edits.push((
                    c.start,
                    c.end,
                    fill(PARTS["destroy"], &[("window", self.arg(c, 0))]),
                ));
            }
        }
        Some(rhs.after + 1)
    }
    fn sequence(&self, start: &Call<'_>, id: &str) -> Option<Vec<Edit>> {
        let ts = &self.syntax.items;
        if start.spans.len() != 4
            || (start.index != 0 && !matches!(self.word(start.index - 1), ";" | "{" | "}"))
            || compact(self.arg(start, 2)) != "false"
            || self.word(start.after) != ";"
        {
            return None;
        }
        let mut edits = vec![];
        let timer = compact(self.arg(start, 0));
        if timer != "TimerCreate()" {
            edits.push(self.local(&timer, start.index)?);
        }
        edits.push((
            start.start,
            start.end,
            fill(
                PARTS["start"],
                &[
                    ("id", id),
                    ("duration", self.arg(start, 1)),
                    ("clock", self.arg(start, 3)),
                ],
            ),
        ));
        let mut i = start.after + 1;
        let mut created = false;
        while let Some(c) = self.sites.get(&i) {
            if self.word(c.after) != ";" {
                return None;
            }
            if !created {
                if c.name != "TimerWindowCreate"
                    || c.spans.len() != 4
                    || !self.first(c, "TimerLastStarted()")
                {
                    return None;
                }
            } else if c.name == WAIT {
                break;
            } else if !matches!(c.name, "TimerWindowShow" | "TimerWindowSetAnchor")
                || !self.first(c, "TimerWindowLastCreated()")
            {
                return None;
            }
            let args = (1..c.spans.len())
                .map(|p| self.arg(c, p))
                .collect::<Vec<_>>()
                .join(", ");
            edits.push((
                c.start,
                c.end,
                fill(
                    PARTS["window"],
                    &[
                        ("name", c.name.strip_prefix("TimerWindow")?),
                        ("id", id),
                        ("args", &args),
                    ],
                ),
            ));
            i = c.after + 1;
            if !created && !self.sites.contains_key(&i) {
                i = self.binding(i, id, start.start, &mut edits)?;
            }
            created = true;
        }
        let wait = self.sites.get(&i)?;
        if !created
            || wait.name != WAIT
            || wait.spans.len() != 3
            || !self.first(wait, "TimerLastStarted()")
        {
            return None;
        }
        let close = self.sites.get(&(wait.after + 1))?;
        if close.name != "TimerWindowDestroy"
            || !self.first(close, "TimerWindowLastCreated()")
            || self.word(close.after) != ";"
        {
            return None;
        }
        let mut polling = String::new();
        if let Some(after) = self.sites.get(&(close.after + 1)) {
            if self.first(after, "UnitLastCreated()") {
                let unit = self.sites.get(&(after.index + 2))?;
                edits.push((unit.start, unit.end, format!("{id}Unit")));
                polling.push_str(&fill(PARTS["unit"], &[("id", id)]));
                polling.push('\n');
            }
        }
        polling.push_str(&fill(
            PARTS["pending"],
            &[
                ("id", id),
                ("limit", self.arg(wait, 1)),
                ("mode", self.arg(wait, 2)),
            ],
        ));
        edits.push((wait.start, wait.end, polling));
        edits.push((ts[wait.after].start, ts[wait.after].end, String::new()));
        edits.push((close.start, close.end, fill(PARTS["close"], &[("id", id)])));
        Some(edits)
    }
}

pub(super) fn lower(body: &str) -> Result<(String, usize), String> {
    if !body.contains("TimerStart") {
        return Ok((body.to_owned(), 0));
    }
    let view = View::parse(body)?;
    let mut edits = vec![];
    let mut count = 0;
    for (i, _) in view
        .syntax
        .items
        .iter()
        .enumerate()
        .filter(|(_, t)| t.text == "TimerStart")
    {
        let Some(start) = view.sites.get(&i) else {
            continue;
        };
        let id = format!("lv_umsCountdown{count}");
        if body.contains(&id) {
            continue;
        }
        if let Some(plan) = view.sequence(start, &id) {
            edits.extend(plan);
            count += 1;
        }
    }
    Ok((apply(body, edits)?, count))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SEQ: &str = "TimerStart(t, Roll(), false, c_timeGame);
TimerWindowCreate(TimerLastStarted(), null, true, false);
items[Index()].clock = TimerWindowLastCreated();
TimerWindowShow(TimerWindowLastCreated(), users, true);
libNtve_gf_WaitForTimer(TimerLastStarted(), Threshold(), false);
TimerWindowDestroy(TimerWindowLastCreated());
Credit(UnitLastCreated());";
    #[test]
    fn countdown_keeps_single_evaluation_and_alias() {
        let body = format!("timer t; t=TimerCreate(); {SEQ}");
        let (source, n) = lower(&body).unwrap();
        assert_eq!(n, 1);
        assert!(source.contains("UMSD_Show(lv_umsCountdown0, users, true)"));
        assert!(
            source.contains("items[udIndex[lv_umsCountdown0]].clock = udWindow[lv_umsCountdown0]")
        );
        for call in ["Index()", "Roll()", "Threshold()", "UnitLastCreated()"] {
            assert_eq!(source.matches(call).count(), 1);
        }
        assert!(source.contains("Credit(lv_umsCountdown0Unit);"));
    }
    #[test]
    fn aliases_periodic_timers_and_interleaved_effects_reject_the_whole_plan() {
        let body = format!("timer t; t=TimerCreate(); {SEQ}");
        for input in [
            body.replace("Roll(), false", "Roll(), true"),
            body.replace("TimerWindowShow", "SideEffect(); TimerWindowShow"),
            format!("{body} Keep(t);"),
            body.replace("TimerStart", "Use(TimerLastCreated()); TimerStart"),
        ] {
            assert_eq!(lower(&input).unwrap(), (input, 0));
        }
    }
}
