//! Finish the adapter only after every field has one unambiguous verdict.
//! Keep template expansion local, even when generated code contains strings
//! that look exactly like compiler placeholders.
use super::validation::prune;
use std::collections::{BTreeMap, HashMap};

type Counts = BTreeMap<String, usize>;
pub type Hooks = BTreeMap<String, Vec<String>>;

pub fn field_counts(rows: &[String]) -> Result<Counts, String> {
    let mut seen = HashMap::new();
    let mut counts = Counts::new();
    for (index, line) in rows.iter().enumerate() {
        let mut columns = line.split('\t');
        let state = columns.next().unwrap();
        if !matches!(
            state,
            "Supported" | "Partial" | "Unsupported" | "Blocked" | "Unstable"
        ) {
            continue;
        }
        let number = index + 1;
        let kind = columns.next().unwrap_or_default();
        let path = columns.next().unwrap_or_default();
        if kind.is_empty() || path.is_empty() {
            return Err(format!("Missing field identity on report line {number}"));
        }
        if let Some(prior) = seen.insert((kind, path), number) {
            return Err(format!(
                "Duplicate verdict for {kind} {path} on lines {prior} and {number}"
            ));
        }
        *counts.entry(state.into()).or_default() += 1;
    }
    Ok(counts)
}

const SLOTS: [&str; 5] = [
    "install",
    "before_load",
    "capture",
    "restore",
    "continuations",
];

/// Computed timers need a factory before the worker initializer. Installation
/// still belongs to the late adapter, after the trigger handles exist.
pub struct HandlerPhase {
    pub early: String,
    pub late: String,
    pub hooks: Hooks,
}

