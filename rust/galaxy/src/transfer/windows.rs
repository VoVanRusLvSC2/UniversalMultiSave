//! Rebind windows by their restored handle. Timer changes rebuild the background,
//! so colors and textures must be applied after visibility and layout.
use super::{fill, Phase, Plan, Row, PARTS};
use crate::{calls::Syntax, source::ScalarText};

fn decorations(recipe: &str, v: &str, tracked: bool) -> Result<(String, String), String> {
    let syntax = Syntax::parse(recipe)?;
    let tokens = &syntax.items;
    let text = ScalarText::new(recipe);
    let mut calls = syntax.calls("");
    let Some(create) = calls.next().filter(|c| {
        c.index == 0
            && c.name == "TimerWindowCreate"
            && c.spans.len() == 4
            && tokens.get(c.after).is_some_and(|t| t.text == ";")
    }) else {
        return Ok(Default::default());
    };
    let Some(assignment) = calls.find(|c| {
        c.index > create.after
            && c.name == "TimerWindowLastCreated"
            && c.spans.is_empty()
            && tokens[c.index - 1].text == "="
            && tokens.get(c.after).is_some_and(|t| t.text == ";")
    }) else {
        return Ok(Default::default());
    };
    let arg = |i: usize| {
        let (a, b) = create.spans[i];
        text.slice(a, b)
    };
    let owner = arg(0);
    let mut layout = if tracked {
        format!("UMSF49_WindowClock(k,{v},{owner},false);")
    } else {
        format!("TimerWindowSetTimer({v},{owner});")
    };
    layout.push_str(&format!(" TimerWindowSetTitle({v},{});", arg(1)));
    let start = tokens[assignment.after].end;
    let mut style = String::new();
    let mut cursor = start;
    for c in calls.filter(|c| c.name == "TimerWindowLastCreated" && c.spans.is_empty()) {
        style.push_str(text.slice(cursor, c.start));
        style.push_str(v);
        cursor = c.end;
    }
    style.push_str(&recipe[text.byte(cursor)..]);
    let parsed = Syntax::parse(&style)?;
    let t = &parsed.items;
    let source = ScalarText::new(&style);
    let mut layers = vec![];
    if t.iter().any(|a| a.text == "c_timerWindowColorBackground")
        && !t.iter().any(|a| a.text == "c_timerWindowImageBackground")
    {
        layers.push(format!("TimerWindowSetImageType({v},c_timerWindowImageBackground,c_triggerImageTypeNineSlice);"));
    }
    cursor = 0;
    for c in parsed.calls("TimerWindowSet") {
        if matches!(
            c.name,
            "TimerWindowSetColor" | "TimerWindowSetImageType" | "TimerWindowSetProgressColor"
        ) && (c.index == 0 || t[c.index - 1].text == ";")
            && t.get(c.after).is_some_and(|a| a.text == ";")
        {
            layout.push_str(source.slice(cursor, c.start));
            cursor = t[c.after].end;
            layers.push(source.slice(c.start, cursor).to_owned());
        }
    }
    layout.push_str(&style[source.byte(cursor)..]);
    Ok((layout, layers.join(" ")))
}

impl Plan {
    pub(super) fn window(&self, row: &Row) -> Result<String, String> {
        let v = &row.field;
        let path = &row.path;
        let save = row.save();
        let clock = self.window_clocks.get(path);
        let mut stmt = if save {
            let mut s = fill(PARTS["windowSave"], &[("v", v)]);
            if let Some(owner) = clock {
                s.push_str(&format!(" UMSF49_WindowClock(k,{v},{owner},true);"));
            }
            s
        } else {
            let (skin, layers) = match self.windows.get(&row.family) {
                Some(recipe) => decorations(recipe, v, clock.is_some())?,
                None => Default::default(),
            };
            fill(
                PARTS["windowLoad"],
                &[("skin", &skin), ("layers", &layers), ("v", v)],
            )
        };
        if self.owned_windows.contains(&row.family) {
            if save {
                stmt.push_str(&format!(
                    " if ({v}<=0) {{ UMS_SaveInt(k+\"Vacant49\",{v}); }}"
                ));
            } else {
                stmt.push_str(&format!(" UMSF49_CheckWindowPresence(k,{v});"));
            }
        }
        if matches!(row.phase, Phase::Save | Phase::Restore) {
            if let Some(timer) = self.checked_windows.get(path) {
                stmt.push_str(&format!(" UMSX_PrivateWindow47(k,{v},{timer},{save});"));
            }
        }
        Ok(stmt)
    }

    pub(super) fn timer(&self, row: &Row) -> String {
        let v = &row.field;
        let op = match (self.expanded, row.save()) {
            (true, true) => "timerSnapshot",
            (true, false) => "timerRestore",
            (false, true) => "timerSave",
            (false, false) => "timerLoad",
        };
        let mut stmt = fill(PARTS[op], &[("v", v)]);
        if !matches!(row.phase, Phase::Save | Phase::Restore) {
            return stmt;
        }
        if self.retire_timers.contains(&row.path) {
            if row.save() {
                if self.expanded {
                    stmt.push_str(" else { UMS_SaveInt(k,-1); }");
                }
                let proof = galaxy!("TimerSnapshot").trim().replace("@timer", v);
                stmt.push_str(&format!(" if ({v}!=null) {{ {proof} }}"));
            } else {
                let proof = galaxy!("StartupTimerRestore").trim().replace("@timer", v);
                stmt.push(' ');
                stmt.push_str(
                    &galaxy!("PrivateTimerRestore")
                        .replace("@timer", v)
                        .replace("@proof", &proof),
                );
            }
        } else if self.startup_timers.contains(&row.path) {
            let proof = if row.save() {
                galaxy!("StartupTimerSave")
                    .trim()
                    .replace("@snapshot", galaxy!("TimerSnapshot").trim())
            } else {
                galaxy!("StartupTimerRestore").trim().to_owned()
            };
            stmt.push(' ');
            stmt.push_str(&proof.replace("@timer", v));
        }
        stmt
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rebind_calls_without_rewriting_localized_literals() {
        let recipe = r#"TimerWindowCreate(a[i0], StringExternal("夜; TimerWindowLastCreated()"), true, false); w = TimerWindowLastCreated(); TimerWindowShowBorder(TimerWindowLastCreated(),true); TimerWindowSetColor(w,c_timerWindowColorBackground,Color(1,2,3));"#;
        let (before, after) = decorations(recipe, "w", true).unwrap();
        assert!(before.contains("WindowClock(k,w,a[i0],false)"));
        assert!(before.contains("夜; TimerWindowLastCreated()"));
        assert!(before.contains("TimerWindowShowBorder(w,true);"));
        assert!(!before.contains("SetColor"));
        assert!(after.starts_with("TimerWindowSetImageType(w,"));
        assert!(
            after.ends_with("TimerWindowSetColor(w,c_timerWindowColorBackground,Color(1,2,3));")
        );
    }
}
