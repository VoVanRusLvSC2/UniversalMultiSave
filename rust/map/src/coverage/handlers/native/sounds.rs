//! Bind playback checks to the generated dense loops. Restore runs after
//! scene replay and before workers resume, when an active handle can be
//! compared to the captured record even if live slots were compacted.
use ums_galaxy::transfer::{
    lifecycle::Hooks,
    names::rename,
    pipeline::{Pipeline, Program},
    voices, Output, Phase,
};

const REPLAY: &str = include_str!("../../../../../../src/ums_scenario/galaxy/SoundReplay50.galaxy");
const HOOK: &str = r#"if (DataTableGetString(true,"UMS.VerifyError")!="" || !UMSF50_CheckSoundFields()) { return false; }"#;

pub(super) fn install(
    pipeline: &Pipeline<'_>,
    body: &mut Program,
    lines: &mut Vec<String>,
    hooks: &mut Hooks,
) -> Result<(), String> {
    let mut checks = vec![];
    let mut restore = vec![];
    let mut report = vec![];
    let mut rank = 0;
    for field in &pipeline.schedule.fields {
        let path = &field.path;
        if field.kind != "sound" || pipeline.plan.absent.contains(path) {
            continue;
        }
        rank = rank.max(field.axes.len());
        for phase in [Phase::Save, Phase::Restore] {
            let row = pipeline
                .plan
                .row(path, "sound", field.axes.clone(), phase)?;
            let stmt = pipeline.plan.statement(&row)?;
            let expected = Output {
                code: stmt.code,
                checks: stmt.checks,
                report: stmt.report,
                ..Default::default()
            };
            if !body.confirms(pipeline, &row, &expected)? {
                return Err(format!("Incomplete sound {phase:?} transfer for {path}"));
            }
            if pipeline.plan.owned_sounds.contains(path) {
                if row.save() {
                    checks.extend(row.begin());
                    checks.extend(row.finish(voices::CHECK)?);
                } else {
                    restore.extend(row.begin());
                    restore.extend(row.finish(&voices::readback(&row.field))?);
                }
            } else if row.save() {
                checks.extend(row.begin());
                checks.extend(row.finish(r#"if (!UMSF50_SoundAudience(k)) { DataTableSetString(true,"UMS.Block","Invalid sound audience "+k); return false; }"#)?);
            } else {
                restore.extend(row.begin());
                restore.extend(row.finish(&format!(
                    r#"p=UMSF50_SoundState(k,{}); if (p<0) {{ DataTableSetString(true,"UMS.VerifyError","Sound binding mismatch "+k); return false; }} mask+=p;"#,
                    row.field
                ))?);
            }
        }
        report.push(format!("SoundReplay50\tsound\t{path}\tReplay slot, link, mapped owner and listeners, volume, pause, seek and spatial journals checked. Playback cursor estimated."));
    }
    if restore.is_empty() {
        return Ok(());
    }

    let mut verify = vec![
        "bool UMSF50_CheckSoundFields() {".into(),
        "    string k;".into(),
        "    int p;".into(),
        "    int mask=0;".into(),
    ];
    verify.extend((0..rank).map(|i| format!("    int i{i};")));
    verify.extend(restore);
    verify.push(r#"    if (mask>0) { DataTableSetString(true,"UMS.UIReport",DataTableGetString(true,"UMS.UIReport")+"<n/>Expired or untracked sound references  "+IntToString(mask)); }"#.into());
    verify.extend(["    return true;".into(), "}".into()]);
    let source = rename(&verify.join("\n"), &pipeline.closing.labels)?;
    lines.push(REPLAY.into());
    if !pipeline.plan.owned_sounds.is_empty() {
        lines.push(voices::CODE.into());
    }
    lines.push(source);
    body.checks.extend(checks);
    body.report.extend(report);
    hooks
        .entry("restore".into())
        .or_default()
        .insert(0, HOOK.into());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_galaxy::{
        calls::Syntax,
        transfer::{
            closing::Closing,
            names,
            phases::Setup,
            pipeline::{Field, Schedule},
            router::Router,
            Names, Plan,
        },
    };

    fn check(mut test: impl FnMut(&Pipeline<'_>, &mut Program)) {
        let path = "k[i0].voice[i1]";
        let schedule = Schedule {
            fields: vec![
                Field {
                    path: "silent".into(),
                    kind: "sound".into(),
                    axes: vec![],
                },
                Field {
                    path: path.into(),
                    kind: "sound".into(),
                    axes: vec![("i0".into(), "2".into()), ("i1".into(), "3".into())],
                },
            ],
            common: vec![0, 1],
            prepare: vec![],
            bounds: Default::default(),
            branches: Default::default(),
            live: Default::default(),
            images: Default::default(),
        };
        let conflicts = Names::from(["k".into(), "i0".into(), "p".into(), "mask".into()]);
        let pipeline = Pipeline {
            schedule: &schedule,
            setup: &Setup {
                axes: 2,
                ..Default::default()
            },
            router: &Router::default(),
            closing: &Closing {
                labels: names::labels(&conflicts, "").unwrap(),
                ..Default::default()
            },
            plan: &Plan {
                expanded: true,
                conflicts,
                absent: Names::from(["silent".into()]),
                ..Default::default()
            },
        };
        let mut body = pipeline
            .compile(vec![], vec![], vec![], |_, _| panic!())
            .unwrap();
        test(&pipeline, &mut body);
    }

    #[test]
    fn readback_preserves_axes_and_protected_names_after_restore() {
        check(|pipeline, body| {
            let mut lines = vec![];
            let mut hooks = Hooks::from([("restore".into(), vec!["Resume();".into()])]);
            install(pipeline, body, &mut lines, &mut hooks).unwrap();
            let script = lines.join("\n");
            let checks = pipeline
                .setup
                .validation(
                    body.checks.clone(),
                    &pipeline.closing.labels,
                    false,
                    false,
                    false,
                )
                .unwrap()
                .join("\n");
            Syntax::parse(&script).unwrap();
            Syntax::parse(&checks).unwrap();
            assert!(script
                .contains("umsLocal_p=UMSF50_SoundState(umsLocal_k,k[umsLocal_i0].voice[i1])"));
            assert!(script.contains("umsLocal_mask+=umsLocal_p"));
            assert_eq!(script.matches("=UMSF50_SoundState(").count(), 1);
            assert!(!script.contains("@global@"));
            assert_eq!(
                checks.matches("UMSF50_SoundAudience(umsLocal_k)").count(),
                1
            );
            assert_eq!(checks.matches("UMSF50_SoundRecord(umsLocal_k)").count(), 1);
            assert_eq!(
                body.report
                    .iter()
                    .filter(|s| s.starts_with("SoundReplay50\t"))
                    .count(),
                1
            );
            assert_eq!(hooks["restore"], [HOOK, "Resume();"]);
        });
    }

    #[test]
    fn missing_preflight_changed_slot_or_swapped_field_cannot_pass() {
        for needle in [
            "UMSX_SoundSlot(",
            "UMSX_ReplayedSound(",
            "UMSF50_SoundRecord(",
            "SoundRecord50\t",
        ] {
            check(|pipeline, body| {
                let line = body
                    .lines
                    .iter_mut()
                    .chain(&mut body.checks)
                    .chain(&mut body.report)
                    .find(|line| line.contains(needle))
                    .unwrap();
                *line = line.replace(needle, "wrong");
                assert!(install(pipeline, body, &mut vec![], &mut Hooks::new()).is_err());
            });
        }
    }

    #[test]
    fn invariant_only_plan_has_no_playback_dependency() {
        let schedule = Schedule {
            fields: vec![Field {
                path: "quiet".into(),
                kind: "sound".into(),
                axes: vec![],
            }],
            common: vec![0],
            prepare: vec![],
            bounds: Default::default(),
            branches: Default::default(),
            live: Default::default(),
            images: Default::default(),
        };
        let pipeline = Pipeline {
            schedule: &schedule,
            setup: &Setup::default(),
            plan: &Plan {
                expanded: true,
                absent: Names::from(["quiet".into()]),
                ..Default::default()
            },
            router: &Router::default(),
            closing: &Closing::default(),
        };
        let mut body = pipeline
            .compile(vec![], vec![], vec![], |_, _| panic!())
            .unwrap();
        let mut hooks = Hooks::new();
        let mut lines = vec![];
        install(&pipeline, &mut body, &mut lines, &mut hooks).unwrap();
        assert!(lines.is_empty() && hooks.is_empty());
    }
}
