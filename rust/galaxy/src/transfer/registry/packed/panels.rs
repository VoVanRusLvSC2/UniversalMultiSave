//! Cross-check packed repair code against the ownership ledger. Reconstruct
//! the iteration space from the save pass and require identical bounds on
//! prepare, both link passes, preflight and final seat readback.
mod pair;
pub mod tables;
use super::{
    calls::{endpoints, lex},
    workers::{rows_of, Bodies},
    CHECK, PREP, RESET, SAVE,
};
use crate::{
    keys::binding_key,
    transfer::{owners::grid_key, registered::panels::hosts::guard},
};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

type Check<T> = Result<T, String>;
type Children<'a> = HashMap<&'a str, Vec<(usize, &'a str)>>;
fn once(words: &[&str], code: &str) -> Check<usize> {
    let pattern = lex(code)?;
    let mut hits = words
        .windows(pattern.len())
        .enumerate()
        .filter(|(_, part)| *part == pattern);
    match (hits.next(), hits.next()) {
        (Some((offset, _)), None) => Ok(offset),
        _ => Err(format!("Missing or repeated panel operation {code}")),
    }
}
fn count(words: &[&str], name: &str) -> usize {
    words
        .windows(2)
        .filter(|pair| pair[0] == name && pair[1] == "(")
        .count()
}
fn normalize<'a>(index: &Bodies<'a>, name: &str) -> Check<Vec<&'a str>> {
    Ok(index
        .get(name)?
        .iter()
        .map(
            |&s| match s.strip_prefix("umsLocal_").map(|v| v.trim_end_matches('_')) {
                Some(k @ ("k" | "i0" | "i1")) => k,
                _ => s,
            },
        )
        .collect())
}
fn stamp(words: &[&str]) -> String {
    let mut hash = Sha256::new();
    for word in words {
        hash.update(word.as_bytes());
    }
    format!("{:x}", hash.finalize())
}
fn routed(text: &str) -> String {
    ["UMS.VerifyError", "UMS.Block"]
        .into_iter()
        .fold(text.to_owned(), |s, name| {
            s.replace(
                &format!("true,\"{name}\""),
                &format!("true,UMSX_TableKey(\"{name}\")"),
            )
        })
}
fn verify_runtime(words: &[&str]) -> Check<()> {
    let raw = [
        galaxy!("PanelRepair49"),
        galaxy!("PanelAudit50"),
        galaxy!("PanelSeats50"),
    ]
    .concat();
    let routed = routed(&raw);
    // Require one implementation, including in maps with data-table routing.
    if super::workers::count(words, &raw)? + super::workers::count(words, &routed)? != 1 {
        return Err("Modified panel repair runtime".into());
    }
    Ok(())
}

