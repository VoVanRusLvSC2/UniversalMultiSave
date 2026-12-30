//! Compare the actual packed transfer helpers and their phase bindings.
use super::{
    calls::endpoints,
    workers::{count, Bodies},
    CHECK,
};
use crate::transfer::speed::{CLAIM, PREFLIGHT, TEMPLATE};

pub fn verify(words: &[&str], rows: &[String]) -> Result<(), String> {
    let mut claims = rows.iter().filter(|r| r.starts_with("SpeedPolicy54\t"));
    if !words.contains(&"UMS54_SaveSpeed") && claims.clone().next().is_none() {
        return Ok(());
    }
    if claims.next().map(String::as_str) != Some(CLAIM) || claims.next().is_some() {
        return Err("Missing or repeated speed policy claim".into());
    }
    let phases = Bodies::new(words, &endpoints(words)?);
    if count(words, TEMPLATE)? != 1 {
        return Err("Game speed transaction changed during linking".into());
    }
    for (phase, action) in [
        ("UMS_AutoCapture", "UMS54_SaveSpeed();"),
        ("UMS_AutoCapture", "UMSX_SavePresentation();"),
        (CHECK, PREFLIGHT),
        ("UMS_AutoApply", "UMS54_RestoreSpeed();"),
    ] {
        if count(phases.get(phase)?, action)? != 1 || count(words, action)? != 1 {
            return Err(format!(
                "Missing or duplicate game speed operation in {phase}"
            ));
        }
    }
    Ok(())
}

#[test]
fn reject_omissions_duplicate_writes_and_wrong_phases() {
    let source = format!(
        "{TEMPLATE}
        void UMS_AutoCapture() {{ UMS54_SaveSpeed(); UMSX_SavePresentation(); }}
        void UMS_AutoCheckFields() {{ {PREFLIGHT} }}
        void UMS_AutoApply() {{ UMS54_RestoreSpeed(); }}"
    );
    let run = |src: &str, r: &[String]| verify(&super::calls::lex(src).unwrap(), r);
    let claims = [CLAIM.to_owned()];
    run(&source, &claims).unwrap();
    assert!(run(&source, &[]).is_err());
    for (from, to) in [
        ("UMS54_SaveSpeed();", ""),
        ("UMSX_SavePresentation();", ""),
        (
            "UMS54_RestoreSpeed();",
            "UMS54_RestoreSpeed(); UMS54_RestoreSpeed();",
        ),
        ("UMS_AutoApply", "UMS_Other"),
        ("GameSetSpeedValueMinimum(minimum);", ""),
        (PREFLIGHT, ""),
    ] {
        assert!(run(&source.replace(from, to), &claims).is_err(), "{from}");
    }
}
