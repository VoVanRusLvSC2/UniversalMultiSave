//! Verify bindings in the *delivered* script independently of the Recovery
//! projection. A correct call in another handler cannot satisfy a receipt.
use super::{captions, handler_body, invalid, io, stream};
use std::collections::BTreeMap;
use ums_galaxy::keys::binding_key;

fn once(body: &[&str], code: &str, path: &str) -> io::Result<()> {
    let pattern = stream(code)?;
    if pattern.is_empty()
        || body
            .windows(pattern.len())
            .filter(|s| *s == pattern)
            .count()
            != 1
    {
        return Err(invalid(format!(
            "Missing or duplicate XML operation for {path}: {code}"
        )));
    }
    Ok(())
}

pub(super) fn verify(words: &[&str], rows: &[String]) -> io::Result<()> {
    let mut bindings = BTreeMap::new();
    let mut captions = BTreeMap::new();
    for row in rows {
        if !row.starts_with("PassiveLayout49\t") && !row.starts_with("InitialCaption69\t") {
            continue;
        }
        let columns = row.split('\t').collect::<Vec<_>>();
        let added = match columns.as_slice() {
            ["PassiveLayout49", kind, path, layout] => {
                bindings.insert(*path, (*kind, *layout)).is_none()
            }
            ["InitialCaption69", "Control", path, literal] => {
                captions.insert(*path, *literal).is_none()
            }
            _ => false,
        };
        if !added {
            return Err(invalid("Invalid or duplicate XML record"));
        }
    }
    if bindings.is_empty() && captions.is_empty() {
        return Ok(());
    }
    captions::check(
        words,
        include_str!("../../../../src/ums_scenario/galaxy/PassiveLayout49.galaxy"),
        "UMSF49_PassiveLayout",
    )?;
    let save = handler_body(words, &stream("void UMS_AutoSave(){")?)?;
    let prep = handler_body(words, &stream("void UMS_AutoPrepareFields(){")?)?;
    let guard = handler_body(
        words,
        &stream("bool UMS_AutoCheckFields(bool testConds,bool runActions){")?,
    )?;
    let readback = handler_body(
        words,
        &stream("bool UMSX_Prepare(bool testConds,bool runActions){")?,
    )?;
    if !captions.is_empty() {
        captions::check(
            words,
            include_str!("../../../../src/mod/tracked/ControlProperties.galaxy"),
            "UMSX_libNtve_gf_SetDialogItemText",
        )?;
        captions::check(
            words,
            include_str!("../../../../src/mod/tracked/DialogControls.galaxy"),
            "UMSX_DialogControlSetPropertyAsText",
        )?;
    }
    for (path, (kind, layout)) in bindings {
        let key = binding_key(path, "Control");
        for (phase, body, ret) in [
            (0, save, "return;"),
            (1, guard, "return false;"),
            (2, readback, "return false;"),
        ] {
            once(
                body,
                &format!(
                    r#"if(!UMSF49_PassiveLayout("{key}",{path},{kind},{layout},{phase})){{{ret}}}"#
                ),
                path,
            )?;
        }
        once(
            prep,
            &format!("{path}=UMSX_DialogControlHookupStandard({kind},{layout});"),
            path,
        )?;
        if let Some(literal) = captions.remove(path) {
            if kind != "c_triggerControlTypeLabel" {
                return Err(invalid("Wrong XML caption type"));
            }
            // Linking replaces the stock call with the property journal wrapper.
            let setter = format!(
                "UMSX_libNtve_gf_SetDialogItemText({path},StringExternal({literal}),PlayerGroupAll());"
            );
            once(prep, &setter, path)?;
        }
    }
    if !captions.is_empty() {
        return Err(invalid("Missing XML binding for initial caption"));
    }
    Ok(())
}