struct Passes<'a> {
    save: Vec<&'a str>,
    prepare: Vec<&'a str>,
    check: Vec<&'a str>,
    post: Vec<&'a str>,
}
impl<'a> Passes<'a> {
    fn load(index: &Bodies<'a>, targets: usize, roots: usize) -> Check<Self> {
        let save = normalize(index, SAVE)?;
        let prepare = normalize(index, RESET)?;
        let check = normalize(index, CHECK)?;
        let mut post = normalize(index, PREP)?;
        let end = once(&post, "UMSX_EndLayout();")?;
        post.drain(..end + 4);
        for block in [&save, &prepare] {
            if count(block, "UMSP49_Transfer") != targets - roots
                || count(block, "UMSP49_Root") != roots
                || count(block, "UMSP50_Index") != targets
            {
                return Err("Incomplete panel repair phases".into());
            }
        }
        if count(&check, "UMSP50_Record") != targets || count(&post, "UMSP50_Result") != targets {
            return Err("Incomplete panel validation".into());
        }
        Ok(Self {
            save,
            prepare,
            check,
            post,
        })
    }
    fn target(
        &self,
        path: &str,
        parent: &str,
        kind: &str,
        layout: Option<&str>,
        linked: bool,
    ) -> Check<usize> {
        let panel = layout.is_none();
        let owner = if panel {
            format!("\"{}\"", binding_key(parent, "Dialog"))
        } else {
            grid_key(parent)?
        };
        let root = if linked { owner.as_str() } else { "\"\"" };
        let key = grid_key(path)?;
        let args = if let Some(spec) = layout {
            format!("UMSP49_Transfer(k,{path},{owner},{parent},{kind},{spec},")
        } else {
            format!("UMSP49_Root(k,{path},{owner},{parent},")
        };
        let capture = format!("k={key};{args}true);");
        let pos = once(&self.save, &capture)?;
        let mut start = pos;
        let mut tail = String::new();
        for i in (0..path.matches('[').count()).rev() {
            let prefix = format!("i{i}=0;while(i{i}<");
            let pattern = lex(&prefix)?;
            let head = &self.save[..start];
            let offset = head
                .windows(pattern.len())
                .rposition(|w| w == pattern)
                .ok_or_else(|| format!("Missing capture loop {path}"))?;
            let size = &head[offset + pattern.len()..];
            if size.len() < 3 || !size.ends_with(&[")", "{"]) || size.contains(&";") {
                return Err(format!("Invalid capture loop {path}"));
            }
            start = offset;
            tail.push_str(&format!("i{i}+=1;}}"));
        }
        let prefix = self.save[start..pos].join(" ");
        let scoped = |words: &[&str], stmt: String| once(words, &format!("{prefix} {stmt} {tail}"));
        scoped(&self.save, capture)?;
        let order = scoped(&self.prepare, format!("k={key};{path}={args}false);"))?;
        let anchor = format!("UMSP50_Index({key},{path},{owner},{parent},{kind},{panel});");
        let before = self
            .save
            .iter()
            .position(|v| v.starts_with("UMSP49_"))
            .ok_or("Missing panel capture")?;
        let after = self
            .prepare
            .iter()
            .rposition(|v| v.starts_with("UMSP49_"))
            .ok_or("Missing panel restore")?;
        let link_end = once(&self.prepare, "UMSL47_LinkEnd(false);")?;
        scoped(&self.save[..before], anchor.clone())?;
        scoped(
            self.prepare
                .get(after..link_end)
                .ok_or("Late panel restore")?,
            anchor,
        )?;
        scoped(&self.check,format!("k={key};if(!UMSP50_Record(k,{root},{panel})||!UMSP50_Seats(k,0,{kind},true)){{return false;}}"))?;
        scoped(&self.post,format!("k={key};if(!UMSP50_Result(k,{path},{owner},{parent},{kind},{panel})||!UMSP50_Seats(k,{path},{kind},false)){{return false;}}"))?;
        Ok(order)
    }
}

