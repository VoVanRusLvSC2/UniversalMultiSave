//! The presentation pass already writes XSpeed. Only scripts that can also
//! change its constraints require an extended record and a new schema.
use super::lifecycle::Hooks;
use crate::{calls::Syntax, field_schema::Schema};

pub(crate) const TEMPLATE: &str = galaxy!("SpeedPolicy54");
pub(crate) const CLAIM: &str = "SpeedPolicy54\tGame\tSpeed\tValue, minimum and lock with readback";
pub(crate) const PREFLIGHT: &str = r#"        if (!UMS54_ValidSpeed()) { DataTableSetString(true,"UMS.Block","Invalid game speed record"); return false; }"#;

fn writes_policy(source: &str) -> Result<bool, String> {
    if !source.contains("GameSetSpeed") {
        return Ok(false);
    }
    let syntax = Syntax::parse(source.trim_start_matches('\u{feff}'))?;
    let found = syntax.calls("GameSetSpeed").any(|call| {
        matches!(call.name, "GameSetSpeedLocked" | "GameSetSpeedValueMinimum")
            && call.spans.len() == 1
            && (call.index == 0 || syntax.items[call.index - 1].text != "void")
    });
    Ok(found)
}

pub fn plan<'a>(
    sources: impl IntoIterator<Item = &'a str>,
    schema: &mut Schema,
    checks: &mut Vec<String>,
    hooks: &mut Hooks,
    report: &mut Vec<String>,
) -> Result<Option<String>, String> {
    for source in sources {
        if writes_policy(source)? {
            schema.add("game-speed-policy-v1", &[]);
            checks.push(PREFLIGHT.into());
            for (slot, operation) in [
                ("capture", "UMS54_SaveSpeed();"),
                ("restore", "UMS54_RestoreSpeed();"),
            ] {
                hooks.entry(slot.into()).or_default().push(operation.into());
            }
            report.push(CLAIM.into());
            return Ok(Some(TEMPLATE.into()));
        }
    }
    Ok(None)
}

#[test]
fn check_includes_and_workers_but_ignore_speed_only_and_trivia() {
    for writer in [
        "GameSetSpeedLocked(Choice(i,j));",
        "GameSetSpeedValueMinimum /* option */ (limits[i]);",
    ] {
        let mut hooks = Hooks::new();
        let mut checks = vec![];
        let mut report = vec![];
        let code = plan(
            ["GameSetSpeedValue(1);", writer, writer],
            &mut Schema::default(),
            &mut checks,
            &mut hooks,
            &mut report,
        )
        .unwrap();
        assert_eq!(code.as_deref(), Some(TEMPLATE));
        assert_eq!(hooks["capture"], ["UMS54_SaveSpeed();"]);
        assert_eq!(hooks["restore"], ["UMS54_RestoreSpeed();"]);
        assert_eq!(checks, [PREFLIGHT]);
        assert_eq!(report, [CLAIM]);
    }
    assert!(!writes_policy(
        r#"native void GameSetSpeedLocked(bool locked);
        // GameSetSpeedLocked(false);
        Log("GameSetSpeedValueMinimum(1)");
        GameSetSpeedValue(2); GameSetSpeedLockedEx(true);"#
    )
    .unwrap());
    assert!(writes_policy("GameSetSpeedLocked(true); Broken(").is_err());
}
