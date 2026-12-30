//! Rebind windows by their restored handle. Timer changes rebuild the background,
//! so colors and textures must be applied after visibility and layout.
use super::{fill, Phase, Plan, Row, PARTS};
use crate::{calls::Syntax, source::ScalarText};

static PROVIDER: std::sync::LazyLock<std::collections::HashMap<&str, &str>> =
    std::sync::LazyLock::new(|| crate::templates::sections(galaxy!("ProviderClock50")));

pub(super) fn provider(phase: &str, timer: &str, period: &str, clock: &str) -> String {
    let proof = galaxy!("StartupTimerRestore")
        .trim()
        .replace("@timer", timer);
    fill(
        PROVIDER[phase],
        &[
            ("timer", timer),
            ("period", period),
            ("clock", clock),
            ("proof", &proof),
        ],
    )
}

fn decorations(recipe: &str, v: &str, tracked: bool) -> Result<(String, String), String> {
    let (owner, title, style) = super::window_recipes::styling(recipe, v)?;
    let mut layout = if tracked {
        format!("UMSF49_WindowClock(k,{v},{owner},false);")
    } else {
        format!("TimerWindowSetTimer({v},{owner});")
    };
    layout.push_str(&format!(" TimerWindowSetTitle({v},{title});"));
    let parsed = Syntax::parse(&style)?;
    let t = &parsed.items;
    let source = ScalarText::new(&style);
    let mut layers = vec![];
    if t.iter().any(|a| a.text == "c_timerWindowColorBackground")
        && !t.iter().any(|a| a.text == "c_timerWindowImageBackground")
    {
        layers.push(format!("TimerWindowSetImageType({v},c_timerWindowImageBackground,c_triggerImageTypeNineSlice);"));
    }
    let mut cursor = 0;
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
            if let Some((period, clock)) = self.provider_clocks.get(&row.path) {
                if !row.save() {
                    return provider("restore", v, period, clock);
                }
                stmt = format!("{}\n{stmt}", provider("capture", v, period, clock));
            }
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
    fn provider_clock_observes_native_once_and_keeps_raw_epoch_separate() {
        let mut plan = Plan {
            expanded: true,
            ..Default::default()
        };
        plan.startup_timers.insert("tick".into());
        plan.provider_clocks
            .insert("tick".into(), ("60.0".into(), "c_timeReal".into()));
        let row = |phase| plan.row("tick", "timer", vec![], phase).unwrap();
        let save = plan.timer(&row(Phase::Save));
        assert!(
            save.find("UMSX_ObserveProvider(tick,60.0,c_timeReal)")
                .unwrap()
                < save.find("UMSX_Timer(k,tick,true)").unwrap()
        );
        assert!(save.contains("UMSX_TimerGetElapsed(tick)"));
        let prepare = super::super::surface::timer(&plan, &row(Phase::Prepare), false);
        assert!(prepare.contains("UMSX_RetirePrivateTimer(tick)"));
        assert!(prepare.contains("else { UMSX_Timer(k,tick,false); }"));
        let check = provider("validate", "tick", "60.0", "c_timeReal");
        assert!(check.contains("UMS_LoadInt(k+\"Clock\")==c_timeReal"));
        let load = plan.timer(&row(Phase::Restore));
        assert!(load.contains("Provider elapsed mismatch"));
        assert!(load.contains("Timer remainder mismatch"));
        let ages = galaxy!("ClockAge50");
        assert_eq!(ages.matches("UMSX_ProviderElapsed(clock)").count(), 2);
        assert!(!ages.contains("UMSX_TimerGetElapsed("));
        for code in [save, prepare, check, load] {
            assert!(!code.contains('$'));
            Syntax::parse(&code).unwrap();
        }
    }
    #[test]
    fn rebind_calls_without_rewriting_localized_literals() {
        let recipe = r#"TimerWindowCreate(a[i0], StringExternal("夜; TimerWindowLastCreated()"), true, false); w = TimerWindowLastCreated(); TimerWindowShowBorder(TimerWindowLastCreated(),true); TimerWindowSetColor(w,c_timerWindowColorBackground,Color(1,2,3),0.0);"#;
        let (before, after) = decorations(recipe, "w", true).unwrap();
        assert!(before.contains("WindowClock(k,w,a[i0],false)"));
        assert!(before.contains("夜; TimerWindowLastCreated()"));
        assert!(before.contains("TimerWindowShowBorder(w,true);"));
        assert!(!before.contains("SetColor"));
        assert!(after.starts_with("TimerWindowSetImageType(w,"));
        assert!(after
            .ends_with("TimerWindowSetColor(w,c_timerWindowColorBackground,Color(1,2,3),0.0);"));
    }
}
