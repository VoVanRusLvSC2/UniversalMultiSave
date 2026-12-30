//! Verify generated tables after lowering. The manifest must match exact
//! executable templates, ordered phases, storage loops, and both claims.
use super::{
    binding_key, count, definition, guard, lex, once, pair, routed, rows_of, stamp, Bodies, Check,
    Passes,
};
use crate::{
    inventory::widget_sites::panels::tables::Table,
    transfer::{
        owners::grid_key,
        registered::panels::{hosts::digest, tables::program},
    },
};
use std::collections::{HashMap, HashSet};
#[cfg(test)]
mod tests;
const WINDOW:&str="Paired variant table. Both claims, generation, reconstruction, window properties and mapped visibility verified.";
const CHILD:&str="Ordered variant table column. Row ownership, generation, reconstruction, placement and viewer properties verified. Text checked by presence. Fade interpolation approximate.";
type Record<'a> = [&'a str; 8];
fn manifest(row: Record<'_>) -> Check<(Table, usize)> {
    let [role, host, cell, columns, width, types, _, _] = row;
    let valid = |s: &str| {
        !s.is_empty()
            && s.chars()
                .enumerate()
                .all(|(i, c)| c == '_' || c.is_ascii_alphabetic() || i > 0 && c.is_ascii_digit())
    };
    let columns: [String; 3] = columns
        .split(',')
        .map(|s| s.strip_suffix("[i0]").unwrap_or_default().into())
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "Expected three table columns")?;
    let width = width.parse::<usize>().map_err(|_| "Invalid table width")?;
    let headers = types.split(',').map(String::from).collect::<Vec<_>>();
    let (base, slot) = cell
        .strip_suffix(']')
        .and_then(|s| s.split_once('['))
        .ok_or("Malformed table alias")?;
    if role != "Dialog"
        || !valid(host)
        || !valid(base)
        || slot.parse::<usize>().is_err()
        || !(3..=30).contains(&width)
        || columns.iter().any(|s| !valid(s))
        || headers.len() > 8
        || headers
            .iter()
            .any(|s| !matches!(s.as_str(), "Image" | "Label"))
        || [host, base]
            .into_iter()
            .chain(columns.iter().map(String::as_str))
            .collect::<HashSet<_>>()
            .len()
            != 5
    {
        return Err(format!("Invalid table manifest {host}"));
    }
    Ok((
        Table {
            host: host.into(),
            alias: cell.into(),
            columns,
            headers,
        },
        width,
    ))
}
fn fields(rows: &[Record<'_>]) -> Check<HashMap<String, (&'static str, &'static str)>> {
    let mut result = HashMap::new();
    for &record in rows {
        let (table, _) = manifest(record)?;
        if result.insert(table.host, ("Dialog", WINDOW)).is_some() {
            return Err("Repeated table host".into());
        }
        for col in table.columns {
            if result
                .insert(format!("{col}[i0]"), ("Control", CHILD))
                .is_some()
            {
                return Err("Repeated table column".into());
            }
        }
    }
    Ok(result)
}
pub(super) fn promote(report: &mut [String]) -> Check<()> {
    let mut targets = fields(&rows_of::<8>(report, "TableShell51")?)?;
    for row in report {
        let mut words = row.splitn(4, '\t');
        if let (Some("Partial"), Some(kind), Some(path), Some(note)) =
            (words.next(), words.next(), words.next(), words.next())
        {
            if let Some((expected, reason)) = targets.remove(path) {
                if kind != expected
                    || !note.starts_with("AST registered instances. No reconstruction route.")
                {
                    return Err(format!("Unexpected table ownership {path}"));
                }
                *row = format!("Supported\t{kind}\t{path}\t{reason}");
            }
        }
    }
    if !targets.is_empty() {
        return Err("Missing variant table fields".into());
    }
    Ok(())
}
pub(super) fn verify(
    words: &[&str],
    rows: &[String],
    records: &[Record<'_>],
    index: &Bodies<'_>,
    passes: &Passes<'_>,
) -> Check<()> {
    if records.is_empty() {
        return Ok(());
    }
    let mut targets = fields(records)?;
    for line in rows {
        let mut row = line.splitn(4, '\t');
        if let (Some("Supported"), Some(kind), Some(path), Some(reason)) =
            (row.next(), row.next(), row.next(), row.next())
        {
            if (reason == CHILD || reason == WINDOW) && targets.remove(path) != Some((kind, reason))
            {
                return Err(format!("Unexpected table claim {path}"));
            }
        }
    }
    if !targets.is_empty() {
        return Err("Missing verified table fields".into());
    }
    once(words, galaxy!("TableCell51"))?;
    let seats = galaxy!("PanelSeats50");
    if super::super::workers::count(words, seats)?
        + super::super::workers::count(words, &routed(seats))?
        != 1
    {
        return Err("Invalid seat verifier for table".into());
    }
    let mut aliases = HashSet::new();
    for &rec in records {
        let (table, width) = manifest(rec)?;
        let host = &table.host;
        if !aliases.insert(table.alias.clone()) {
            return Err("Repeated table alias".into());
        }
        let (row_code, host_code) = program(&table, width);
        let key = binding_key(host, "Dialog");
        let name = format!("UMSP50_Shell{key}");
        let layout = format!("UMSP51_Table{key}");
        let body = definition(words, index, &name, 6)?;
        let controls = definition(words, index, &layout, 1)?;
        if digest(&row_code)? != rec[6]
            || digest(&host_code)? != rec[7]
            || stamp(body) != rec[7]
            || stamp(controls) != rec[6]
            || count(words, &layout) != 4
            || count(words, &name) != 6
        {
            return Err(format!("Modified table factory {host}"));
        }
        for (phase, block) in [
            &passes.save,
            &passes.check,
            &passes.prepare,
            &passes.prepare,
            &passes.post,
        ]
        .into_iter()
        .enumerate()
        {
            let code = guard(&key, phase);
            if super::super::workers::count(block, &code)?
                + super::super::workers::count(block, &routed(&code))?
                != 1
            {
                return Err(format!("Missing table phase {phase} for {host}"));
            }
        }
        let begin = once(&passes.prepare, &format!("{name}(2)"))?;
        let end = once(&passes.prepare, &format!("{name}(3)"))?;
        pair::linked(passes, body, host, &table.alias, begin, end)?;
        for (field, role) in [
            (table.host.clone(), "Dialog"),
            (table.alias.clone(), "Dialog"),
        ]
        .into_iter()
        .chain(
            table
                .columns
                .iter()
                .map(|c| (format!("{c}[i0]"), "Control")),
        ) {
            let prefix = format!("DirectClaim48\t{role}\t{field}\t");
            if rows.iter().filter(|r| r.starts_with(&prefix)).count() != 1 {
                return Err(format!("Missing table claim {field}"));
            }
            if role == "Dialog" {
                continue;
            }
            let key = grid_key(&field)?;
            for (save, block) in [(true, &passes.save), (false, &passes.prepare)] {
                let pos=once(block,&format!("i0=0;while(i0<{width}){{k={key};if(UMSL47_Owns(k,true,{field})){{UMSL47_Widget(k,{field},true,{save});}}else{{UMSL47_Widget(k,0,true,{save});}}i0+=1;}}"))?;
                if !save && !(begin < pos && pos < end) {
                    return Err(format!("Bad table repair order {field}"));
                }
            }
        }
    }
    Ok(())
}

// The game-side registration sites live in the editable include, outside
// the checkpoint adapter. A comment or a matching call in another file
// cannot supply a missing producer.
pub fn verify_includes<'a>(rows: &[String], files: impl IntoIterator<Item = &'a str>) -> Check<()> {
    let records = rows_of::<8>(rows, "TableShell51")?;
    if records.is_empty() {
        return Ok(());
    }
    let sources = files.into_iter().map(lex).collect::<Result<Vec<_>, _>>()?;
    for rec in records {
        let (t, _) = manifest(rec)?;
        let key = binding_key(&t.host, "Dialog");
        let peer = binding_key(&t.alias, "Dialog");
        let pair = format!(
            r#"{}=UMSL47_Claim("{key}",false,UMSL47_DialogLastCreated()); {}=UMSL47_Claim("{peer}",false,UMSL47_DialogLastCreated());"#,
            t.host, t.alias
        );
        let mut hits = 0;
        for words in &sources {
            if !words.contains(&t.host.as_str()) {
                continue;
            }
            hits += 1;
            let ends = super::endpoints(words)?;
            let pattern = lex(&pair)?;
            let mut modes = HashSet::new();
            for (i, p) in words.windows(pattern.len()).enumerate() {
                if p != pattern {
                    continue;
                }
                let mut from = i + pattern.len();
                let mut mode = 0;
                for (n, kind) in t.headers.iter().enumerate() {
                    let constructor = format!("libNtve_gf_CreateDialogItem{kind}");
                    let start = words[from..]
                        .iter()
                        .position(|v| v.contains("CreateDialogItem") || *v == "DialogCreate")
                        .ok_or("Missing table header")?
                        + from;
                    if words[start].trim_start_matches("UMSX_") != constructor
                        || words.get(start + 2) != Some(&t.host.as_str())
                    {
                        return Err("Wrong header constructor".into());
                    }
                    let call_end = ends[start + 1];
                    let which = if n == 0 {
                        if words.get(call_end + 4) == Some(&format!("\"{key}H1_0\"").as_str()) {
                            1
                        } else {
                            2
                        }
                    } else {
                        mode
                    };
                    let witness = format!(
                        r#";UMSL47_Claim("{key}H{which}_{n}",true,UMSL47_DialogControlLastCreated());"#
                    );
                    if !words[call_end + 1..].starts_with(&lex(&witness)?) {
                        return Err(format!("Missing table header {n}"));
                    }
                    from = call_end + 1 + lex(&witness)?.len();
                    mode = which;
                }
                if !modes.insert(mode) {
                    return Err("Repeated table mode".into());
                }
            }
            if modes.len() != 2 {
                return Err(format!("Missing table producer {}", t.host));
            }
        }
        if hits != 1 {
            return Err(format!("Invalid table include count for {}", t.host));
        }
    }
    Ok(())
}
