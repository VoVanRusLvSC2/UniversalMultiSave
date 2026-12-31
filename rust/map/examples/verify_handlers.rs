//! Compare a native handler artifact with the dispatch table delivered in
//! an independently packed map. No map names or installed client required.
use serde_json::Value;
use std::{env, fs, io, path::PathBuf};
use ums_galaxy::frames::parking;
fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn handler_body<'a>(words: &'a [&'a str], open: &[&str]) -> io::Result<&'a [&'a str]> {
    let mut defs = words
        .windows(open.len())
        .enumerate()
        .filter(|(_, s)| *s == open);
    let Some((i, _)) = defs.next() else {
        return Ok(&[]);
    };
    if defs.next().is_some() {
        return Err(invalid("Duplicate handler phase"));
    }
    let body = &words[i + open.len()..];
    let mut depth = 1;
    for (offset, t) in body.iter().enumerate() {
        match *t {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Ok(&body[..offset]);
        }
    }
    Err(invalid("Unterminated handler phase"))
}

use phases::stream;
#[path = "support/active.rs"]
mod active;
#[path = "support/camera.rs"]
mod camera;
#[path = "support/captions.rs"]
mod captions;
#[path = "support/dialogs.rs"]
mod dialogs;
#[path = "support/layouts.rs"]
mod layouts;
#[path = "support/library.rs"]
mod library;
#[path = "support/ordered.rs"]
mod ordered;
#[path = "support/persistent.rs"]
mod persistent;
#[path = "support/player_rows.rs"]
mod player_rows;
#[path = "support/roster.rs"]
mod roster;

/// Compare full helper bodies. Whitespace and comments can change when a
/// script is packed, but branch order, literals and call targets must agree.
fn check_witnesses(native: &str, packed: &str) -> io::Result<()> {
    fn calls(text: &str) -> io::Result<Vec<Vec<&str>>> {
        let words = stream(text)?;
        let mut out = vec![];
        for (i, w) in words.iter().enumerate() {
            if w.starts_with("UMSF50_RecordRect") {
                let tail = &words[i..];
                let end = tail
                    .iter()
                    .position(|v| *v == ";")
                    .ok_or_else(|| invalid("Unterminated region witness"))?;
                out.push(words[i.saturating_sub(2)..=i + end].to_vec());
            }
        }
        Ok(out)
    }
    let expected = calls(packed)?;
    if expected.is_empty() || calls(native)? != expected {
        return Err(invalid(
            "Region witness declarations or constructors differ",
        ));
    }
    Ok(())
}

#[test]
fn witness_must_match_constructor_and_owner() {
    let src =
        "region UMSF50_RecordRectA(region area); a = UMSF50_RecordRectA(RegionRect(1,2,3,4));";
    check_witnesses(src, src).unwrap();
    assert!(check_witnesses(&src.replace("a =", "b ="), src).is_err());
    assert!(check_witnesses(&src.replace("1,2", "2,1"), src).is_err());
}

fn check_replay(regions: &Value, reference: &str) -> io::Result<usize> {
    let count = |key: &str| {
        regions[key]
            .as_array()
            .map(Vec::len)
            .ok_or_else(|| invalid(format!("Missing region inventory {key}")))
    };
    let expected = count("dispatch")?
        + count("circles")?
        + count("local")?
        + count("observedUnions")?
        + count("eventBatches")?;
    let helpers = regions["replay"]["helpers"]
        .as_array()
        .ok_or_else(|| invalid("Missing region replay plan"))?;
    if helpers.len() != expected {
        return Err(invalid(format!(
            "Expected {expected} region helpers, found {}",
            helpers.len()
        )));
    }
    if expected == 0 {
        return Ok(0);
    }
    let actual = stream(reference)?;
    for (index, helper) in helpers.iter().enumerate() {
        let body = stream(
            helper
                .as_str()
                .ok_or_else(|| invalid("Malformed region helper"))?,
        )?;
        if body.is_empty()
            || actual
                .windows(body.len())
                .filter(|w| *w == body.as_slice())
                .count()
                != 1
        {
            return Err(invalid(format!(
                "Missing, changed or duplicated region helper {} ({:?})",
                index + 1,
                &body[..body.len().min(4)]
            )));
        }
    }
    Ok(expected)
}

/// Index the actual key writes once per phase. A whole-map substring check
/// would accept an instruction moved from save to restore or left in a comment.
#[cfg(test)]
fn transfers(plan: &Value, reference: &str) -> io::Result<()> {
    verify_phases(&[plan], &[], None, None, reference)
}

#[path = "support/phases.rs"]
mod phases;
#[cfg(test)]
use phases::verify_phases;

fn check_listeners(data: &Value) -> io::Result<usize> {
    use ums_galaxy::events::rewind::{placed, Facts, Listener};
    let units: Vec<i32> = serde_json::from_value(data["references"]["units"].clone())?;
    let presentation = &data["presentation"];
    let facts: Facts = serde_json::from_value(presentation["originalEvents"].clone())?;
    let saved: Vec<Listener> = serde_json::from_value(presentation["placedListeners"].clone())?;
    let verified = units.iter().map(i32::to_string).collect();
    if placed(&facts, &verified) != saved {
        return Err(invalid(
            "Placed listener inventory differs from original event order or ownership",
        ));
    }
    Ok(saved.len())
}

#[test]
fn rejects_stale_and_duplicate_listeners() {
    let row = serde_json::json!(["UnitDied", "watch", "7", "", false]);
    let mut data = serde_json::json!({"references":{"units":[7]},
        "presentation":{"originalEvents":[[],[],["7"],[row]],"placedListeners":[row]}});
    assert_eq!(check_listeners(&data).unwrap(), 1);
    data["presentation"]["placedListeners"] = serde_json::json!([row, row]);
    assert!(check_listeners(&data).is_err());
    data["presentation"]["placedListeners"] = serde_json::json!([row]);
    data["presentation"]["originalEvents"][1] = serde_json::json!(["watch"]);
    assert!(check_listeners(&data).is_err());
}

// Bind the writer to its destination as well as its bank key. Comparing
// only the number of handoffs cannot detect a stale per-player index.
fn handoffs(code: &str) -> io::Result<Vec<String>> {
    if !code.contains("UMSF48_Handoff") {
        return Ok(vec![]);
    }
    let words = stream(code.trim_start_matches('\u{feff}'))?;
    let mut calls = vec![];
    for (i, pair) in words.windows(2).enumerate() {
        if pair != ["=", "UMSF48_Handoff"] {
            continue;
        }
        let start = words[..i]
            .iter()
            .rposition(|t| matches!(*t, ";" | "{" | "}"))
            .map_or(0, |p| p + 1);
        let end = words[i..]
            .iter()
            .position(|t| *t == ";")
            .ok_or_else(|| invalid("Incomplete control handoff"))?;
        calls.push(words[start..i + end].join(" "));
    }
    Ok(calls)
}
fn verify_handoffs(data: &Value, script: &str) -> io::Result<()> {
    let mut native = vec![];
    for key in ["source", "runtime"] {
        native.extend(handoffs(
            data[key]
                .as_str()
                .ok_or_else(|| invalid("Missing executable source"))?,
        )?);
    }
    let mut packed = handoffs(script)?;
    native.sort_unstable();
    packed.sort_unstable();
    if native != packed {
        return Err(invalid("Displaced control assignments differ"));
    }
    Ok(())
}
#[test]
fn displaced_control_indices_must_match_the_worker() {
    let code = "void F(){c[i]=UMSF48_Handoff(k,c[i],Last());}";
    let data = serde_json::json!({"source":"","runtime":code});
    verify_handoffs(&data, code).unwrap();
    assert!(verify_handoffs(&data, &code.replacen("c[i]", "c[j]", 1)).is_err());
    assert!(verify_handoffs(&data, &code.repeat(2)).is_err());
}

fn main() -> io::Result<()> {
    let mut args = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    let report = if args.len() == 4 { args.pop() } else { None };
    let [artifact, reference, adapter]: [PathBuf; 3] = args
        .try_into()
        .map_err(|_| invalid("Expected handlers.json packed.SC2Map adapter.exe [report.tsv]"))?;
    let data: Value = serde_json::from_slice(&fs::read(artifact)?)?;
    if data["stage"] != "expanded-handlers" {
        return Err(invalid("Expected an Expanded handler artifact"));
    }
    let listeners = check_listeners(&data)?;
    let actual = parking::inventory(
        data["runtime"]
            .as_str()
            .ok_or_else(|| invalid("Missing runtime"))?,
    )
    .map_err(invalid)?;
    let workers: Vec<(u32, String, usize)> = serde_json::from_value(data["workers"].clone())?;
    let mut ids = std::collections::BTreeSet::new();
    if actual.owners.len() != workers.len()
        || data["waitSites"] != actual.sites
        || workers
            .iter()
            .any(|(id, _, n)| !ids.insert(*id) || actual.owners.get(id).map(|p| p.1) != Some(*n))
    {
        return Err(invalid(
            "Worker inventory does not match the emitted module",
        ));
    }
    let stage = tempfile::tempdir()?;
    let folder = stage.path().join("reference.SC2Map");
    ums_map::archive::stage(&reference, &folder, &adapter)?;
    let script = fs::read_to_string(folder.join("MapScript.galaxy"))?;
    verify_handoffs(&data, &script)?;
    ums_map::sources::verify_ums_links(&folder)?;
    library::verify(&data, &script)?;
    dialogs::include_claims(&data, &folder)?;
    dialogs::verify(&data, script.trim_start_matches('\u{feff}'))?;
    let mut receipts = Vec::new();
    if let Some(path) = report {
        let rows = fs::read_to_string(path)?
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let words = stream(script.trim_start_matches('\u{feff}'))?;
        active::verify(script.trim_start_matches('\u{feff}'), &words, &rows)?;
        if rows.iter().any(|r| r.starts_with("DelayedClick49\t")) {
            ums_galaxy::transfer::registry::packed::clicks::check(&words, &rows)
                .map_err(invalid)?;
        }
        camera::verify(&data, &words, &rows)?;
        captions::verify(&words, &rows)?;
        layouts::verify(&words, &rows)?;
        roster::verify(&words, &rows)?;
        ums_galaxy::transfer::registry::packed::speed::verify(&words, &rows).map_err(invalid)?;
        persistent::verify(&words, &rows)?;
        library::grid_handlers(&data, &words, &rows)?;
        ordered::verify(&words, &rows)?;
        player_rows::verify(&words, &rows)?;
        ordered::handoff(&words, &rows)?;
        ums_galaxy::transfer::registry::packed::builders::verify_linked(&words, &rows)
            .map_err(invalid)?;
        let root = folder.canonicalize()?;
        let mut includes = Vec::new();
        if rows.iter().any(|r| {
            r.starts_with("VisionOwned50\t")
                || r.starts_with("VisionRetired50\t")
                || r.starts_with("PlacementField51\t")
                || r.starts_with("TintField52\t")
                || r.starts_with("AnimationField56\t")
                || r.starts_with(ums_galaxy::transfer::cleanup::TAG)
                || r.starts_with(ums_galaxy::transfer::films::TAG)
                || r.starts_with(ums_galaxy::transfer::voices::TAG)
                || r.starts_with("TableShell51\t")
        }) {
            for entry in data["includes"]
                .as_array()
                .ok_or_else(|| invalid("Missing include list"))?
            {
                let name = entry[0]
                    .as_str()
                    .ok_or_else(|| invalid("Invalid include path"))?;
                let file = root.join(name).canonicalize()?;
                if !file.starts_with(&root) {
                    return Err(invalid("Include escapes map"));
                }
                includes.push(fs::read_to_string(file)?);
            }
        }
        ums_galaxy::frames::panel_children::verify(&words, &rows).map_err(invalid)?;
        ums_galaxy::clicks::helpers::verify(&words, &rows, includes.iter().map(String::as_str))
            .map_err(invalid)?;
        ums_galaxy::transfer::delegated::verify(&words, &rows).map_err(invalid)?;
        ums_galaxy::transfer::seat_windows::verify(&words, &rows).map_err(invalid)?;
        ums_galaxy::transfer::cursor_copies::verify(
            &words,
            &rows,
            includes.iter().map(String::as_str),
        )
        .map_err(invalid)?;
        ums_galaxy::transfer::cleanup::verify(&words, &rows, includes.iter().map(String::as_str))
            .map_err(invalid)?;
        ums_galaxy::transfer::point_actors::verify(
            &words,
            &rows,
            includes.iter().map(String::as_str),
        )
        .map_err(invalid)?;
        ums_galaxy::transfer::films::verify(&words, &rows, includes.iter().map(String::as_str))
            .map_err(invalid)?;
        ums_galaxy::transfer::voices::verify(&words, &rows, includes.iter().map(String::as_str))
            .map_err(invalid)?;
        ums_galaxy::presentation::doodads::fields::verify(
            &words,
            &rows,
            includes.iter().map(String::as_str),
        )
        .map_err(invalid)?;
        ums_galaxy::vision::packed::transaction_with_includes(
            &words,
            &rows,
            includes.iter().map(String::as_str),
        )
        .map_err(invalid)?;
        // A panel may be referenced by a suspended worker. Its frame and
        // capability evidence belong to the full report, outside UI rows.
        ums_galaxy::transfer::registry::packed::panels::verify(&words, &rows).map_err(invalid)?;
        ums_galaxy::transfer::registry::packed::panels::tables::verify_includes(
            &rows,
            includes.iter().map(String::as_str),
        )
        .map_err(invalid)?;
        ums_galaxy::transfer::registry::packed::owners::verify_graph(&words, &rows, true)
            .map_err(invalid)?;
        receipts = rows;
    }
    let expected = parking::inventory(script.trim_start_matches('\u{feff}')).map_err(invalid)?;
    for key in actual
        .region_codecs
        .keys()
        .chain(expected.region_codecs.keys())
    {
        if actual.region_codecs.get(key) != expected.region_codecs.get(key) {
            return Err(invalid(format!("Wait region codec differs in {key}")));
        }
    }
    if actual != expected {
        for owner in actual.owners.keys().chain(expected.owners.keys()) {
            if actual.owners.get(owner) != expected.owners.get(owner) {
                return Err(invalid(format!(
                    "Dispatch mismatch at {owner}. Expected {:?}, found {:?}",
                    expected.owners.get(owner),
                    actual.owners.get(owner)
                )));
            }
        }
        return Err(invalid("Wait sites differ"));
    }
    phases::verify_with_layouts(
        &[&data["areaAliases"], &data["triggerPlan"]],
        &[
            data["regionFields"]["steps"]
                .as_array()
                .ok_or_else(|| invalid("Missing region transfers"))?,
            data["typedValues"]["steps"]
                .as_array()
                .ok_or_else(|| invalid("Missing typed value transfers"))?,
            data["countdowns"]["steps"]
                .as_array()
                .ok_or_else(|| invalid("Missing timer steps"))?,
            data["media"]["steps"]
                .as_array()
                .ok_or_else(|| invalid("Missing presentation transfers"))?,
            data["emptyUI"]["steps"]
                .as_array()
                .ok_or_else(|| invalid("Missing empty UI transfers"))?,
        ],
        Some(&data["countdowns"]["prepare"]),
        Some(&data["fieldInventory"]),
        Some(&data["xmlControls"]),
        Some((&data["fieldInventory"]["dialogBuilders"], &receipts)),
        script.trim_start_matches('\u{feff}'),
    )?;
    let evidence: Vec<String> = serde_json::from_value(data["regionFields"]["report"].clone())?;
    if !evidence.is_empty() {
        use ums_galaxy::transfer::{region_arguments, region_helpers::audit};
        let placed = serde_json::from_value(data["references"]["regions"].clone())?;
        let mut packed = script.trim_start_matches('\u{feff}').to_owned();
        if evidence
            .iter()
            .any(|line| line.starts_with("RectangleWitness50\t"))
        {
            // Constructors can live in an include while the corresponding bank
            // helpers live in MapScript. Check the delivered source of both.
            let root = folder.canonicalize()?;
            for component in data["includes"]
                .as_array()
                .ok_or_else(|| invalid("Missing include list"))?
            {
                let name = component[0]
                    .as_str()
                    .ok_or_else(|| invalid("Invalid include path"))?;
                let local = component[1]
                    .as_str()
                    .ok_or_else(|| invalid("Invalid include source"))?;
                if !local.contains("UMSF50_RecordRect") {
                    continue;
                }
                let file = root.join(name).canonicalize()?;
                if !file.starts_with(&root) {
                    return Err(invalid("Include escapes map"));
                }
                let text = fs::read_to_string(file)?;
                let text = text.trim_start_matches('\u{feff}');
                check_witnesses(local, text)?;
                packed.push('\n');
                packed.push_str(text);
            }
        }
        let words = stream(&packed)?;
        audit::verify_mixed(&words, &evidence, Some(&placed)).map_err(invalid)?;
        audit::verify_scopes(&words, &evidence).map_err(invalid)?;
        region_arguments::verify(&words, &evidence).map_err(invalid)?;
    }
    let replay = check_replay(
        &data["regionOwnership"],
        script.trim_start_matches('\u{feff}'),
    )?;
    println!(
        "{} workers, {} verified wait sites, {} region functions, {replay} replay helpers, {listeners} placed listeners",
        workers.len(),
        actual.sites,
        actual.region_codecs.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn tables_preserve_registration_order_and_capture_phase() {
        let plan =
            serde_json::json!({"install":["a();","b();"],"capture":["save();"],"families":[]});
        let script = "void UMS_BindScenario(){a();b();} bool UMS_AutoCapture(){save();}";
        let plan = serde_json::json!({"tables":plan,"userData":{"fields":[],"save":[],"check":[],"restore":[],"helpers":[]}});
        let check = |s: &str| super::verify_phases(&[], &[], None, Some(&plan), s);
        check(script).unwrap();
        for bad in [
            script.replace("a();b();", "b();a();"),
            script.replace("save();", "/*save();*/"),
            script.replace("save();", "save();save();"),
        ] {
            assert!(check(&bad).is_err());
        }
    }

    #[test]
    fn empty_ui_checks_match_the_entire_loop_and_the_correct_phase() {
        let steps = serde_json::json!([[
            "button[i]",
            [["i", "3"]],
            [
                ["i=0;while(i<3){ save(i);i+=1; }", "check();"],
                ["restore();", ""]
            ]
        ]]);
        let rows = steps.as_array().unwrap();
        let source="void UMS_AutoSave(){ i=0;while(i<3){save(i);i+=1;} } void UMS_AutoRestore(){ restore(); } bool UMS_AutoCheckFields(){ check(); }";
        super::verify_phases(&[], &[rows], None, None, source).unwrap();
        assert!(super::verify_phases(&[], &[rows, rows], None, None, source).is_err());
        for bad in [
            source.replace("<3", "<2"),
            source.replace("check();", ""),
            source.replace("restore();", "restore();restore();"),
        ] {
            assert!(super::verify_phases(&[], &[rows], None, None, &bad).is_err());
        }
    }

    #[test]
    fn transfer_check_rejects_cross_phase_moves_and_duplicates() {
        let step = serde_json::json!(["k=7;", "run(t);", []]);
        let plan = serde_json::json!({"steps":[["t",[],[step,step,step]]]});
        let script="void UMS_AutoRefresh(){k=7;run(t);} void UMS_AutoSave(){k=7;run(t);} void UMS_AutoRestore(){k=7;run(t);}";
        super::transfers(&plan, script).unwrap();
        let mut guarded = plan.clone();
        guarded["callbackChecks"] = serde_json::json!(["verify(t);"]);
        super::transfers(
            &guarded,
            &format!("{script} bool UMS_AutoCheckFields(){{verify(t);}}"),
        )
        .unwrap();
        assert!(
            super::transfers(&guarded, &format!("{script} bool other(){{verify(t);}}")).is_err()
        );
        for broken in [
            script.replacen("run(t);", "/* run(t); */", 1),
            script.replacen("k=7;", "k=7;run(t);k=7;", 1),
            script.replace("UMS_AutoRestore", "other"),
        ] {
            assert!(super::transfers(&plan, &broken).is_err());
        }
    }

    use super::*;
    #[test]
    fn replay_requires_the_complete_body_exactly_once() {
        let code = "bool Verify(){ return Ready(1) && Active(); }";
        let mut inventory = serde_json::json!({
            "circles":[], "local":[], "observedUnions":[], "eventBatches":[{}],
            "dispatch":[], "replay":{"helpers":[code]}
        });
        assert_eq!(
            check_replay(
                &inventory,
                "bool Verify() { /* test */ return Ready(1)&&Active(); }"
            )
            .unwrap(),
            1
        );
        for bad in [
            String::new(),
            code.repeat(2),
            code.replace("1", "2"),
            code.replace("Ready(1) && Active()", "Active() && Ready(1)"),
        ] {
            assert!(check_replay(&inventory, &bad).is_err());
        }
        inventory["replay"]["helpers"] = serde_json::json!([]);
        assert!(check_replay(&inventory, code).is_err());
    }
}

#[test]
fn preparation_requires_the_linked_observer_in_the_correct_phase() {
    let plan = serde_json::json!({"clock":"k=1; TimerWindowCreate(t,label,true,true);"});
    let check = |source: &str| verify_phases(&[], &[], Some(&plan), None, source);
    let source = "void UMS_AutoPrepareFields(){k=1; UMSX_TimerWindowCreate(t,label,true,true);}";
    check(source).unwrap();
    for bad in [
        source.replace("UMSX_", ""),
        source.replace("PrepareFields", "Save"),
        source.replace("true,true", "false,true"),
    ] {
        assert!(check(&bad).is_err());
    }
}

#[test]
fn xml_verification_keeps_phase_boundaries_and_literal_paths() {
    let source = r#"
    void UMS_AutoSave(){ k="control"; capture(); }
    void UMS_AutoPrepareFields(){ k="control"; hookup("UI/Original"); }
    bool UMS_AutoCheckFields(){ test(); }
    bool UMSX_Prepare(){ readback(); }
    bool slots(){ return true; }
    "#;
    let plan = serde_json::json!({
        "steps":[["btn",r#"k="control"; capture();"#,r#"k="control"; hookup("UI/Original");"#]],
        "modules":[],"notes":[],"checks":["test();"],"readback":["readback();"],"helpers":["bool slots(){ return true; }"]
    });
    let check = |s: &str| phases::verify_with_layouts(&[], &[], None, None, Some(&plan), None, s);
    check(source).unwrap();
    for changed in [
        source.replace("Original", "Other"),
        source.replace("readback();", ""),
        source.replace("test();", "/*test();*/"),
        source.replace("k=\"control\"; capture();", "capture();"),
        source.replace("UMS_AutoSave", "WrongPhase"),
        source.replace("return true", "return false"),
    ] {
        assert!(check(&changed).is_err());
    }
}