fn definition<'a>(
    words: &'a [&'a str],
    index: &Bodies<'a>,
    name: &str,
    header: usize,
) -> Check<&'a [&'a str]> {
    let Some(Some((start, end))) = index.ranges.get(name) else {
        return Err(format!("Missing panel function {name}"));
    };
    let pos = words[..*start]
        .iter()
        .rposition(|v| *v == name)
        .ok_or("Missing panel declaration")?;
    if pos < header || words[pos - 1] != "bool" {
        return Err(format!("Invalid panel function {name}"));
    }
    Ok(&words[pos - header..=*end])
}
fn verify_hosts<'a>(
    words: &[&str],
    index: &Bodies<'_>,
    passes: &Passes<'_>,
    shells: &[[&'a str; 5]],
    parents: &HashMap<&str, &str>,
    closed: &HashSet<&str>,
) -> Check<HashMap<&'a str, &'a str>> {
    let mut hosts = HashMap::new();
    let mut names = HashSet::new();
    for &[role, host, cell, parent, digest] in shells {
        if role != "Dialog"
            || parents.get(parent) != Some(&host)
            || !names.insert(host)
            || hosts.insert(parent, host).is_some()
        {
            return Err(format!("Invalid panel host {host}"));
        }
        let key = binding_key(host, "Dialog");
        let name = format!("UMSP50_Shell{key}");
        let body = definition(words, index, &name, 6)?;
        if stamp(body) != digest || !super::calls::has(body, &format!("int aliasId={cell};"))? {
            return Err(format!("Modified panel factory {host}"));
        }
        for (phase, block) in [
            &passes.save,
            &passes.check,
            &passes.prepare,
            &passes.prepare,
            &passes.post,
        ]
        .iter()
        .enumerate()
        {
            let code = guard(&key, phase);
            let alt = routed(&code);
            if super::workers::count(block, &code)? + super::workers::count(block, &alt)? != 1 {
                return Err(format!("Missing panel host phase {phase} for {host}"));
            }
        }
        let prep = &passes.prepare;
        let before = once(prep, &format!("{name}(2)"))?;
        let after = once(prep, &format!("{name}(3)"))?;
        if closed.contains(parent) {
            pair::linked(passes, body, host, cell, before, after)?;
        }
        if !prep
            .iter()
            .position(|v| *v == "UMSP49_Root")
            .is_some_and(|p| before < p)
            || !prep
                .iter()
                .rposition(|v| *v == "UMSP49_Transfer")
                .is_some_and(|p| after > p)
        {
            return Err(format!("Unordered panel host {host}"));
        }
    }
    Ok(hosts)
}

fn grids(
    words: &[&str],
    index: &Bodies<'_>,
    rows: &[String],
    hosts: &HashMap<&str, &str>,
    children: &Children<'_>,
) -> Check<()> {
    let grids = rows_of::<5>(rows, "PanelRows50")?;
    if words
        .windows(2)
        .filter(|p| p[0] == "bool" && p[1].starts_with("UMSP50_Rows"))
        .count()
        != grids.len()
    {
        return Err("Missing or unexpected row inventory".into());
    }
    if !grids.is_empty() {
        once(words, galaxy!("PanelCells50"))?;
    }
    let mut covered = HashSet::new();
    let mut waits = HashSet::new();
    for row in rows {
        let mut parts = row.split('\t');
        match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some("WaitControl48"), _, Some(owner), Some(local)) => {
                waits.insert(format!("{owner}:{local}"));
            }
            (Some("Supported"), Some("Control"), Some(field), Some(note))
                if note.starts_with("Closed template row.") =>
            {
                covered.insert(field);
            }
            _ => {}
        }
    }
    let mut seen = HashSet::new();
    for [kind, root, paths, frames, digest] in grids {
        let host = hosts
            .get(root)
            .ok_or_else(|| format!("Missing template row host {root}"))?;
        let ordered = children.get(root).ok_or("Missing template row children")?;
        if kind != "Control"
            || !paths.split(',').eq(ordered.iter().map(|p| p.1))
            || !seen.insert(root)
        {
            return Err(format!("Misbound template row {root}"));
        }
        if frames != "-" && frames.split(',').any(|item| !waits.contains(item)) {
            return Err(format!("Missing template row frame {root}"));
        }
        let name = format!("UMSP50_Rows{}", binding_key(host, "Dialog"));
        let body = definition(words, index, &name, 1)?;
        if stamp(body) != digest || count(words, &name) != 2 {
            return Err(format!("Incomplete template row transfer {root}"));
        }
        once(words, &format!("!{name}(phase)"))?;
        for path in std::iter::once(root).chain(paths.split(',')) {
            if path != root && !seen.insert(path) {
                return Err(format!("Repeated template cell {path}"));
            }
            let key = format!("\"{}\"", binding_key(path, "Control"));
            if !body.contains(&key.as_str()) {
                return Err(format!("Missing template row key {path}"));
            }
        }
    }
    if covered != seen {
        return Err("Incomplete template row capability report".into());
    }
    Ok(())
}

