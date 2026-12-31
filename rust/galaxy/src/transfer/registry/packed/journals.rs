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

fn family(
    words: &[&str],
    rows: &[String],
    index: &Bodies,
    packed: bool,
    plans: &[[&str; 4]],
) -> Check<art_order::Children> {
    let mut owners = HashMap::new();
    for tag in ["PresenceWindow50", "RetainedWindow50"] {
        for [kind, parent, _, _, children] in rows_of(rows, tag)? {
            if kind != "Dialog" || owners.insert(parent, children).is_some() {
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
    for &[kind, parent, children, digest] in plans {
        if kind != "Dialog" || groups.contains_key(parent) || owners.get(parent) != Some(&children)
        {
            return Err(format!("Invalid history family {parent}"));
        }
        let key = binding_key(parent, kind);
        if !art_order::matches(builder(index, words, &key, false)?, digest, packed) {
            return Err(format!("Changed retained constructor {parent}"));
        }
        if count(
            words,
            &format!(r#"{parent}=UMSF50_Publish("{key}",{parent},DialogLastCreated());"#),
        )? != 1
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
            let callback = rows_of::<5>(rows, "RetainedWindow50")?
                .into_iter()
                .find(|r| r[1] == parent)
                .ok_or_else(|| format!("Missing indexed worker {parent}"))?[2];
            let cells = crate::transfer::builder_surfaces::records::indexed::replay(
                parent,
                builder(index, words, &key, false)?,
                index.get(callback)?,
            )
            .filter(|r| r.names().join(",") == children && r.checked(parent, rows))
            .ok_or_else(|| format!("Changed indexed family {parent}"))?;
            groups.insert(parent.to_string(), cells.cells);
            continue;
        }
        let mut controls = vec![];
        for child in children.split(',') {
            let kind = kinds.get(&(parent, child)).copied().unwrap_or_default();
            if !art_order::HISTORY_KINDS.contains(&kind) {
                return Err(format!("Invalid history member type {child}"));
            }
            controls.push((child.into(), kind.into(), binding_key(child, "Control")));
        }
        groups.insert(parent.to_string(), controls);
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
    if families.is_empty() && sequences.is_empty() {
        return if artwork.is_empty() {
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
    if count(words, "UMSF50_Publish(")? != 2 + families.len() + sequences.len() + artwork.len() {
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
