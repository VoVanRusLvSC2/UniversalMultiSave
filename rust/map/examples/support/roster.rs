//! Match each atomic receipt to both halves of the group and the packed
//! lifecycle. A field verdict by itself does not prove a live click target.
use super::{captions, handler_body, invalid, io, stream};
use std::collections::BTreeMap;
use ums_galaxy::{
    keys::binding_key,
    presentation::{rewrite, Pass},
};

fn once(words: &[&str], query: &str) -> io::Result<()> {
    let expected = stream(query)?;
    if words
        .windows(expected.len())
        .filter(|w| *w == expected)
        .count()
        != 1
    {
        return Err(invalid(format!(
            "Missing or duplicate button group operation {query}"
        )));
    }
    Ok(())
}

pub(super) fn verify(words: &[&str], rows: &[String]) -> io::Result<()> {
    let mut groups = BTreeMap::new();
    for row in rows.iter().filter(|r| r.starts_with("Roster60\t")) {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [_, kind, path, owner, button, lo, hi, width, handler] = fields.as_slice() else {
            return Err(invalid("Malformed button group receipt"));
        };
        let bit = match *kind {
            "Dialog" if path == owner => 1,
            "Control" if *path == format!("{button}[i0]") => 2,
            _ => return Err(invalid("Unknown button group member")),
        };
        let status = format!("Supported\t{kind}\t{path}\t");
        let entry = groups
            .entry((*owner, *button, *lo, *hi, *width, *handler))
            .or_insert(0);
        if *entry & bit != 0 || rows.iter().filter(|r| r.starts_with(&status)).count() != 1 {
            return Err(invalid(format!(
                "Incomplete button group coverage for {path}"
            )));
        }
        *entry |= bit;
    }
    if groups.is_empty() {
        if words.contains(&"UMSF60_Cell") {
            return Err(invalid("Button group receipts missing"));
        }
        return Ok(());
    }
    let checks = rewrite(
        include_str!("../../../../src/ums_scenario/galaxy/RosterCheck60.galaxy"),
        Pass::Table,
    )
    .map_err(invalid)?;
    for method in ["UMSF60_Button", "UMSF60_Cell", "UMSF60_Window"] {
        captions::check(words, &checks, method)?;
    }
    let stage = |head: &str| handler_body(words, &stream(head)?);
    let save = stage("void UMS_AutoSave(){")?;
    let validate = stage("bool UMS_AutoCheckFields(bool testConds,bool runActions){")?;
    let prepare = stage("void UMS_AutoPrepareFields(){")?;
    let readback = stage("bool UMSX_Prepare(bool testConds,bool runActions){")?;
    let restore = stage("void UMS_AutoRestore(){")?;
    let refresh = stage("void UMS_AutoRefresh(){")?;
    for ((owner, buttons, lo, hi, width, _), mask) in groups {
        if mask != 3 {
            return Err(invalid(format!("Missing button group member {owner}")));
        }
        let key = binding_key(owner, "Dialog");
        let path = format!("{buttons}[i0]");
        let factory = stage(&format!("bool UMSF60_Build{key}(){{"))?;
        let source = include_str!("../../../../src/ums_scenario/galaxy/Roster60.galaxy")
            .replace("@key", &key)
            .replace("@owner", owner)
            .replace("@button", buttons)
            .replace("@width", width)
            .replace("@low", lo)
            .replace("@high", hi);
        let life = rewrite(
            source
                .split_once("void UMSF60_Clear")
                .map(|(_, tail)| format!("void UMSF60_Clear{tail}"))
                .ok_or_else(|| invalid("Missing roster lifecycle"))?
                .as_str(),
            Pass::Table,
        )
        .map_err(invalid)?;
        for operation in ["Clear", "Intact", "Ensure"] {
            captions::check(words, &life, &format!("UMSF60_{operation}{key}"))?;
        }
        once(refresh, &format!("UMS_RegisterDialog(k,{owner});"))?;
        once(refresh, &format!("UMS_RegisterControl(k,{path});"))?;
        once(save, &format!("UMS_SaveBool(k+\"Live\",{owner}>0);"))?;
        once(
            validate,
            &format!("if(!UMSF60_Window(k,{owner},true)){{return false;}}"),
        )?;
        once(prepare, &format!("if(!UMSF60_Ensure{key}(k)){{return;}}"))?;
        once(
            prepare,
            &format!("if({path}>0){{UMSX_Control(k,{path},false);}}"),
        )?;
        once(restore, &format!("UMSF60_Window(k,{owner},false)"))?;
        for (phase, body, stop) in [
            (0, save, "return;"),
            (1, validate, "return false;"),
            (2, readback, "return false;"),
        ] {
            once(
                body,
                &format!(
                    r#"if(!UMSF60_Cell(k,{path},"{key}",{owner},i0>={lo}&&i0<={hi},{phase})){{{stop}}}"#
                ),
            )?;
        }
        // Verify the same observer immediately follows both publications.
        let axis = factory
            .windows(2)
            .find(|p| p[0] == "int")
            .ok_or_else(|| invalid("Missing roster axis"))?[1];
        once(factory, &format!("{axis}={lo};while({axis}<={hi}){{"))?;
        let claim=format!("{buttons}[{axis}]=DialogControlLastCreated();UMSX_ObserveText({buttons}[{axis}],c_triggerControlPropertyText,PlayerGroupAll(),");
        once(factory, &claim)?;
        let prefix = stream(&claim)?;
        let at = factory
            .windows(prefix.len())
            .position(|w| w == prefix)
            .unwrap();
        let size = factory[at + prefix.len()..]
            .iter()
            .position(|t| *t == ";")
            .ok_or_else(|| invalid("Unterminated caption"))?
            + prefix.len()
            + 1;
        if words
            .windows(size)
            .filter(|w| *w == &factory[at..at + size])
            .count()
            != 2
        {
            return Err(invalid(format!(
                "Missing original caption observer for {buttons}"
            )));
        }
    }
    Ok(())
}
