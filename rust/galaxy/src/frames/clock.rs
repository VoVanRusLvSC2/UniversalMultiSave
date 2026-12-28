//! Wait real time, AI time and mission time have distinct pause semantics.
//! Persist both per-frame flags before selecting exactly one deadline basis.
use super::{Values, HOOKS, SLOTS};
#[derive(Default)]
pub(super) struct Clocks {
    pub ai: bool,
    pub real: bool,
    pub independent: bool,
    pub countdown: bool,
    pub timers: bool,
}
impl Clocks {
    pub fn render(&self, values: &mut Values) {
        let real = self.real || self.countdown || self.timers;
        let mut globals = String::new();
        let mut pause = String::new();
        let mut reset = String::new();
        let mut load = String::new();
        let mut ensure = String::new();
        let mut sleep = String::from("Wait(remaining,c_timeGame);");
        let mut remaining = String::from("{ remaining=uwDeadline[i]-GameGetMissionTime(); }");
        let mut start = String::new();
        let mut thaw = String::new();
        let mut flags = Vec::new();
        let mut elapsed = String::from("left-=GameGetMissionTime();");
        if real || self.ai {
            elapsed = format!("{{ {elapsed} }}");
        }
        if real {
            globals = HOOKS["clockGlobals"].replace("$slots", &SLOTS.to_string());
            ensure = "UMSW_StartClock();".into();
            start = format!("{ensure} {}", HOOKS["clockStart"]);
            pause = "TimerPause(uwClock,true);".into();
            thaw = HOOKS["clockThaw"].into();
            sleep = HOOKS["realSleep"].into();
            reset = "uwReal[i]=false;".into();
            load = "uwReal[i]=UMS_LoadBool(k+\"rt\");".into();
            flags.push("UMS_SaveBool(k+\"rt\",uwReal[i]);");
            elapsed =
                format!("if (uwReal[i]) {{ left-=TimerGetElapsed(uwClock); }} else {elapsed}");
            remaining = HOOKS["realRemaining"].replace("$remaining", &remaining);
        }
        if self.ai {
            globals.push_str(&format!("\nbool[{SLOTS}] uwAI;"));
            reset.push_str(" uwAI[i]=false;");
            load.push_str(" uwAI[i]=UMS_LoadBool(k+\"ai\");");
            sleep = HOOKS["aiSleep"].replace("$sleep", &sleep);
            flags.push("UMS_SaveBool(k+\"ai\",uwAI[i]);");
            elapsed = format!("if (uwAI[i]) {{ left-=AIGetTime(); }} else {elapsed}");
            remaining = HOOKS["aiRemaining"].replace("$remaining", &remaining);
        }
        if self.independent {
            globals.push('\n');
            globals.push_str(galaxy!("WaitGameClock"));
            pause.push_str(HOOKS["gamePause"]);
            elapsed = elapsed.replace("GameGetMissionTime()", "UMSW_GameNow()");
            remaining = remaining.replace("GameGetMissionTime()", "UMSW_GameNow()");
            if real {
                thaw = thaw.replace(
                    "if (runActions) {",
                    &format!("if (runActions) {{ {}", HOOKS["gameResume"]),
                );
            } else {
                thaw = HOOKS["gameThaw"].into();
                start = HOOKS["clockStart"].into();
            }
            start = format!("UMSW_GameNow(); {start}");
        }
        for (used, call) in [
            (self.countdown, "UMSD_Hold"),
            (self.timers, "UMSW_HoldTimers"),
        ] {
            if used {
                pause.push_str(&format!(" {call}(true);"));
                thaw = thaw.replace(
                    "TimerPause(uwClock,false);",
                    &format!("TimerPause(uwClock,false); {call}(false);"),
                );
            }
        }
        let save = format!("{} if (!uwPending[i]) {{ {elapsed} }}", flags.join(" "));
        values.extend([
            ("clockGlobals", globals),
            ("clockPause", pause),
            ("clockThaw", thaw),
            ("clockSave", save),
            ("clockStart", start),
            ("clockLoad", load),
            ("clockSleep", sleep),
            ("ensureClock", ensure),
            ("clockRemaining", remaining),
            ("clockReset", reset),
        ]);
    }
}