pub fn handlers(
    clocks: &str,
    events: bool,
    workers: bool,
    camera: bool,
    notes: &str,
) -> Result<HandlerPhase, String> {
    let (early, late) = if clocks.contains("timer UMSA_PrepareClock(") {
        let at = clocks
            .find("void UMSA_RunClock(")
            .ok_or("Missing periodic timer installer")?;
        clocks.split_at(at)
    } else {
        ("", clocks)
    };
    let mut install = vec![
        "UMS_SetRestoreMode(2);".to_string(),
        r#"UMSX_Bind(17,TriggerCreate("UMSX_Repaint"));"#.into(),
    ];
    let mut capture = vec![];
    if camera {
        install.push(r#"UMSX_Bind(18,TriggerCreate("UMS49_CameraRestore"));"#.into());
        capture.push(r#"if (!UMS49_CameraIO(true)) { DataTableSetString(true,"UMS.Block","Invalid camera bounds"); return false; }"#.to_string());
    }
    // Named children must exist before the property journal runs.
    for row in notes
        .lines()
        .filter_map(|s| s.strip_prefix("WindowRecipe49\t"))
    {
        let id = row
            .split('\t')
            .next()
            .unwrap_or_default()
            .parse::<usize>()
            .map_err(|_| "Invalid window recipe owner")?;
        install.push(format!(
            r#"UMSX_Bind(18,TriggerCreate("UMSW49_PrepareWindow{id}"));"#
        ));
    }
    install.push(r#"UMSX_Bind(18,TriggerCreate("UMSX_Prepare"));"#.into());
    capture.extend([
        "UMSX_SavePresentation();".into(),
        "UMSX_SaveCoverage();".into(),
    ]);
    if !clocks.is_empty() {
        install.push("UMSA_InstallClocks();".into());
    }
    let mut restore = vec![];
    if events {
        capture.push("UMSE_IO(true);".into());
        restore.push("UMSE_IO(false);".into());
    }
    let mut continuations = vec![];
    if workers {
        continuations.push("UMSW_Install();".into());
    }
    let hooks = Hooks::from([
        ("install".into(), install),
        ("before_load".into(), vec![]),
        ("capture".into(), capture),
        ("restore".into(), restore),
        ("continuations".into(), continuations),
    ]);
    Ok(HandlerPhase {
        early: early.into(),
        late: late.into(),
        hooks,
    })
}

pub fn bind(source: &str, mut hooks: Hooks) -> Result<String, String> {
    let invalid = |slot: &str| format!("Expected one lifecycle slot for {slot}");
    for name in SLOTS {
        if !hooks.contains_key(name) {
            return Err(invalid(name));
        }
    }
    let mut out = String::with_capacity(source.len());
    for line in source.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        if let Some(slot) = body.strip_prefix('$').filter(|name| SLOTS.contains(name)) {
            let calls = hooks.remove(slot).ok_or_else(|| invalid(slot))?;
            for (i, call) in calls.iter().enumerate() {
                if i != 0 {
                    out.push('\n');
                }
                out.push_str("    ");
                out.push_str(call.trim());
            }
            out.push_str(&line[body.len()..]);
        } else {
            out.push_str(line);
        }
    }
    if let Some(slot) = hooks.keys().next() {
        return Err(invalid(slot));
    }
    Ok(out)
}

pub fn finish(
    mut lines: Vec<String>,
    mut report: Vec<String>,
    inline: Option<Hooks>,
) -> Result<(String, String), String> {
    super::registry::packed::panels::finalize(&lines, &mut report)?;
    let counts = field_counts(&report)?;
    let count = |state: &str| counts.get(state).copied().unwrap_or_default();
    let summary = format!(
        "Fields   {} supported   {} partial   {} skipped   {} unstable",
        count("Supported"),
        count("Partial"),
        count("Unsupported"),
        count("Unstable")
    );
    let mut template = galaxy!("Lifecycle").replace("@FIELDS", &summary);
    if let Some(hooks) = inline {
        template = bind(&template, hooks)?;
    } else {
        // Only our subscriptions run during emergency backup and rollback.
        // Authored callbacks in scenario code retain their public event.
        template = template
            .replace("UMS_OnBeforeSave(", "UMSX_Bind(16,")
            .replace("UMS_OnWorldRestored(", "UMSX_Bind(19,");
    }
    prune(&mut lines)?;
    lines.push(template);
    let mut audit = report.join("\n");
    audit.push('\n');
    Ok((lines.join("\n"), audit))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn empty() -> Hooks {
        SLOTS
            .into_iter()
            .map(|name| (name.into(), vec![]))
            .collect()
    }

    #[test]
    fn handlers_split_factories_and_order_camera_windows_before_presentation() {
        let clocks = "timer UMSA_PrepareClock(){}\nvoid UMSA_RunClock(){}";
        let phase = handlers(clocks, true, true, true, "WindowRecipe49\t17\tx\t2").unwrap();
        assert_eq!(phase.early + &phase.late, clocks);
        let installs = &phase.hooks["install"];
        assert!(installs[2].contains("CameraRestore"));
        assert!(installs[3].contains("PrepareWindow17"));
        assert!(installs[4].contains("UMSX_Prepare"));
        assert_eq!(installs[5], "UMSA_InstallClocks();");
        assert_eq!(phase.hooks["restore"], ["UMSE_IO(false);"]);
        assert_eq!(phase.hooks["continuations"], ["UMSW_Install();"]);
        assert!(handlers("timer UMSA_PrepareClock(", false, false, false, "").is_err());
        assert!(handlers("", false, false, false, "WindowRecipe49\tbad").is_err());
    }
    #[test]
    fn ambiguous_and_incomplete_verdicts_stop_the_build() {
        for invalid in [
            "Partial\tint\t",
            "Unsupported\t\tb",
            "Unstable",
            "Blocked\tint\tv",
        ] {
            let err = field_counts(&["Supported\tint\tv".into(), invalid.into()]).unwrap_err();
            assert!(err.ends_with('2'));
        }
    }
    #[test]
    fn only_owned_markers_and_automatic_subscriptions_change() {
        let authored="string gv_title=\"@FIELDS $install $restore UMS_OnLoaded(\";\n// $capture\nUMS_OnBeforeSave(user);";
        let (adapter, report) = finish(
            vec![authored.into()],
            vec!["Partial\ttrigger\tt".into()],
            None,
        )
        .unwrap();
        let mut hooks = empty();
        hooks.insert("install".into(), vec!["Use(\"$before_load\");".into()]);
        let result = bind(&adapter, hooks).unwrap();
        assert!(result.starts_with(authored));
        assert!(result.contains("UMSX_Bind(16,TriggerCreate("));
        assert!(result.contains("0 supported   1 partial"));
        assert!(result.contains("    Use(\"$before_load\");"));
        assert_eq!(report, "Partial\ttrigger\tt\n");
        assert!(bind(&format!("$install\n{adapter}"), empty()).is_err());
        assert!(bind(&adapter.replace("\n$capture\n", "\n"), empty()).is_err());
        let (direct, _) = finish(vec![], vec![], Some(empty())).unwrap();
        assert!(direct.contains("UMS_OnBeforeSave(TriggerCreate("));
    }
}
