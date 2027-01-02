//! Verify a saved control belongs to the right invocation and is reloaded
//! into the right local before its delayed operation runs.
use super::{action, count, has, locate, rows_of, Bodies, Check, HashMap, HashSet};
use crate::{
    frames::any_of,
    keys::{binding_key, fingerprint},
    transfer::registered::variant_guard,
};

type Entry<'a> = [&'a str; 4];

pub(super) fn verify(index: &Bodies, rows: &[String]) -> Check<usize> {
    let entries = rows_of::<4>(rows, "WaitControl48")?;
    let mut seen = HashSet::new();
    for &[owner, name, local, cell] in &entries {
        if !cell.starts_with("uwDatacontrol") || !seen.insert((owner, cell)) {
            return Err(format!("Invalid control frame layout {name}"));
        }
        let body = index.worker(owner)?;
        if !has(body, &format!("{local}={cell}[uwSlot];"))? {
            return Err(format!("Missing wait control restoration {name}.{local}"));
        }
        let codec = index.get("UMSW_Fields")?;
        if !has(codec, &format!("UMS_SaveString(k,UMSW_Key({cell}[i]));"))?
            || !has(codec, &format!("{cell}[i]=UMSW_Button(UMS_LoadString(k));"))?
        {
            return Err(format!("Missing wait control binding {cell}"));
        }
    }
    borrowed(index, rows)?;
    let mut verified = HashSet::new();
    for [owner, callback, local, mailbox, paths] in rows_of::<5>(rows, "IndexedBorrow99")? {
        for path in paths.split(',').filter(|p| verified.insert(*p)) {
            let mut key = format!(r#"k="{}""#, binding_key(path, "Control"));
            for i in 0..path.matches('[').count() {
                key.push_str(&format!(r#"+"_"+IntToString(i{i})"#));
            }
            if !path.contains('[')
                || count(index.words,&format!(r#"{key}; UMS_SaveBool(k+"UILive",{path}>0);"#))?!=1
                || !has(index.words,&format!("{key}; if ({path}>0) {{ UMS_RegisterControl(k,{path}); UMSW_Track(k,{path});"))? {
                return Err(format!("Missing indexed control binding {path}"));
            }
        }
        let mut cells = entries
            .iter()
            .filter(|e| e[..3] == [owner, callback, local]);
        let Some([_, _, _, cell]) = cells.next() else {
            return Err(format!("Missing indexed control slot {callback}.{local}"));
        };
        let body = index.worker(owner)?;
        let spill = format!("{cell}[uwSlot]={local};");
        let capture = format!("{local}={mailbox};");
        let reload = format!("{local}={cell}[uwSlot];");
        if cells.next().is_some()
            || count(body, &capture)? != 1
            || !ordered(body, [&reload, &capture, &spill])?
            || parked(body, owner, &spill)?.is_empty()
        {
            return Err(format!(
                "Invalid indexed control transfer {callback}.{local}"
            ));
        }
    }
    for row in rows_of::<5>(rows, "ScrollFrame50")? {
        scroll(index, rows, &entries, row)?
    }
    for row in rows_of::<5>(rows, "DelayedLabel50")? {
        label(index, rows, &entries, row)?
    }
    Ok(entries.len())
}

// A borrowed member also lives in the parked worker. Require its original
// mailbox and a real store after a park in that body.
fn borrowed(index: &Bodies, rows: &[String]) -> Check<()> {
    for [owner, cell, local, mailbox] in crate::transfer::registry::coverage::frame_borrows(rows)? {
        let body = index.worker(owner)?;
        if count(body, &format!("{local}={mailbox};"))? != 1
            || parked(body, owner, &format!("{cell}[uwSlot]={local};"))?.is_empty()
        {
            return Err(format!("Unbound window worker {owner}.{local}"));
        }
    }
    Ok(())
}

fn calls_on(body: &[&str], name: &str, local: &str) -> usize {
    body.windows(4)
        .filter(|w| {
            (action(w[0]) == name
                || (name == "DialogControlFadeTransparency" && w[0] == "UMSX_Fade"))
                && w[1..] == ["(", local, ","]
        })
        .count()
}
fn ordered(body: &[&str], parts: [&str; 3]) -> Check<bool> {
    let mut next = 0;
    for part in parts {
        let Some(at) = locate(body, part)? else {
            return Ok(false);
        };
        if at < next {
            return Ok(false);
        }
        next = at + 1;
    }
    Ok(true)
}
fn label(
    index: &Bodies,
    rows: &[String],
    entries: &[Entry],
    [parent, child, callback, local, actions]: [&str; 5],
) -> Check<()> {
    let mut slots = entries
        .iter()
        .filter(|e| e[1] == callback && e[2] == local)
        .peekable();
    let factory = |kind: &str, path: &str| {
        rows.iter().any(|r| {
            r.split('\t')
                .take(3)
                .eq(["ScalarWidgetFactory", kind, path])
        })
    };
    if slots.peek().is_none() || !factory("Dialog", parent) || !factory("Control", child) {
        return Err(format!("Missing delayed label route for {parent}"));
    }
    let mut expected = HashMap::new();
    for method in actions.split(',') {
        *expected.entry(method).or_insert(0usize) += 1;
    }
    for &[owner, _, _, cell] in slots {
        let body = index.worker(owner)?;
        for (&method, &needed) in &expected {
            if calls_on(body, method, local) != needed {
                return Err(format!("Unbound delayed label action {parent} {method}"));
            }
        }
        let capture = format!("{local}={child};");
        let store = format!("{cell}[uwSlot]={local};");
        let clear = format!("{local}=0;");
        if count(body, &capture)? != 1
            || count(body, &clear)? != 1
            || !ordered(body, [&capture, &store, &clear])?
        {
            return Err(format!("Invalid delayed label frame for {parent}"));
        }
    }
    Ok(())
}

// The saved label is live only at specific program counters. Stop a scan
// at *any* following park, even if it is for a different worker.
fn parked<'a>(body: &[&'a str], owner: &str, store: &str) -> Check<Vec<&'a str>> {
    let mut steps = Vec::new();
    let mut positions = body
        .windows(2)
        .enumerate()
        .filter_map(|(i, w)| (w == ["UMSW_Park", "("]).then_some(i))
        .peekable();
    while let Some(i) = positions.next() {
        let end = positions.peek().copied().unwrap_or(body.len());
        let Some([id, ",", step, ",", rest @ ..]) = body.get(i + 2..end) else {
            continue;
        };
        if *id == owner && step.parse::<usize>().is_ok() && has(rest, store)? {
            steps.push(*step)
        }
    }
    Ok(steps)
}
fn scroll(
    index: &Bodies,
    rows: &[String],
    entries: &[Entry],
    [field, parent, callback, local, number]: [&str; 5],
) -> Check<()> {
    let mut slots = entries
        .iter()
        .filter(|e| Some(e[1]) == callback.strip_suffix("_Func") && e[2] == local);
    let Some((&[owner, _, _, cell], moves)) = slots
        .next()
        .zip(number.parse::<usize>().ok())
        .filter(|(_, n)| *n > 0 && slots.next().is_none())
    else {
        return Err(format!("Missing scrolling frame {callback}"));
    };
    let body = index.worker(owner)?;
    let prefix = format!("ScrollSlot50\t{owner}\t{cell}\t{field}\t");
    let mut records = rows.iter().filter_map(|r| r.strip_prefix(&prefix));
    let Some(record) = records.next().filter(|_| records.next().is_none()) else {
        return Err(format!("Missing scrolling slot {field}"));
    };
    let steps: Vec<_> = record.split(',').collect();
    let store = format!("{cell}[uwSlot]={local};");
    let live = any_of(steps.iter().map(|pc| format!("step=={pc}")));
    let key = binding_key(field, "Control");
    let suffix = cell.trim_start_matches("uwData");
    let check = format!(r#"owner=={owner}&&!UMSF50_ScrollSlot(k+"{suffix}","{key}",({live}))"#);
    if steps != parked(body, owner, &store)? || count(index.words, &check)? != 1 {
        return Err(format!("Unverified scrolling frame steps {field}"));
    }
    let route=format!("BuilderControl49\tControl\t{field}\t{parent}\tc_triggerControlTypeLabel\tChild\tDialogControlSetPosition");
    if count(body, &format!("{local}={field};"))? != 1
        || rows.iter().filter(|r| **r == route).count() != 1
        || calls_on(body, "DialogControlSetPosition", local) != moves
        || !has(index.words, &format!(r#"UMS_LoadInt("{key}Child")==0"#))?
        || !has(
            index.words,
            &format!(r#"UMSF49_Built("{key}",0,0,c_triggerControlTypeLabel,true,false)"#),
        )?
    {
        return Err(format!("Incomplete scrolling label binding {field}"));
    }
    for factory in [
        format!("UMSX_UI{}", binding_key(parent, "Dialog")),
        format!("UMSX_Child{key}"),
    ] {
        let body = index.get(&factory)?;
        let calls = |method: &str| {
            body.windows(2)
                .filter(|w| action(w[0]) == method && w[1] == "(")
                .count()
        };
        if calls("libNtve_gf_CreateDialogItemLabel") != 1
            || calls("libNtve_gf_SetDialogItemStyle") != 1
            || count(body, &format!("{field}=DialogControlLastCreated();"))? != 1
            || calls("Wait") > 0
            || calls("DialogControlSetPosition") > 0
        {
            return Err(format!("Invalid scroll constructor {factory}"));
        }
    }
    Ok(())
}

pub(super) fn variants(index: &Bodies, rows: &[String]) -> Check<()> {
    let mut seen = HashSet::new();
    for [owner, callback, flag, csv] in rows_of::<4>(rows, "VariantPanel50")? {
        let suffix = fingerprint(owner);
        let children: Vec<_> = csv.split(',').map(str::to_owned).collect();
        if !seen.insert(owner)
            || flag != format!("lv_umsVariant50_{suffix}")
            || !(2..=32).contains(&children.len())
            || children
                .iter()
                .enumerate()
                .any(|(i, v)| *v != format!("gv_umsVariant50_{suffix}_{i}"))
        {
            return Err(format!("Incorrect image alternatives for {owner}"));
        }
        if count(index.get("UMS_AutoCheckFields")?, &variant_guard(&children))? != 1 {
            return Err(format!("Missing image exclusivity check for {owner}"));
        }
        let mut active = Vec::new();
        for name in index.ranges.keys().filter(|n| n.starts_with("UMSW_Run")) {
            let body = index.get(name)?;
            if body.contains(&flag) {
                active.push(body)
            }
        }
        let &[worker] = active.as_slice() else {
            return Err(format!("Ambiguous variant continuation for {callback}"));
        };
        let set = format!("{flag}=true;");
        if count(worker, &format!("bool {flag};"))? != 1
            || count(worker, &set)? != 1
            || !ordered(worker, ["uwPc=uwStep[uwSlot];", &set, "UMSW_Sleep("])?
            || worker.contains(&"uwPanel47Phase")
        {
            return Err(format!("Invalid restored variant cursor for {owner}"));
        }
        for child in children {
            let key = binding_key(&child, "Control");
            let stamp =
                format!(r#"{child}=UMSL47_Claim("{key}",true,UMSL47_DialogControlLastCreated())"#);
            let guard = format!(r#"UMSL48_OwnsChild("{key}",{child},{owner})"#);
            if count(worker, &stamp)? != 1
                || !has(worker, &guard)?
                || calls_on(worker, "DialogControlSetSize", &child) == 0
                || !rows.contains(&format!("WidgetPreflight\tControl\t{child}\t{owner}"))
            {
                return Err(format!("Unverified variant image {child}"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{endpoints, lex};
    use super::*;
    #[test]
    fn borrowed_frame_requires_a_matching_store_after_park() {
        let source = "bool UMSW_Run8(){ a=mail; UMSW_Park(8,1,d,t); uwDatacontrol2[uwSlot]=a; }";
        let rows = vec![
            "WaitControl48\t8\tmove\ta\tuwDatacontrol2".into(),
            "FrameField50\tControl\tp[i0]\t7\tint1\tc_triggerControlTypeImage\t0\tp[0]=1".into(),
            "BorrowedSlot48\tControl\tp[i0]\tclaim".into(),
            "FrameBorrow50\tControl\tp[i0]\t1\tmove:a:mail".into(),
        ];

        let valid = |text: &str, rows: &[String]| {
            let words = lex(text).unwrap();
            let ends = endpoints(&words).unwrap();
            borrowed(&Bodies::new(&words, &ends), rows).is_ok()
        };
        assert!(valid(source, &rows));
        assert!(!valid(source, &rows[1..]));
        assert!(!valid(source, &rows[..3]));
        for bad in [
            source.replace("a=mail", "a=other"),
            source.replace("Park(8", "Park(9"),
            source.replace("control2", "control1"),
        ] {
            assert!(!valid(&bad, &rows));
        }
    }
}
