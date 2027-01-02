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

// A matching selector alone cannot vouch for a window missing from the
// checkpoint. Join each literal parent to its own independently audited row.
fn permanent_parent(rows: &[String], expr: &str) -> bool {
    let (path, proof) = if let Some((base, index)) = expr.split_once('[') {
        let Some(n) = index
            .strip_suffix(']')
            .and_then(|n| n.parse::<usize>().ok())
        else {
            return false;
        };
        (format!("{base}[i0]"), Some(format!("(i0=={n})")))
    } else {
        (expr.to_owned(), None)
    };
    let unique = |tag: &str, needle: Option<&str>| {
        let prefix = format!("{tag}\tDialog\t{path}\t");
        let mut hits = rows.iter().filter_map(|s| s.strip_prefix(&prefix));
        hits.next()
            .is_some_and(|s| needle.is_none_or(|n| s.contains(n)))
            && hits.next().is_none()
    };
    unique("Supported", None)
        && if let Some(occupied) = proof {
            unique("StartupPresence50", Some(&occupied))
        } else {
            unique("FixedWindow49", None) || unique("StartupPresence50", Some("true"))
        }
}

pub(super) fn verify(words: &[&str], rows: &[String]) -> io::Result<()> {
    let mut grids = BTreeMap::new();
    let mut grid_verdicts = BTreeMap::new();
    let mut panels = BTreeMap::new();
    let mut panel_verdicts = BTreeMap::new();
    let mut static_slots = BTreeMap::new();
    let mut static_verdicts = HashSet::new();
    let mut indexed = BTreeMap::new();
    let mut witnesses = BTreeMap::new();
    let mut anchors = BTreeMap::new();
    let mut supported = HashSet::new();
    for row in rows {
        let cols = row.split('\t').collect::<Vec<_>>();
        match cols.as_slice() {
            ["StartupCell52", "Control", path, root, panel, kind, occupied, sizes, construction] => {
                if grids
                    .insert(
                        *path,
                        (*root, *panel, *kind, *occupied, *sizes, *construction),
                    )
                    .is_some()
                {
                    return Err(invalid("Duplicate startup grid member"));
                }
            }
            ["Supported", "Control", path, reason]
                if reason.starts_with("Persistent startup grid under ") =>
            {
                if grid_verdicts.insert(*path, *reason).is_some() {
                    return Err(invalid("Duplicate startup grid verdict"));
                }
            }
            ["StartupPanel51", "Control", path, parent, root] => {
                let (base, slot) = parent
                    .split_once('[')
                    .ok_or_else(|| invalid("Missing startup panel cell"))?;
                let cell = slot
                    .strip_suffix(']')
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or_else(|| invalid("Invalid startup panel cell"))?;
                let presence = format!("StartupPresence50\tDialog\t{root}\t");
                let occupied = format!("(i0=={cell})");
                if path.contains('[')
                    || *root != format!("{base}[i0]")
                    || rows
                        .iter()
                        .filter(|s| {
                            s.strip_prefix(&presence)
                                .is_some_and(|v| v.contains(&occupied))
                        })
                        .count()
                        != 1
                    || [
                        format!("StartupRoot50\tDialog\t{root}"),
                        format!("LiveOwnerCheck\tControl\t{path}\t{parent}"),
                        format!("StockPosition\tControl\t{path}"),
                    ]
                    .iter()
                    .any(|key| rows.iter().filter(|r| *r == key).count() != 1)
                    || panels.insert(*path, *parent).is_some()
                {
                    return Err(invalid("Invalid startup panel dependencies"));
                }
            }
            ["Supported", "Control", path, reason]
                if reason.starts_with("Startup panel under ") =>
            {
                if panel_verdicts.insert(*path, *reason).is_some() {
                    return Err(invalid("Duplicate startup panel approval"));
                }
            }
            ["StaticChild50", "Control", path, parent, kind, width, height] => {
                if parent.is_empty()
                    || static_slots
                        .insert(*path, (*parent, *kind, *width, *height))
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
            ["IndexedOwner55", "Control", path, selector, routes] => {
                if indexed.insert(*path, (*selector, *routes)).is_some() {
                    return Err(invalid("Duplicate indexed owner"));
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
    if panels.len() != panel_verdicts.len()
        || panels.iter().any(|(path, parent)| {
            !panel_verdicts
                .get(path)
                .is_some_and(|r| r.starts_with(&format!("Startup panel under {parent}. ")))
        })
    {
        return Err(invalid("Unpaired startup panel verdict"));
    }
    if !panels.is_empty() {
        let template = include_str!("../../../../src/ums_scenario/galaxy/NativePanel50.galaxy")
            .replace(
                "DataTableSetString(true,error,",
                "DataTableSetString(true,UMSX_TableKey(error),",
            );
        once(words, &template)?;
    }
    if grid_verdicts.len() != grids.len()
        || words.iter().filter(|w| **w == "UMSF52_StartupCell").count()
            != 3 * grids.len() + usize::from(!grids.is_empty())
    {
        return Err(invalid("Unpaired startup grid evidence"));
    }
    if !grids.is_empty() {
        once(
            words,
            &include_str!("../../../../src/ums_scenario/galaxy/StartupCell52.galaxy").replace(
                "DataTableSetString(true,error,",
                "DataTableSetString(true,UMSX_TableKey(error),",
            ),
        )?;
        once(
            words,
            include_str!("../../../../src/ums_scenario/galaxy/RegisteredList50.galaxy"),
        )?;
    }
    if witnesses.is_empty() && static_slots.is_empty() && panels.is_empty() && grids.is_empty() {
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
                    Some("i1") => "i1",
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
    for (&path, &(root, panel, kind, occupied, sizes, construction)) in &grids {
        if !grid_verdicts
            .get(path)
            .is_some_and(|s| s.starts_with(&format!("Persistent startup grid under {root}. ")))
            || !rows.contains(&format!("StartupPresence50\tDialog\t{root}\ttrue"))
            || !rows.contains(&format!("StockPosition\tControl\t{path}"))
            || !matches!(
                kind,
                "c_triggerControlTypePanel"
                    | "c_triggerControlTypeListBox"
                    | "c_triggerControlTypeLabel"
                    | "c_triggerControlTypeImage"
            )
            || !construction.starts_with("UMSX_DialogControlCreate")
            || !construction.ends_with("=DialogControlLastCreated();")
        {
            return Err(invalid("Missing startup grid dependency"));
        }
        let nested = panel != "0";
        if nested {
            let (field, _) = panel
                .split_once('[')
                .ok_or_else(|| invalid("Invalid startup grid panel"))?;
            if !grids
                .get(format!("{field}[i0]").as_str())
                .is_some_and(|c| c.0 == root && c.1 == "0" && c.2 == "c_triggerControlTypePanel")
            {
                return Err(invalid("Missing startup grid panel"));
            }
        }
        once(words, construction)?;
        let mut opening = String::new();
        let mut closing = String::new();
        let mut key = format!(r#"k="{}""#, binding_key(path, "Control"));
        for (i, size) in sizes.split(',').enumerate() {
            let width = size
                .parse::<usize>()
                .map_err(|_| invalid("Bad startup grid width"))?;
            if i >= 2 || width == 0 || !path.contains(&format!("[i{i}]")) {
                return Err(invalid("Bad startup grid axis"));
            }
            opening += &format!("i{i}=0;while(i{i}<{width}){{");
            closing = format!("i{i}+=1;}}{closing}");
            key += &format!(r#"+"_"+IntToString(i{i})"#);
        }
        let block = |code: &str| format!("{opening}{key};{code}{closing}");
        let cell = |n| {
            format!("UMSF52_StartupCell(k,{path},{root},{panel},{nested},{kind},({occupied}),{n})")
        };
        once(&stages[functions[0]],&block(&format!("if(!{}){{return;}}if(!UMSF50_Existing(k,{path},true,0)){{return;}}if({path}>0){{UMSX_StockPosition47({path});}}if({path}>0){{UMSX_Control(k,{path},true);}}",cell(0))))?;
        for phase in [1, 2] {
            once(
                &stages[functions[phase]],
                &block(&format!("if(!{}){{return false;}}", cell(phase))),
            )?;
        }
        once(
            &stages[functions[1]],
            &block(&format!(
                "if(!UMSF50_Existing(k,{path},true,1)){{return false;}}"
            )),
        )?;
        once(
            &stages[functions[2]],
            &block(&format!("UMSX_CheckStock47(k,{path});")),
        )?;
        once(&stages[functions[3]],&block(&format!("if(!UMSF50_Existing(k,{path},true,2)){{return;}}if({path}>0){{UMSX_Control(k,{path},false);}}")))?;
    }
    for (path, parent) in panels {
        let key = binding_key(path, "Control");
        let probe = format!(r#"UMSF50_NativePanel("{key}",{path},"","#);
        once(
            &stages[functions[0]],
            &format!(
                r#"k="{key}"; if(!UMSF48_LiveOwner(k,{path},{parent},true)){{return;}} if(!{probe}0)){{return;}} if({path}>0){{UMSX_StockPosition47({path});}} if({path}>0){{UMSX_Control(k,{path},true);}}"#
            ),
        )?;
        for phase in [1, 2] {
            once(
                &stages[functions[phase]],
                &format!("if(!{probe}{phase})){{return false;}}"),
            )?;
        }
        once(
            &stages[functions[2]],
            &format!(r#"k="{key}"; UMSX_CheckStock47(k,{path});"#),
        )?;
        once(
            &stages[functions[3]],
            &format!(
                r#"k="{key}"; if(!UMSF48_LiveOwner(k,{path},{parent},false)){{return;}} if({path}>0){{UMSX_Control(k,{path},false);}}"#
            ),
        )?;
    }
    for (path, (parent, kind, width, height)) in static_slots {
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
            let mut call = format!(
                "if (!UMSF50_StaticChild(k,{path},{kind},{width},{height},{phase})) {{{fail}}}"
            );
            if kind == "c_triggerControlTypeImage" {
                let key = if phase == 2 {
                    "UMS.VerifyError"
                } else {
                    "UMS.Block"
                };
                call += &format!(
                    r#" if(DialogControlGetDialog({path})!={parent}){{DataTableSetString(true,"{key}","Wrong image parent "+k);{fail}}}"#
                );
            }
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
    if indexed.keys().any(|k| !witnesses.contains_key(k)) {
        return Err(invalid("Orphan indexed parent"));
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
                        | "c_triggerControlTypeUnitModel"
                        | "c_triggerControlTypeSlider"
                        | "c_triggerControlTypeCheckBox"
                        | "c_triggerControlTypeEditBox"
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
        if let Some((name, routes)) = indexed.remove(path) {
            if name != format!("UMSF55_Owner{key}")
                || parent != format!("{name}(i0)")
                || !path.ends_with("[i0]")
            {
                return Err(invalid("Wrong indexed owner selector"));
            }
            let mut cells = HashSet::new();
            let mut parents = HashSet::new();
            let mut function = format!("int {name}(int index) {{");
            for route in routes.split(',') {
                let (idx, expr) = route
                    .split_once('=')
                    .ok_or_else(|| invalid("Invalid parent route"))?;
                if !cells.insert(
                    idx.parse::<usize>()
                        .map_err(|_| invalid("Bad parent slot"))?,
                ) || expr.is_empty()
                {
                    return Err(invalid("Duplicate or empty parent route"));
                }
                if !permanent_parent(rows, expr) {
                    return Err(invalid("Unproven indexed parent"));
                }
                parents.insert(expr);
                function.push_str(&format!("if(index=={idx}){{return {expr};}}"));
            }
            if cells != occupied || parents.len() < 2 {
                return Err(invalid("Wrong parent roster"));
            }
            function.push_str("return c_invalidDialogId;}");
            once(words, &function)?;
        } else if parent.starts_with("UMSF55_Owner") && parent.ends_with("(i0)") {
            return Err(invalid("Missing indexed owner proof"));
        }
        let (k, index) = if path.ends_with("[i0]") {
            (format!(r#"k="{key}"+"_"+IntToString(i0);"#), "i0")
        } else if !path.contains('[')
            && occupied == HashSet::from([0])
            && !anchors.contains_key(path)
        {
            (format!(r#"k="{key}";"#), "0")
        } else {
            return Err(invalid("Invalid startup control axes"));
        };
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
            once(&stages[stage],&format!("{k} if(!UMSF50_PersistentChild(k,{path},{parent},{selector}({index}),{phase})){{{fail}}}"))?;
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
    let selector = format!("UMSF55_Owner{id}");
    let paired = format!(
        "int {selector}(int index) {{if(index==1){{return frame;}}if(index==2){{return hud[3];}}return c_invalidDialogId;}}\n{}",
        code.replace(",menu,", &format!(",{selector}(i0),"))
            .replace("if(index==2)", "if(index==1){return c_triggerControlTypeButton;}if(index==2)")
            .replace("c_triggerControlTypeImage;", "c_triggerControlTypeButton;")
    );
    let pair_rows=vec![
        format!("PersistentChild50\tControl\t{path}\t{selector}(i0)\t1=c_triggerControlTypeButton,2=c_triggerControlTypeButton"),
        format!("Supported\tControl\t{path}\tPersistent startup slots under {selector}(i0)."),
        "Supported\tDialog\tframe\tFixed window".into(),
        "FixedWindow49\tDialog\tframe\tSpawn".into(),
        "Supported\tDialog\thud[i0]\tFixed row".into(),
        "StartupPresence50\tDialog\thud[i0]\t((i0==3))".into(),
        format!("IndexedOwner55\tControl\t{path}\t{selector}\t1=frame,2=hud[3]"),
    ];
    check(&paired, &pair_rows).unwrap();
    for index in 0..pair_rows.len() {
        let mut changed = pair_rows.clone();
        changed.remove(index);
        assert!(check(&paired, &changed).is_err(), "missing row {index}");
    }
    assert!(check(
        &paired.replace("return frame;", "return hud[3];"),
        &pair_rows
    )
    .is_err());
    let wrong = pair_rows
        .iter()
        .map(|r| r.replace("hud[3]", "hud[2]"))
        .collect::<Vec<_>>();
    assert!(check(&paired.replace("hud[3]", "hud[2]"), &wrong).is_err());
    // Scalar controls have one occupied cell but no axis in their bank key.
    let scalar = "ui.search";
    let key_id = binding_key(scalar, "Control");
    let plain = code
        .replace(&key, &format!(r#"k="{key_id}";"#))
        .replace(&format!("UMSF50_Kind{id}"), &format!("UMSF50_Kind{key_id}"))
        .replace(path, scalar)
        .replace("index==2", "index==0")
        .replace("c_triggerControlTypeImage;", "c_triggerControlTypeEditBox;")
        .replace("(i0)", "(0)");
    let scalar_rows = vec![
        format!("PersistentChild50\tControl\t{scalar}\tmenu\t0=c_triggerControlTypeEditBox"),
        format!("Supported\tControl\t{scalar}\tPersistent startup slots under menu."),
    ];
    check(&plain, &scalar_rows).unwrap();
    for changed in [
        plain.replace("UMSF49_SharedEdit", "NoEdit"),
        plain.replace("index==0", "index==1"),
        plain.replace(
            &format!("UMSF50_Kind{key_id}(0)"),
            &format!("UMSF50_Kind{key_id}(i0)"),
        ),
        plain.replace("ui.search,menu,false", "ui.search,other,false"),
    ] {
        assert!(check(&changed, &scalar_rows).is_err());
    }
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

#[test]
fn named_image_rechecks_the_real_parent_in_every_phase() {
    let path = "shade";
    let key = binding_key(path, "Control");
    let rows = [
        format!("StaticChild50\tControl\t{path}\tpanel\tc_triggerControlTypeImage\t42\t60"),
        format!("Supported\tControl\t{path}\tPermanent startup child. Verified"),
    ];
    let stage = |phase| {
        let fail = if phase == 0 {
            "return;"
        } else {
            "return false;"
        };
        let error = if phase == 2 {
            "UMS.VerifyError"
        } else {
            "UMS.Block"
        };
        format!(
            r#"k="{key}"; if(!UMSF50_StaticChild(k,shade,c_triggerControlTypeImage,42,60,{phase})){{{fail}}}
            if(DialogControlGetDialog(shade)!=panel){{DataTableSetString(true,"{error}","Wrong image parent "+k);{fail}}}"#
        )
    };
    let code = format!(
        r#"{}
        void UMS_AutoSave() {{ {} }}
        bool UMS_AutoCheckFields() {{ {} }}
        bool UMSX_Prepare() {{ {} }}
        void UMS_AutoPrepareFields() {{
            k="{key}"; if(!UMSF50_Existing(k,shade,true,2)){{return;}}
            if(shade>0){{UMSX_Control(k,shade,false);}}
        }}"#,
        static_helper(),
        stage(0),
        stage(1),
        stage(2)
    );
    let check = |code: &str| verify(&stream(code).unwrap(), &rows);
    check(&code).unwrap();
    for phase in 0..3 {
        let bad = code.replace(&stage(phase), &stage(phase).replace("!=panel", "!=other"));
        assert!(check(&bad).is_err());
    }
}

#[test]
fn startup_panel_requires_its_literal_owner_and_all_guards() {
    let key = binding_key("ui.panel", "Control");
    let rows = [
        "StartupPanel51\tControl\tui.panel\thost[2]\thost[i0]",
        "Supported\tControl\tui.panel\tStartup panel under host[2]. Verified",
        "StartupRoot50\tDialog\thost[i0]",
        "StartupPresence50\tDialog\thost[i0]\t((i0==2))",
        "LiveOwnerCheck\tControl\tui.panel\thost[2]",
        "StockPosition\tControl\tui.panel",
    ]
    .map(str::to_owned);
    let helper = include_str!("../../../../src/ums_scenario/galaxy/NativePanel50.galaxy").replace(
        "DataTableSetString(true,error,",
        "DataTableSetString(true,UMSX_TableKey(error),",
    );
    let script = format!(
        r#"{helper}
        void UMS_AutoSave(){{
            k="{key}"; if(!UMSF48_LiveOwner(k,ui.panel,host[2],true)){{return;}}
            if(!UMSF50_NativePanel("{key}",ui.panel,"",0)){{return;}}
            if(ui.panel>0){{UMSX_StockPosition47(ui.panel);}}
            if(ui.panel>0){{UMSX_Control(k,ui.panel,true);}}
        }}
        bool UMS_AutoCheckFields(){{if(!UMSF50_NativePanel("{key}",ui.panel,"",1)){{return false;}}}}
        bool UMSX_Prepare(){{
            if(!UMSF50_NativePanel("{key}",ui.panel,"",2)){{return false;}}
            k="{key}"; UMSX_CheckStock47(k,ui.panel);
        }}
        void UMS_AutoPrepareFields(){{
            k="{key}"; if(!UMSF48_LiveOwner(k,ui.panel,host[2],false)){{return;}}
            if(ui.panel>0){{UMSX_Control(k,ui.panel,false);}}
        }}"#
    );
    let check = |script: &str, rows: &[String]| verify(&stream(script).unwrap(), rows);
    check(&script, &rows).unwrap();
    for i in 0..rows.len() {
        let mut bad = rows.to_vec();
        bad.remove(i);
        assert!(check(&script, &bad).is_err());
    }
    for altered in [
        script.replace("host[2],true", "host[1],true"),
        script.replace("host[2],false", "host[1],false"),
        script.replace("UMSX_CheckStock47", "Skip"),
        script.replace("UMSF50_SizedControl", "Skip"),
        script.replace("ui.panel,\"\",1", "ui.panel,\"\",2"),
    ] {
        assert!(check(&altered, &rows).is_err());
    }
}
#[test]
fn startup_grid_requires_boundaries_and_original_publication() {
    let path = "sheet.cells[i0][i1]";
    let id = binding_key(path, "Control");
    let kind = "c_triggerControlTypeImage";
    let occupied = "i0>=1 && i0<=3 && i1>=2 && i1<=5";
    let construction=format!("UMSX_DialogControlCreate(sheet.host,{kind});sheet.cells[col][row]=DialogControlLastCreated();");
    let rows=[
        format!("StartupCell52\tControl\t{path}\tsheet.host\t0\t{kind}\t{occupied}\t4,8\t{construction}"),
        format!("Supported\tControl\t{path}\tPersistent startup grid under sheet.host. Checked"),
        format!("StockPosition\tControl\t{path}"),
        "StartupPresence50\tDialog\tsheet.host\ttrue".to_owned()
    ];
    let helper = include_str!("../../../../src/ums_scenario/galaxy/StartupCell52.galaxy").replace(
        "DataTableSetString(true,error,",
        "DataTableSetString(true,UMSX_TableKey(error),",
    );
    let list = include_str!("../../../../src/ums_scenario/galaxy/RegisteredList50.galaxy");
    let block = |s: &str| {
        format!(
            r#"i0=0;while(i0<4){{i1=0;while(i1<8){{k="{id}"+"_"+IntToString(i0)+"_"+IntToString(i1);{s}i1+=1;}}i0+=1;}}"#
        )
    };
    let cell = format!("UMSF52_StartupCell(k,{path},sheet.host,0,false,{kind},({occupied}),");
    let save=block(&format!("if(!{cell}0)){{return;}}if(!UMSF50_Existing(k,{path},true,0)){{return;}}if({path}>0){{UMSX_StockPosition47({path});}}if({path}>0){{UMSX_Control(k,{path},true);}}"));
    let pre = block(&format!(
        "if(!UMSF50_Existing(k,{path},true,1)){{return false;}}"
    )) + &block(&format!("if(!{cell}1)){{return false;}}"));
    let post = block(&format!("UMSX_CheckStock47(k,{path});"))
        + &block(&format!("if(!{cell}2)){{return false;}}"));
    let apply=block(&format!("if(!UMSF50_Existing(k,{path},true,2)){{return;}}if({path}>0){{UMSX_Control(k,{path},false);}}"));
    let script = format!(
        r#"{helper}
        {list}
        void Create(){{{construction}}}
        void UMS_AutoSave(){{{save}}}
        bool UMS_AutoCheckFields(){{{pre}}}
        bool UMSX_Prepare(){{{post}}}
        void UMS_AutoPrepareFields(){{{apply}}}"#
    );
    let check = |s: &str| verify(&stream(s).unwrap(), &rows);
    check(&script).unwrap();
    for bad in [
        script.replace("cells[col][row]", "cells[row][col]"),
        script.replace("i1<8", "i1<7"),
        script.replace("i1<=5", "i1<=6"),
        script.replace("UMSX_CheckStock47", "Skip"),
        script.replace("sheet.host,0,false", "sheet.other,0,false"),
        script.replace("UMSX_Control", "Skip"),
    ] {
        assert!(check(&bad).is_err());
    }
}
