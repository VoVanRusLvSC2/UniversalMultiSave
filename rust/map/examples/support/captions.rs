//! A writeout receipt depends on both control observers and the frozen scene
//! clock. Check the delivered library even when the map itself is unchanged.
use super::{handler_body, invalid, io, stream};

const CONTROLS: &str = include_str!("../../../../src/mod/tracked/DialogControls.galaxy");
const PROPERTIES: &str = include_str!("../../../../src/mod/tracked/ControlProperties.galaxy");
const SESSION: &str = include_str!("../../../../src/mod/tracked/Session.galaxy");

fn check(words: &[&str], source: &str, name: &str) -> io::Result<()> {
    let template = stream(source)?;
    // A module may forward-declare the routine or call it before its body.
    let header = template
        .windows(3)
        .enumerate()
        .find_map(|(i, head)| {
            if head[1] != name
                || head[2] != "("
                || !matches!(head[0], "void" | "int" | "bool" | "fixed")
            {
                return None;
            }
            let args = &template[i..];
            let close = args.iter().position(|&s| s == ")")?;
            (args.get(close + 1) == Some(&"{")).then(|| &args[..=close + 1])
        })
        .ok_or_else(|| invalid(format!("Missing template for {name}")))?;
    let expected = handler_body(&template, header)?;
    if expected.is_empty() || handler_body(words, header)? != expected {
        return Err(invalid(format!(
            "Missing or changed writeout routine {name}"
        )));
    }
    Ok(())
}

pub(super) fn verify(words: &[&str], rows: &[String]) -> io::Result<()> {
    if !rows
        .iter()
        .any(|r| r.contains("AnimatedWriteout") || r.contains("Writeout settings"))
    {
        return Ok(());
    }
    for name in [
        "UMSX_ObserveText",
        "UMSX_ObserveFixed",
        "UMSX_ObserveBool",
        "UMSX_libNtve_gf_CreateDialogItemLabel",
    ] {
        check(words, CONTROLS, name)?;
    }
    for name in ["UMSX_ControlPayload", "UMSX_Properties"] {
        check(words, PROPERTIES, name)?;
    }
    for name in ["UMSX_SceneNow", "UMSX_WriteoutTime", "UMSX_HoldScene"] {
        check(words, SESSION, name)?;
    }
    Ok(())
}

#[test]
fn rejects_partial_installations_and_wrong_time_source() {
    let source = [CONTROLS, PROPERTIES, SESSION].join("\n");
    let rows = ["Decoration49\tControl\tcaption\towner\tLabel\tAnimatedWriteout".to_owned()];
    let test = |s: &str| verify(&stream(s).unwrap(), &rows);
    test(&source).unwrap();
    for token in [
        "uxWriteoutHeld55+=shift",
        "writeLeft==0.0",
        "Left55",
        "Timed55",
        "Write55",
    ] {
        assert!(test(&source.replace(token, "stale")).is_err(), "{token}");
    }
    assert!(test(&format!("{source}\n{SESSION}")).is_err());
    verify(&[], &[]).unwrap();
}