pub fn verify(words: &[&str], rows: &[String]) -> Check<usize> {
    let entries = rows_of::<5>(rows, "PanelRepair49")?;
    let roots = rows_of::<3>(rows, "PanelRoot49")?;
    let shells = rows_of::<5>(rows, "PanelShell50")?;
    let tables = rows_of::<8>(rows, "TableShell51")?;
    if words
        .windows(2)
        .filter(|p| p[0] == "bool" && p[1].starts_with("UMSP51_Table"))
        .count()
        != tables.len()
        || (tables.is_empty()
            && (words.contains(&"UMSP51_Cell")
                || rows.iter().any(|r| {
                    r.contains("\tPaired variant table.")
                        || r.contains("\tOrdered variant table column.")
                })))
    {
        return Err("Table inventory mismatch".into());
    }
    if words
        .windows(2)
        .filter(|p| p[0] == "bool" && p[1].starts_with("UMSP50_New"))
        .count()
        != shells.len() + tables.len()
    {
        return Err("Panel shell inventory mismatch".into());
    }
    if entries.is_empty() {
        if words.contains(&"UMSP49_Transfer")
            || !roots.is_empty()
            || !shells.is_empty()
            || rows
                .iter()
                .any(|r| r.starts_with("PanelRows50\t") || r.contains("\tClosed template row."))
        {
            return Err("Unreported panel repair".into());
        }
        if tables.is_empty() {
            return Ok(0);
        }
    }
    let ends = endpoints(words)?;
    let index = Bodies::new(words, &ends);
    let passes = Passes::load(&index, entries.len() + roots.len(), roots.len())?;
    tables::verify(words, rows, &tables, &index, &passes)?;
    if entries.is_empty() {
        return Ok(tables.len());
    }
    verify_runtime(words)?;
    let claims: HashSet<_> = rows
        .iter()
        .filter(|r| {
            r.starts_with("DirectClaim48\tControl\t") || r.starts_with("BorrowedSlot48\tControl\t")
        })
        .filter_map(|r| r.split('\t').nth(2))
        .collect();
    let mut locations = Children::new();
    let parents: HashMap<_, _> = roots.iter().map(|r| (r[1], r[2])).collect();
    if parents.len() != roots.len() {
        return Err("Repeated panel root".into());
    }
    let mut seen = HashSet::new();
    for &[role, path, parent, kind, layout] in &entries {
        let suffix = kind
            .strip_prefix("c_triggerControlType")
            .unwrap_or_default();
        if role != "Control"
            || !seen.insert(path)
            || path == parent
            || !claims.contains(path)
            || !claims.contains(parent)
            || !matches!(suffix, "Image" | "Label")
            || (layout != "\"\""
                && layout != format!("\"TriggerDialogFrame/TriggerControl{suffix}Template\""))
        {
            return Err(format!("Invalid panel template {path}"));
        }
        let offset = passes.target(
            path,
            parent,
            kind,
            Some(layout),
            parents.contains_key(parent),
        )?;
        locations.entry(parent).or_default().push((offset, path));
    }
    for group in locations.values_mut() {
        group.sort();
    }
    let mut ordered = HashSet::new();
    for [role, parent, names] in rows_of::<3>(rows, "PanelOrder49")? {
        let group = locations.get(parent).ok_or("Missing ordered panel")?;
        if role != "Control"
            || !ordered.insert(parent)
            || group.len() < 2
            || !names.split(',').eq(group.iter().map(|p| p.1))
        {
            return Err(format!("Panel sibling order mismatch {parent}"));
        }
    }
    for [role, parent, host] in roots {
        let group = locations.get(parent).ok_or("Missing panel family")?;
        if role != "Control"
            || !claims.contains(parent)
            || host.is_empty()
            || !host
                .chars()
                .enumerate()
                .all(|(i, c)| c == '_' || c.is_alphabetic() || i > 0 && c.is_ascii_digit())
            || group.len() > 1 && !ordered.contains(parent)
        {
            return Err(format!("Invalid panel root {parent}"));
        }
        if passes.target(parent, host, "c_triggerControlTypePanel", None, false)? >= group[0].0 {
            return Err(format!("Late panel parent {parent}"));
        }
    }
    let closed: HashSet<_> = rows_of::<5>(rows, "PanelRows50")?
        .into_iter()
        .map(|r| r[1])
        .collect();
    let hosts = verify_hosts(words, &index, &passes, &shells, &parents, &closed)?;
    for line in rows {
        if let Some(dialog) = line.strip_prefix("Supported\tDialog\t") {
            let (path, reason) = dialog.split_once('\t').unwrap_or_default();
            if reason == HOST && !closed.iter().any(|root| hosts.get(root) == Some(&path)) {
                return Err(format!("Missing closed panel for {path}"));
            }
        }
    }
    grids(words, &index, rows, &hosts, &locations)?;
    Ok(entries.len() + tables.len())
}

const HOST:&str="Closed panel host. Generation, both references, ordered reconstruction, layout, flags and mapped visibility verified.";

/// Finalize only after checking the actual adapter, including every child
/// and wait binding. A separate alias array may have other unresolved cells.
pub fn finalize(lines: &[String], report: &mut [String]) -> Check<()> {
    let roots: HashSet<_> = rows_of::<5>(report, "PanelRows50")?
        .into_iter()
        .map(|r| r[1].to_owned())
        .collect();
    let has_tables = report.iter().any(|r| r.starts_with("TableShell51\t"));
    if roots.is_empty() && !has_tables {
        return Ok(());
    }
    let source = lines.join("\n");
    let words = lex(&source)?;
    if has_tables {
        let mut proposed = report.to_vec();
        tables::promote(&mut proposed)?;
        verify(&words, &proposed)?;
        report.clone_from_slice(&proposed);
    } else {
        verify(&words, report)?;
    }
    let hosts: HashSet<String> = rows_of::<5>(report, "PanelShell50")?
        .into_iter()
        .filter(|s| roots.contains(s[3]))
        .map(|s| s[1].to_owned())
        .collect();
    for row in report {
        let mut parts = row.splitn(4, '\t');
        if let (Some("Partial"), Some("Dialog"), Some(path), Some(_)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        {
            if hosts.contains(path) {
                *row = format!("Supported\tDialog\t{path}\t{HOST}");
            }
        }
    }
    Ok(())
}
