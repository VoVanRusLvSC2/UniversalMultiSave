//! Verify the packed script separately from the emitter. An unused helper
//! or a guard on a different row cannot certify the bank being loaded.
use super::{invalid, io, phases::stream};
use std::collections::{BTreeMap, HashSet};
use ums_galaxy::keys::binding_key;

fn packed_helper() -> String {
    // The publication pass routes variable Data Table keys through the
    // session registry. Validate both calls in their delivered form.
    include_str!("../../../../src/ums_scenario/galaxy/PersistentChild50.galaxy").replace(
        "DataTableSetString(true,err,",
        "DataTableSetString(true,UMSX_TableKey(err),",
    )
}

fn once(words: &[&str], code: &str) -> io::Result<()> {
    let snippet = stream(code)?;
    if words
        .windows(snippet.len())
        .filter(|w| *w == snippet)
        .count()
        != 1
    {
        return Err(invalid(format!(
            "Missing or duplicate persistent child evidence: {code}"
        )));
    }
    Ok(())
}

pub(super) fn verify(words: &[&str], rows: &[String]) -> io::Result<()> {
    let mut witnesses = BTreeMap::new();
    let mut supported = HashSet::new();
    for row in rows {
        let cols = row.split('\t').collect::<Vec<_>>();
        match cols.as_slice() {
            ["PersistentChild50", "Control", path, parent, slots] => {
                if witnesses.insert(*path, (*parent, *slots)).is_some() {
                    return Err(invalid("Duplicate persistent child"));
                }
            }
            ["Supported", "Control", path, reason]
                if reason.starts_with("Persistent startup slots under ") =>
            {
                if !supported.insert(*path) {
                    return Err(invalid("Duplicate persistent verdict"));
                }
            }
            _ => {}
        }
    }
    if witnesses.len() != supported.len() || witnesses.keys().any(|k| !supported.contains(k)) {
        return Err(invalid("Unpaired persistent child verdict"));
    }
    if witnesses.is_empty() {
        if words.contains(&"UMSF50_PersistentChild") {
            return Err(invalid("Unreported persistent child"));
        }
        return Ok(());
    }
    once(words, &packed_helper())?;
    if witnesses.values().any(|(_, slots)| {
        slots.contains("c_triggerControlTypePulldown")
            || slots.contains("c_triggerControlTypeListBox")
    }) {
        once(
            words,
            include_str!("../../../../src/ums_scenario/galaxy/RegisteredList50.galaxy"),
        )?;
    }
    let functions = [
        "UMS_AutoSave",
        "UMS_AutoCheckFields",
        "UMSX_Prepare",
        "UMS_AutoPrepareFields",
    ];
    let mut stages = BTreeMap::new();
    for (i, pair) in words.windows(2).enumerate() {
        if pair[1] != "(" || !functions.contains(&pair[0]) {
            continue;
        }
        let Some(open) = words[i..].iter().position(|t| *t == ")").map(|j| i + j + 1) else {
            continue;
        };
        if words.get(open) != Some(&"{") {
            continue;
        }
        let mut depth = 1;
        let end = words[open + 1..]
            .iter()
            .position(|t| {
                if *t == "{" {
                    depth += 1;
                } else if *t == "}" {
                    depth -= 1;
                }
                depth == 0
            })
            .ok_or_else(|| invalid("Invalid startup phase"))?;
        let body = words[open + 1..open + 1 + end]
            .iter()
            .map(
                |&s| match s.strip_prefix("umsLocal_").map(|v| v.trim_end_matches('_')) {
                    Some("k") => "k",
                    Some("i0") => "i0",
                    _ => s,
                },
            )
            .collect::<Vec<_>>();
        if stages.insert(pair[0], body).is_some() {
            return Err(invalid("Duplicate startup phase"));
        }
    }
    if stages.len() != 4 {
        return Err(invalid("Missing persistent child phase"));
    }
    for (path, (parent, slots)) in witnesses {
        let key = binding_key(path, "Control");
        let selector = format!("UMSF50_Kind{key}");
        let mut body = format!("int {selector}(int index) {{");
        let mut occupied = HashSet::new();
        for pair in slots.split(',') {
            let (n, kind) = pair.split_once('=').ok_or_else(|| invalid("Bad cell"))?;
            if !occupied.insert(n.parse::<usize>().map_err(|_| invalid("Bad index"))?)
                || !matches!(
                    kind,
                    "c_triggerControlTypeLabel"
                        | "c_triggerControlTypeImage"
                        | "c_triggerControlTypeSlider"
                        | "c_triggerControlTypePulldown"
                        | "c_triggerControlTypeListBox"
                        | "c_triggerControlTypeButton"
                )
            {
                return Err(invalid("Duplicate or unknown cell"));
            }
            body.push_str(&format!("if(index=={n}){{return {kind};}}"));
        }
        body.push_str("return -1;}");
        once(words, &body)?;
        let k = format!(r#"k="{key}"+"_"+IntToString(i0);"#);
        for (phase, stage) in functions[..3].iter().enumerate() {
            let fail = if phase == 0 {
                "return;"
            } else {
                "return false;"
            };
            once(&stages[stage],&format!("{k} if(!UMSF50_PersistentChild(k,{path},{parent},{selector}(i0),{phase})){{{fail}}}"))?;
        }
        once(
            &stages[functions[2]],
            &format!("{k} UMSX_CheckStock47(k,{path});"),
        )?;
        once(&stages[functions[3]],&format!("{k} if(!UMSF48_LiveOwner(k,{path},{parent},false)){{return;}} if({path}>0){{UMSX_Control(k,{path},false);}}"))?;
    }
    Ok(())
}

#[test]
fn occupancy_must_survive_packing_in_all_three_phases() {
    let path = "cells[i0]";
    let id = binding_key(path, "Control");
    let rows = vec![
        format!("PersistentChild50\tControl\t{path}\tmenu\t2=c_triggerControlTypeImage"),
        format!("Supported\tControl\t{path}\tPersistent startup slots under menu."),
    ];
    let key = format!(r#"k="{id}"+"_"+IntToString(i0);"#);
    let code = format!(
        r#"
        {}
        int UMSF50_Kind{id}(int index) {{if(index==2){{return c_triggerControlTypeImage;}}return -1;}}
        void UMS_AutoSave() {{
            {key} if(!UMSF50_PersistentChild(k,{path},menu,UMSF50_Kind{id}(i0),0)){{return;}}
        }}
        bool UMS_AutoCheckFields() {{
            {key} if(!UMSF50_PersistentChild(k,{path},menu,UMSF50_Kind{id}(i0),1)){{return false;}}
        }}
        bool UMSX_Prepare() {{
            {key} UMSX_CheckStock47(k,{path});
            {key} if(!UMSF50_PersistentChild(k,{path},menu,UMSF50_Kind{id}(i0),2)){{return false;}}
        }}
        void UMS_AutoPrepareFields() {{
            {key} if(!UMSF48_LiveOwner(k,{path},menu,false)){{return;}}
            if({path}>0){{UMSX_Control(k,{path},false);}}
        }}"#,
        packed_helper()
    );
    let check = |code: &str, rows: &[String]| verify(&stream(code).unwrap(), rows);
    check(&code, &rows).unwrap();
    assert!(check(&code, &rows[..1]).is_err());
    assert!(check(&code, &[]).is_err());
    for bad in [
        code.replace("index==2", "index==1"),
        code.replace("i0),1)", "i0),0)"),
        code.replacen(&key, "k=other;", 1),
        code.replace("k,cells[i0],menu,false", "k,cells[i0],other,false"),
        code.replace(
            "return UMSF49_SeatRecord",
            "return true; // UMSF49_SeatRecord",
        ),
        code.replace(
            "UMSX_CheckStock47(k,cells[i0])",
            "UMSX_CheckStock47(k,cells[0])",
        ),
    ] {
        assert!(check(&bad, &rows).is_err());
    }
}
