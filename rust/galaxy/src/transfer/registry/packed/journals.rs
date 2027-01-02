//! The packed builder, publication and journal must refer to the same
//! dialog generation. An intact helper in the wrong field is insufficient.
use super::{
    calls::{lex, locate},
    private::dependency,
    workers::{count, rows_of, Bodies},
    CHECK, PREP, RESET, SAVE,
};
use crate::{
    keys::binding_key,
    transfer::{art_order, pair_history},
};
use std::collections::{HashMap, HashSet};
type Check<T> = Result<T, String>;
const RESTORE: &str = "UMS_AutoRestore";

pub(super) fn builder<'a>(
    index: &Bodies<'a>,
    words: &[&str],
    key: &str,
    array: bool,
) -> Check<&'a [&'a str]> {
    let name = format!("UMSX_UI{key}");
    let body = index.get(&name)?;
    let args = if array { "int i0" } else { "" };
    let prefix = format!("void {name}({args})");
    let start = index.ranges[name.as_str()].unwrap().0;
    let tokens = lex(&prefix)?;
    if start < tokens.len() || words[start - tokens.len()..start] != tokens {
        return Err(format!("Incorrect factory signature {key}"));
    }
    Ok(&body[1..])
}

#[test]
fn repeated_factory_checks_the_entire_segment_in_each_body() {
    let owner = "panel.win";
    let key = binding_key(owner, "Dialog");
    let recipe = "DialogCreate(50,5,c_anchorCenter,0,0,true);panel.win=DialogLastCreated();DialogControlCreate(DialogLastCreated(),c_triggerControlTypeEditBox);panel.field=DialogControlLastCreated();";
    let digest = art_order::fingerprint(&lex(recipe).unwrap());
    let published = recipe.replace(
        "=DialogLastCreated();",
        &format!(r#"=UMSF50_Publish("{key}",panel.win,DialogLastCreated());"#),
    );
    let test = |s: &str, packed| {
        repeated_factory(&lex(s).unwrap(), owner, "panel.field", &digest, packed).is_ok()
    };
    assert!(test(&published, false));
    assert!(!test(&published, true));
    let observed = published.replace("DialogControlCreate(", "UMSX_DialogControlCreate(");
    assert!(test(&observed, true));
    for bad in [
        observed.replace("50,5", "51,5"),
        observed.replace("EditBox", "Label"),
        observed.replace("panel.field", "panel.other"),
        observed.replace("UMSF50_Publish", "Other"),
    ] {
        assert!(!test(&bad, true));
    }
}

/// Remove only the handoff wrapper. The complete original constructor,
/// including every literal and the final child publication, must still
/// match the same recipe at both publication sites.
fn repeated_factory(
    body: &[&str],
    parent: &str,
    last: &str,
    digest: &str,
    packed: bool,
) -> Check<()> {
    let key = binding_key(parent, "Dialog");
    let call = format!(r#"{parent}=UMSF50_Publish("{key}",{parent},DialogLastCreated());"#);
    let failure = || format!("Changed repeated window constructor {parent}");
    let at = locate(body, &call)?.ok_or_else(failure)?;
    let start = body[..at]
        .iter()
        .rposition(|w| *w == "DialogCreate")
        .ok_or_else(failure)?;
    let rest = &body[at + lex(&call)?.len()..];
    let end = format!("{last}=DialogControlLastCreated();");
    let stop = locate(rest, &end)?.ok_or_else(failure)? + lex(&end)?.len();
    let plain = format!("{parent}=DialogLastCreated();");
    let mut recipe = body[start..at].to_vec();
    recipe.extend(lex(&plain)?);
    recipe.extend_from_slice(&rest[..stop]);
    if !art_order::repeated_matches(&recipe, digest, packed) {
        return Err(failure());
    }
    Ok(())
}

fn early_publication(
    worker: &[&str],
    parent: &str,
    prefix: &[&str],
    arg: usize,
    packed: bool,
) -> Check<()> {
    let key = binding_key(parent, "Dialog");
    let hook = format!(r#"UMSF50_Publish("{key}",{parent},DialogLastCreated())"#);
    let fail = || format!("Changed early window handoff {parent}");
    let at = locate(worker, &hook)?.ok_or_else(fail)?;
    let from = at.checked_sub(arg).ok_or_else(fail)?;
    let after = at + lex(&hook)?.len();
    let mut recipe = worker[from..at].to_vec();
    recipe.extend(["DialogLastCreated", "(", ")"]);
    recipe.extend_from_slice(
        worker
            .get(after..after + prefix.len() - arg - 3)
            .ok_or_else(fail)?,
    );
    if !art_order::matches(&recipe, &art_order::fingerprint(prefix), packed) {
        return Err(fail());
    }
    Ok(())
}

#[test]
fn owner_read_archives_children_before_the_first_overwrite() {
    use crate::transfer::publications::{self, Edits};
    let source = r#"// π 🚀
        DialogCreate(1,2,c_anchorCenter,0,0,true);
        libNtve_gf_CreateDialogItemImage(DialogLastCreated(),1,1,c_anchorCenter,0,0,StringToText(""),"a",c_triggerImageTypeNormal,true,Color(1,1,1),c_triggerBlendModeNormal);
        first=DialogControlLastCreated();
        win=DialogLastCreated();"#;
    let body = lex(source).unwrap();
    let (prefix, arg) = art_order::early_owner(&body, "win").unwrap();
    let guarded = source.lines().map(|line| {
        let call = line.trim();
        if call.starts_with("DialogCreate(") || call.starts_with("libNtve_gf_Create") {
            format!(r#"if ({}<=0) {{ DataTableSetString(true,"UMS.VerifyError","Widget constructor failed key maker");return; }}"#,call.trim_end_matches(';'))
        } else { line.into() }
    }).collect::<Vec<_>>().join("\n").replace("libNtve_gf_Create","UMSX_libNtve_gf_Create");
    let frame = lex(&guarded).unwrap();
    let (stripped, offset) = art_order::early_owner(&frame, "win").unwrap();
    assert_eq!(stripped, prefix);
    assert_eq!(offset, arg);
    let key = binding_key("win", "Dialog");
    let at = source[..source.rfind("DialogLastCreated").unwrap()]
        .chars()
        .count();
    let mut edits = Edits::from([(
        at,
        (
            at + "DialogLastCreated()".len(),
            format!(r#"UMSF50_Publish("{key}",win,"#),
        ),
    )]);
    publications::early_handoff(source, &mut edits, "win", &prefix, arg).unwrap();
    let (s, _) = publications::render(source, "", edits, &Default::default()).unwrap();
    let check = |worker: &str, packed| {
        early_publication(&lex(worker).unwrap(), "win", &prefix, arg, packed).is_ok()
    };
    assert!(check(&s, false));
    assert!(!check(&s, true));
    let packed = s.replace("libNtve_gf", "UMSX_libNtve_gf");
    assert!(check(&packed, true));
    assert!(!check(&packed.replace("first=", "second="), true));
    assert!(!check(
        &packed.replace("win=", "Wait(1,c_timeGame);win="),
        true
    ));
    assert!(!check(
        &source.replace(
            "win=DialogLastCreated()",
            &format!(r#"win=UMSF50_Publish("{key}",win,DialogLastCreated())"#)
        ),
        false
    ));
}

fn check_edit_observer(words: &[&str], child: &str) -> Check<()> {
    let raw = format!("libNtve_gf_SetDialogItemEditorValue({child},");
    if locate(words, &raw)?.is_some() {
        return Err(format!("Untracked retained edit input {child}"));
    }
    Ok(())
}

#[test]
fn packed_retained_edits_cannot_bypass_the_text_journal() {
    let call = "libNtve_gf_SetDialogItemEditorValue(form.field,\"hello\",group);";
    assert!(check_edit_observer(&lex(call).unwrap(), "form.field").is_err());
    assert!(check_edit_observer(&lex(&format!("UMSX_{call}")).unwrap(), "form.field").is_ok());
    assert!(check_edit_observer(&lex(call).unwrap(), "form.other").is_ok());
}

fn family(
    words: &[&str],
    rows: &[String],
    index: &Bodies,
    packed: bool,
    plans: &[[&str; 4]],
) -> Check<art_order::Children> {
    let mut owners = HashMap::new();
    for tag in ["PresenceWindow50", "RetainedWindow50"] {
        for [kind, parent, callback, count, children] in rows_of(rows, tag)? {
            if kind != "Dialog"
                || owners
                    .insert(parent, (tag, callback, count, children))
                    .is_some()
            {
                return Err(format!("Ambiguous history owner {parent}"));
            }
        }
    }
    let mut kinds = HashMap::new();
    for [role, path, parent, kind, codec, _] in rows_of(rows, "BuilderControl49")? {
        if role == "Control"
            && matches!(codec, "Child" | "Raw48")
            && kinds.insert((parent, path), kind).is_some()
        {
            return Err(format!("Ambiguous history member {path}"));
        }
    }
    let mut groups = art_order::Children::new();
    let mut duplicates = HashMap::new();
    for [role, path, other, digest] in rows_of(rows, "RepeatedFactory61")? {
        if role != "Dialog" || duplicates.insert(path, (other, digest)).is_some() {
            return Err(format!("Invalid repeated window {path}"));
        }
    }
    for &[kind, parent, children, digest] in plans {
        let &(tag, callback, sites, roster) = owners
            .get(parent)
            .ok_or_else(|| format!("Missing history owner {parent}"))?;
        if kind != "Dialog" || groups.contains_key(parent) || roster != children {
            return Err(format!("Invalid history family {parent}"));
        }
        let key = binding_key(parent, kind);
        let body = builder(index, words, &key, false)?;
        if !art_order::matches(body, digest, packed) {
            return Err(format!("Changed retained constructor {parent}"));
        }
        let expected = if let Some((other, hash)) = duplicates.remove(parent) {
            if tag != "RetainedWindow50"
                || sites != "2"
                || art_order::factory_pair(callback, other) != Some((callback, other))
            {
                return Err(format!("Invalid repeated window workers {parent}"));
            }
            let last = children.rsplit(',').next().unwrap_or_default();
            if last.is_empty() || children.contains('[') || parent.contains('[') {
                return Err(format!("Bad repeated roster {parent}"));
            }
            for name in [callback, other] {
                repeated_factory(index.get(name)?, parent, last, hash, packed)?;
            }
            2
        } else {
            1
        };
        if let Some((prefix, arg)) = art_order::early_owner(body, parent) {
            if tag != "RetainedWindow50"
                || !callback.starts_with("UMSW_Run")
                || sites != "1"
                || expected != 1
            {
                return Err(format!("Missing early window worker {parent}"));
            }
            early_publication(index.get(callback)?, parent, &prefix, arg, packed)?;
        } else if count(
            words,
            &format!(r#"{parent}=UMSF50_Publish("{key}",{parent},DialogLastCreated());"#),
        )? != expected
        {
            return Err(format!("Missing family publication {parent}"));
        }
        if rows
            .iter()
            .any(|s| s.starts_with(&format!("StockForm49\tDialog\t{parent}\t")))
        {
            let form =
                crate::transfer::builder_surfaces::records::forms::Form::from_rows(parent, rows)
                    .filter(|f| f.names().join(",") == children)
                    .ok_or_else(|| format!("Invalid stock form journal {parent}"))?;
            groups.insert(parent.to_string(), form.cells);
            continue;
        }
        if children.contains('[') {
            if tag != "RetainedWindow50" {
                return Err(format!("Missing indexed worker {parent}"));
            }
            let cells = crate::transfer::builder_surfaces::records::indexed::replay(
                parent,
                builder(index, words, &key, false)?,
                index.get(callback)?,
                rows,
            )
            .filter(|r| r.names().join(",") == children && r.checked(parent, rows))
            .ok_or_else(|| format!("Changed indexed family {parent}"))?;
            groups.insert(parent.to_string(), cells.cells);
            continue;
        }
        let mut controls = vec![];
        for child in children.split(',') {
            let kind = kinds.get(&(parent, child)).copied().unwrap_or_default();
            let edit = kind == "c_triggerControlTypeEditBox"
                && !child.contains('[')
                && rows.contains(&format!("ChildPresence48\tControl\t{child}\t{parent}"))
                && rows.iter().any(|r| {
                    r.starts_with(&format!(
                        "BuilderControl49\tControl\t{child}\t{parent}\t{kind}\tChild\t"
                    ))
                });
            let list = crate::transfer::builder_surfaces::records::lists::StaticList::from_rows(
                rows, child, kind,
            )
            .is_some()
                && child == children
                && rows.contains(&format!("ChildPresence48\tControl\t{child}\t{parent}"))
                && rows.iter().any(|r| {
                    r.starts_with(&format!(
                        "BuilderControl49\tControl\t{child}\t{parent}\t{kind}\tChild\t"
                    ))
                });
            if !art_order::HISTORY_KINDS.contains(&kind) && !edit && !list {
                return Err(format!("Invalid history member type {child}"));
            }
            if edit && packed {
                check_edit_observer(words, child)?;
            }
            controls.push((child.into(), kind.into(), binding_key(child, "Control")));
        }
        groups.insert(parent.to_string(), controls);
    }
    if !duplicates.is_empty() {
        return Err("Missing history for repeated window".into());
    }
    Ok(groups)
}

fn pairs<'a>(
    words: &[&str],
    index: &Bodies,
    packed: bool,
    records: &[[&'a str; 5]],
    mut pending: HashSet<(&'a str, &'a str)>,
) -> Check<pair_history::Plans> {
    let mut plans = pair_history::Plans::new();
    for &[path, child, size, selector, digest] in records {
        let axis = if selector == "-" { "" } else { selector };
        let array = !axis.is_empty();
        let n = size.parse::<usize>().unwrap_or_default();
        if !pending.remove(&(path, child))
            || plans.contains_key(path)
            || !(1..=64).contains(&n)
            || size != n.to_string()
            || array != path.contains("[i0]")
            || (array && !pair_history::valid_axis(axis))
            || (!array && n != 1)
        {
            return Err(format!("Invalid pair history {path}"));
        }
        plans.insert(path.into(), (child.into(), n));
        let key = binding_key(path, "Dialog");
        let control = binding_key(child, "Control");
        if array {
            for phase in [SAVE, CHECK, RESTORE, RESET, PREP] {
                let address = if phase == PREP { &control } else { &key };
                let start = format!(r#"i0=0;while(i0<{size}){{k="{address}"+"_"+IntToString(i0);"#);
                if count(index.get(phase)?, &start)? != 1 {
                    return Err(format!("Wrong pair history extent in {phase} for {path}"));
                }
            }
        }
        let body = builder(index, words, &key, array)?;
        if art_order::fingerprint(body) != digest
            || (packed && count(body, "UMSX_libNtve_gf_CreateDialogItemImage(")? != 1)
        {
            return Err(format!("Changed image pair constructor {path}"));
        }
        let replace = |p: &str| p.replace("[i0]", &format!("[{axis}]"));
        let publication = pair_history::publication(path, axis);
        if count(
            words,
            &format!(
                "{}={publication}DialogLastCreated());{}=DialogControlLastCreated();",
                replace(path),
                replace(child)
            ),
        )? != 1
        {
            return Err(format!("Missing or repeated image pair publication {path}"));
        }
    }
    if !pending.is_empty() {
        return Err("Incomplete image pair sequence".into());
    }
    Ok(plans)
}

fn surfaces(words: &[&str], index: &Bodies, pairs: &HashSet<(&str, &str)>) -> Check<()> {
    if words.iter().filter(|&&w| w == "UMSF50_PairSurface").count() != 2 * pairs.len() + 1 {
        return Err("Incomplete image pair surfaces".into());
    }
    dependency(words, "ImagePairSurface50", galaxy!("ImagePairSurface50"))?;
    for &(parent, child) in pairs {
        let suffix = if parent.contains("[i0]") {
            r#"+"_"+IntToString(i0)"#
        } else {
            ""
        };
        let window = format!("k=\"{}\"{suffix};", binding_key(parent, "Dialog"));
        let image = format!("\"{}\"{suffix}", binding_key(child, "Control"));
        let field = format!("k={image};");
        for (phase,key,guard) in [
            (SAVE,&field,format!("if({child}>0){{UMSX_StockPosition47({child});}}if({child}>0){{UMSX_Control(k,{child},true);}}")),
            (CHECK,&window,format!("if(!UMSF50_PairSurface(k,{image},0,0,true)){{return false;}}")),
            (RESET,&field,format!("if({child}>0){{UMSX_Control(k,{child},false);}}")),
            (RESTORE,&window,format!("if(!UMSF50_PairSurface(k,{image},{parent},{child},false)){{return;}}")),
            (PREP,&field,format!("UMSX_CheckStock47(k,{child});")),
        ]{
            let body=index.get(phase)?;
            let pos=locate(body,key)?.ok_or_else(||format!("Missing {phase} address for {child}"))?;
            let tail=&body[pos+lex(key)?.len()..];
            let end=tail.windows(3).position(|w|w[..2]==["k","="] && w[2].starts_with("\"A")).unwrap_or(tail.len());
            if count(&tail[..end],&guard)?!=1{return Err(format!("Missing image pair {phase} check for {parent}"));}
        }
    }
    Ok(())
}

pub(super) fn verify_index(
    words: &[&str],
    rows: &[String],
    packed: bool,
    index: &Bodies,
) -> Check<()> {
    let mut pending = HashSet::new();
    for [parent, child, _] in rows_of(rows, "ImagePair")? {
        if !pending.insert((parent, child)) {
            return Err(format!("Duplicate image pair {parent}"));
        }
    }
    if !pending.is_empty() {
        surfaces(words, index, &pending)?;
    }
    let families = rows_of(rows, "FamilyHistory50")?;
    let sequences = rows_of(rows, "PairHistory50")?;
    let artwork = rows_of::<2>(rows, "ArtFamily50")?;
    let duplicates = rows_of::<4>(rows, "RepeatedFactory61")?.len();
    if families.is_empty() && sequences.is_empty() {
        return if artwork.is_empty() && duplicates == 0 {
            Ok(())
        } else {
            Err("Orphaned artwork sequence".into())
        };
    }
    let plans = if sequences.is_empty() {
        pair_history::Plans::new()
    } else {
        pairs(words, index, packed, &sequences, pending)?
    };
    let mut groups = family(words, rows, index, packed, &families)?;
    for &[kind, parent] in &artwork {
        let key = binding_key(parent, kind);
        if kind != "Dialog"
            || groups.insert(parent.to_owned(), vec![]).is_some()
            || count(
                words,
                &format!(r#"{parent}=UMSF50_Publish("{key}",{parent},DialogLastCreated());"#),
            )? != 1
        {
            return Err(format!("Invalid artwork publication {parent}"));
        }
    }
    let code = pair_history::render_with(plans, groups)?;
    if count(words, "UMSF50_Publish(")?
        != 2 + families.len() + duplicates + sequences.len() + artwork.len()
    {
        return Err("Unexpected family publication".into());
    }
    dependency(words, "FixedWindow49", galaxy!("FixedWindow49"))?;
    for fragment in code {
        dependency(words, "FamilyHistory50", &fragment)?;
    }
    for (step, phase) in [SAVE, CHECK, RESTORE, RESET].into_iter().enumerate() {
        let ret = if phase == CHECK {
            "return false;"
        } else {
            "return;"
        };
        if count(
            index.get(phase)?,
            &format!("if(!UMSF50_FamilyHistory({step})){{{ret}}}"),
        )? != 1
        {
            return Err(format!("Missing retained history phase {phase}"));
        }
    }
    Ok(())
}
