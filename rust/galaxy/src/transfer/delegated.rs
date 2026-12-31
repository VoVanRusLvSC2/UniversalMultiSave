//! Validate the ordinary helper and the ordered, phase-driven replay together.
//! The anonymous marker must immediately follow the actual creation, and
//! replay must use both subscripts of every published control.
use super::handles::{ident, once};
use crate::{
    keys::binding_key,
    packed::{delimiters, positions, Words},
};
use std::collections::BTreeSet;

const TAG: &str = "DelegatedRows65\tDialog\t";
fn body<'a>(w: Words<'a>, pairs: &[usize], name: &str) -> Result<Words<'a>, String> {
    let prefix = [name, "("];
    let mut defs = positions(w, &prefix)
        .map(|p| pairs[p + 1] + 1)
        .filter(|&p| w.get(p) == Some(&"{"));
    let start = defs
        .next()
        .filter(|_| defs.next().is_none())
        .ok_or_else(|| format!("Missing or duplicate grid function {name}"))?;
    Ok(&w[start + 1..pairs[start]])
}

pub fn verify(words: Words, rows: &[String]) -> Result<(), String> {
    let mut owners = BTreeSet::new();
    let mut tables = rows.iter().filter_map(|s| s.strip_prefix(TAG)).peekable();
    let expected = rows
        .iter()
        .filter_map(|line| {
            let mut columns = line.split('\t');
            if columns.next()? == "Supported" && columns.next()? == "Dialog" {
                let path = columns.next()?;
                if columns
                    .next()?
                    .starts_with("Ordered stock roster. Delegated rows.")
                {
                    return Some(path);
                }
            }
            None
        })
        .collect::<BTreeSet<_>>();
    if tables.peek().is_none() && expected.is_empty() {
        return Ok(());
    }
    let pairs = delimiters(words)?;
    for line in tables {
        let parts = line.split('\t').collect::<Vec<_>>();
        let [path, name, outer, inner, limit, cells] = parts.as_slice() else {
            return Err("Invalid grid receipt".into());
        };
        let count = limit
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=63).contains(n))
            .ok_or("Invalid grid bound")?;
        if !owners.insert(*path)
            || !path.ends_with("[i0]")
            || ![name, outer, inner].iter().all(|n| ident(n))
        {
            return Err(format!("Invalid delegated owner {path}"));
        }
        let base = binding_key(path, "Dialog");
        let replay = body(words, &pairs, &format!("UMSF50_Ordered{base}"))?;
        let source = body(words, &pairs, name)?;
        let ends = delimiters(source)?;
        let births: Vec<_> = source
            .iter()
            .enumerate()
            .filter(|(i, t)| t.contains("CreateDialogItem") && source.get(i + 1) == Some(&"("))
            .map(|(i, &t)| (t, ends[i + 1] + 1))
            .collect();
        let columns = cells.split(',').collect::<Vec<_>>();
        if columns.is_empty()
            || columns.len() != births.len()
            || columns.len() * count > 128
            || replay
                .iter()
                .filter(|&&s| s == "UMSF50_OrderedChild")
                .count()
                != count * columns.len()
        {
            return Err(format!("Changed grid cardinality {path}"));
        }
        let parent = path.replace("[i0]", "[umsOrderedIndex]");
        let mut sequence = String::new();
        for row in 1..=count {
            for (index, col) in columns.iter().enumerate() {
                let (ty, child) = col.split_once(':').ok_or("Invalid grid column")?;
                let (maker, end) = births[index];
                let stop = births.get(index + 1).map_or(source.len(), |b| b.1);
                if maker != format!("UMSX_libNtve_gf_CreateDialogItem{ty}")
                    || source.get(end) != Some(&";")
                {
                    return Err(format!("Untracked grid constructor {path}/{index}"));
                }
                let hidden = child == "-";
                let (key, field) = if hidden {
                    let marker = format!(
                        r#"DataTableSetInt(true,"UMS.ordered."+"{base}"+"_"+IntToString({outer})+"m{index}"+"_"+IntToString({inner}),DialogControlLastCreated());"#
                    );
                    if row == 1 && once(source, &marker)?.start != end + 1 {
                        return Err(format!("Late grid marker {path}/{index}"));
                    }
                    (
                        format!(r#"umsOrderedKey+"m{index}"+"_"+IntToString({row})"#),
                        "0".to_string(),
                    )
                } else {
                    let field = child
                        .replace("[i0]", "[umsOrderedIndex]")
                        .replace("[i1]", &format!("[{row}]"));
                    let published = child
                        .replace("[i0]", &format!("[{outer}]"))
                        .replace("[i1]", &format!("[{inner}]"));
                    if row == 1 {
                        let publication =
                            once(source, &format!("{published}=DialogControlLastCreated();"))?;
                        if publication.start<=end || publication.end>stop || !rows.iter().any(|r|r.starts_with(&format!("Supported\tControl\t{child}\tProjected stock control with window factory."))){
                            return Err(format!("Unverified delegated child {child}"));
                        }
                    }
                    let id = binding_key(child, "Control");
                    (
                        format!(
                            r#""{id}"+"_"+IntToString(umsOrderedIndex)+"_"+IntToString({row})"#
                        ),
                        field,
                    )
                };
                sequence+=&format!("if(!UMSF50_OrderedChild(umsOrderedPass,{parent},umsOrderedLive,{key},{field},c_triggerControlType{ty},{hidden})){{return false;}}");
                if !hidden {
                    sequence += &format!(
                        r#"if(umsOrderedPass==2){{{field}=DataTableGetInt(true,"UMS.ordered."+{key});}}"#
                    );
                }
            }
        }
        once(replay, &sequence)?;
        for phase in 0..=3 {
            once(
                words,
                &format!(
                    r#"if(!UMSF50_Ordered{base}({phase})){{return UMSF54_OrderIssue({phase},"UMSF50_Ordered{base}");}}"#
                ),
            )?;
        }
    }
    if owners != expected {
        return Err("Missing or orphaned delegated grid receipt".into());
    }
    Ok(())
}
