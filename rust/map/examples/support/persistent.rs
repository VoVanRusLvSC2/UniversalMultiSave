//! Verify the packed script separately from the emitter. An unused helper
//! or a guard on a different row cannot certify the bank being loaded.
use super::{invalid, io, phases::stream};
use std::collections::{BTreeMap, HashSet};
use ums_galaxy::keys::binding_key;

fn static_helper() -> String {
    include_str!("../../../../src/ums_scenario/galaxy/StaticChild50.galaxy").replace(
        "DataTableSetString(true,error,",
        "DataTableSetString(true,UMSX_TableKey(error),",
    )
}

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
    let mut static_slots = BTreeMap::new();
    let mut static_verdicts = HashSet::new();
    let mut witnesses = BTreeMap::new();
    let mut anchors = BTreeMap::new();
    let mut supported = HashSet::new();
    for row in rows {
        let cols = row.split('\t').collect::<Vec<_>>();
        match cols.as_slice() {
            ["StaticChild50", "Control", path, parent, kind, width, height] => {
                if parent.is_empty()
                    || static_slots
                        .insert(*path, (*kind, *width, *height))
                        .is_some()
                {
                    return Err(invalid("Duplicate or unowned static child"));
                }
            }
            ["Supported", "Control", path, reason]
                if reason.starts_with("Permanent startup child.") =>
            {
                if !static_verdicts.insert(*path) {
                    return Err(invalid("Duplicate static verdict"));
                }
            }
            ["PersistentAnchor51", "Control", path, target, delta] => {
                let delta = delta
                    .parse::<usize>()
                    .map_err(|_| invalid("Invalid anchor offset"))?;
                if !target.contains("[i0]")
                    || target == path
                    || anchors.insert(*path, (*target, delta)).is_some()
                {
                    return Err(invalid("Invalid or duplicate persistent anchor"));
                }
            }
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
    if static_slots.len() != static_verdicts.len()
        || static_slots.keys().any(|k| !static_verdicts.contains(k))
    {
        return Err(invalid("Unpaired static child verdict"));
    }
    if witnesses.is_empty() && words.contains(&"UMSF50_PersistentChild") {
        return Err(invalid("Unreported persistent child"));
    }
    if static_slots.is_empty() && words.contains(&"UMSF50_StaticChild") {
        return Err(invalid("Unreported static child"));
    }
    if anchors.keys().any(|k| !witnesses.contains_key(k))
        || words.iter().filter(|w| **w == "UMSF51_Anchor").count()
            != 2 * anchors.len() + usize::from(!anchors.is_empty())
    {
        return Err(invalid("Unpaired persistent anchor"));
    }
    if !anchors.is_empty() {
        once(
            words,
            include_str!("../../../../src/ums_scenario/galaxy/PersistentAnchor51.galaxy"),
        )?;
    }
    if witnesses.is_empty() && static_slots.is_empty() {
        return Ok(());
    }
    if !witnesses.is_empty() {
        once(words, &packed_helper())?;
    }
    if !static_slots.is_empty() {
        once(words, &static_helper())?;
    }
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
    for (path, (kind, width, height)) in static_slots {
        // Look inside the real phase bodies. The same calls in a helper or
        // in a different phase would not validate a snapshot before restore.
        let key = binding_key(path, "Control");
        let suffix = if path.contains("[i0]") {
            r#"+"_"+IntToString(i0)"#
        } else {
            ""
        };
        let key_line = format!(r#"k="{key}"{suffix};"#);
        for (phase, stage) in functions[..3].iter().enumerate() {
            let fail = if phase == 0 {
                "return;"
            } else {
                "return false;"
            };
            let call = format!(
                "if (!UMSF50_StaticChild(k,{path},{kind},{width},{height},{phase})) {{{fail}}}"
            );
            once(&stages[stage], &call)?;
            if phase != 0 {
                once(&stages[stage], &format!("{key_line} {call}"))?;
            }
        }
        once(
            &stages[functions[3]],
            &format!("if (!UMSF50_Existing(k,{path},true,2)) {{ return; }}"),
        )?;
        once(
            &stages[functions[3]],
            &format!("UMSX_Control(k,{path},false);"),
        )?;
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
        if let Some((target, delta)) = anchors.get(path) {
            let base = binding_key(target, "Control");
            let dest = target.replace("[i0]", &format!("[i0+{delta}]"));
            for phase in [1, 2] {
                once(
                    &stages[functions[phase]],
                    &format!(
                        r#"{k} if ({selector}(i0)>=0) {{ if (!UMSF51_Anchor(k,{path},{dest},"{base}"+"_"+IntToString(i0+{delta}),{phase})) {{ return false; }} }}"#
                    ),
                )?;
            }
        }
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
    let mut anchored = rows.clone();
    anchored.push(format!(
        "PersistentAnchor51\tControl\t{path}\tbuttons[i0]\t2"
    ));
    let target = binding_key("buttons[i0]", "Control");
    let mut linked = include_str!("../../../../src/ums_scenario/galaxy/PersistentAnchor51.galaxy")
        .to_owned()
        + &code;
    for (phase, stage) in [(1, "UMS_AutoCheckFields"), (2, "UMSX_Prepare")] {
        let prefix = format!("bool {stage}() {{");
        linked=linked.replace(&prefix,&format!(r#"{prefix}
          {key} if(UMSF50_Kind{id}(i0)>=0) {{ if(!UMSF51_Anchor(k,{path},buttons[i0+2],"{target}"+"_"+IntToString(i0+2),{phase})) {{ return false; }} }}"#));
    }
    check(&linked, &anchored).unwrap();
    assert!(check(&linked, &rows).is_err());
    assert!(check(
        &linked.replacen("buttons[i0+2]", "buttons[i0+1]", 1),
        &anchored
    )
    .is_err());
    assert!(check(
        &linked.replace("DialogControlGetRelativeControl", "other"),
        &anchored
    )
    .is_err());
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

#[test]
fn shared_parent_requires_capture_preflight_restore_and_readback() {
    let path = "cells[i0]";
    let id = binding_key(path, "Control");
    let rows = [
        format!("StaticChild50\tControl\t{path}\tw\tc_triggerControlTypeButton\t42\t60"),
        format!("Supported\tControl\t{path}\tPermanent startup child. Verified"),
    ];
    let key = format!(r#"k="{id}"+"_"+IntToString(i0);"#);
    let code = format!(
        r#"{}
        void UMS_AutoSave() {{
            {key} if(!UMSF50_StaticChild(k,{path},c_triggerControlTypeButton,42,60,0)){{return;}}
        }}
        bool UMS_AutoCheckFields() {{
            {key} if(!UMSF50_StaticChild(k,{path},c_triggerControlTypeButton,42,60,1)){{return false;}}
        }}
        bool UMSX_Prepare() {{
            {key} if(!UMSF50_StaticChild(k,{path},c_triggerControlTypeButton,42,60,2)){{return false;}}
        }}
        void UMS_AutoPrepareFields() {{
            {key} if(!UMSF50_Existing(k,{path},true,2)){{return;}}
            if({path}>0){{UMSX_Control(k,{path},false);}}
        }}"#,
        static_helper()
    );
    let check = |code: &str, rows: &[String]| verify(&stream(code).unwrap(), rows);
    check(&code, &rows).unwrap();
    assert!(check(&code, &rows[..1]).is_err());
    assert!(check(&code, &rows[1..]).is_err());
    for bad in [
        code.replace("42,60,0", "44,60,0"),
        code.replace("60,1)", "60,0)"),
        code.replace("60,2)", "60,1)"),
        code.replace(&key, "k=other;"),
        code.replace("k,cells[i0],false", "k,cells[0],false"),
        code.replace("DialogGetWidth", "DialogGetHeight"),
    ] {
        assert!(check(&bad, &rows).is_err());
    }
}
