//! Materialize controls whose reference would otherwise be overwritten.
//! Proof comes from Recovery, then every requested edit is checked against
//! the original translation unit and the complete unmodified include set.
use crate::{
    frames::{gui::Edit, registrations::patch},
    source::ScalarText,
    tokens,
};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

pub struct Caption {
    pub chain: Vec<String>,
    pub ordinal: String,
    pub decl: usize,
    pub stop: usize,
    pub image: bool,
    pub reset: Option<(String, usize)>,
    pub dependencies: Vec<String>,
}
pub struct Anchor {
    pub chain: Vec<String>,
    pub local: String,
    pub decl: usize,
    pub positions: Vec<usize>,
    pub repeated: Option<(usize, usize, String)>,
}
pub type Clear = (usize, String);
pub type Cell = (String, String, usize, Vec<(usize, usize)>, Vec<Clear>);
pub type Column = (String, usize, usize, Vec<usize>, Vec<Clear>);
pub type Member = (String, String, usize, usize, usize);
pub struct Group {
    pub chain: Vec<String>,
    pub decl: usize,
    pub stop: usize,
    pub parts: Vec<Member>,
}

#[derive(Default)]
pub struct Evidence {
    pub captions: Vec<Caption>,
    pub anchors: Vec<Anchor>,
    pub cells: Vec<Cell>,
    pub groups: Vec<Group>,
    pub columns: Vec<Column>,
    pub overwritten: Vec<(String, usize, usize)>,
}

pub fn relevant(text: &str) -> bool {
    text.matches("DialogControlLastCreated").nth(1).is_some()
        || text.contains("DialogControlSetPositionRelative")
        || (text.contains("DialogControlSetVisible")
            && text.contains("libNtve_gf_CreateDialogItem"))
        || (text.contains("DialogControlCreate")
            && text.contains("DialogSetImageVisible")
            && text.contains("Wait"))
}

fn id(role: &str, identity: &str) -> String {
    let digest = format!("{:x}", Sha256::digest(identity));
    format!("gv_ums{role}_{}", &digest[..16])
}
fn owner(chain: &[String]) -> Result<&str, String> {
    chain
        .first()
        .map(String::as_str)
        .ok_or_else(|| "Missing startup callback".into())
}
struct Source<'a> {
    sources: &'a [String],
    path: usize,
    len: usize,
    view: ScalarText<'a>,
}
impl Source<'_> {
    fn conflict(&self, key: &str, names: &[&str]) -> bool {
        self.sources.iter().enumerate().any(|(i, source)| {
            source.contains(key) || (i != self.path && names.iter().any(|n| source.contains(n)))
        })
    }
    fn semicolon(&self, pos: usize) -> bool {
        pos > 0 && pos <= self.len && self.view.slice(pos - 1, pos) == ";"
    }
    fn at(&self, pos: usize, name: &str) -> bool {
        pos <= self.len && self.view.slice(pos, self.len).starts_with(name)
    }
    fn range(&self, start: usize, end: usize) -> bool {
        start < end && self.semicolon(start) && self.semicolon(end)
    }

    fn captions(&self, rows: &[Caption], edits: &mut Vec<Edit>) -> Result<(), String> {
        let mut counts = HashMap::new();
        for row in rows {
            if let Some((parent, _)) = &row.reset {
                *counts.entry(parent).or_insert(0) += 1;
            }
        }
        for row in rows {
            if row
                .reset
                .as_ref()
                .is_some_and(|(parent, _)| counts[parent] != 1)
            {
                continue;
            }
            let identity = format!("{}#{}", owner(&row.chain)?, row.ordinal);
            let key = id(if row.image { "Overlay49" } else { "Caption48" }, &identity);
            let names: Vec<_> = row
                .chain
                .iter()
                .chain(&row.dependencies)
                .map(String::as_str)
                .collect();
            if self.conflict(&key, &names) {
                continue;
            }
            if !self.range(row.decl, row.stop) {
                return Err(format!("Bad startup caption span for {identity}"));
            }
            edits.push((row.decl, row.decl, format!(" int {key};")));
            if let Some((_, reset)) = row.reset {
                if reset <= row.decl || !self.semicolon(reset) {
                    return Err(format!("Bad startup background reset for {identity}"));
                }
                edits.push((reset, reset, format!(" {key} = c_invalidDialogControlId;")));
            }
            edits.push((
                row.stop,
                row.stop,
                format!(" {key} = DialogControlLastCreated();"),
            ));
        }
        Ok(())
    }

    fn anchors(&self, rows: &[Anchor], edits: &mut Vec<Edit>) -> Result<(), String> {
        let mut ordinals = HashMap::new();
        for row in rows {
            let callback = owner(&row.chain)?;
            let mut name = row.local.clone();
            if row.repeated.is_some() {
                // Disambiguate reuse of the same scratch variable by authored order.
                let ordinal = ordinals.entry((callback, &row.local)).or_insert(0);
                *ordinal += 1;
                name.push_str(&format!("#{ordinal}"));
            }
            let key = id("Anchor48", &format!("{callback}.{name}"));
            let chain: Vec<_> = row.chain.iter().map(String::as_str).collect();
            if self.conflict(&key, &chain) {
                continue;
            }
            let decl = row.decl;
            if let Some((stop, size, cursor)) = &row.repeated {
                if !self.range(decl, *stop)
                    || !(1..=256).contains(size)
                    || !matches!(
                        cursor.as_str(),
                        "IntLoopCurrent" | "IntLoopCurrentDeprecated"
                    )
                {
                    return Err(format!("Bad startup control loop for {name}"));
                }
                edits.push((decl, decl, format!(" int[{size}] {key};")));
                edits.push((
                    *stop,
                    *stop,
                    format!(" {key}[{cursor}()] = DialogControlLastCreated();"),
                ));
            } else {
                if !self.semicolon(decl)
                    || row.positions.is_empty()
                    || row
                        .positions
                        .iter()
                        .any(|&pos| pos <= decl || !self.at(pos, &name))
                {
                    return Err(format!("Bad startup control span for {name}"));
                }
                edits.push((decl, decl, format!(" int {key};")));
                edits.extend(
                    row.positions
                        .iter()
                        .map(|&pos| (pos, pos + name.chars().count(), key.clone())),
                );
            }
        }
        Ok(())
    }

    fn cells(&self, rows: &[Cell], edits: &mut Vec<Edit>) {
        for (name, slot, decl, spans, clears) in rows {
            let cell = format!("{name}[{slot}]");
            let key = id("Cell49", &cell);
            if self.conflict(&key, &[name])
                || !self.semicolon(*decl)
                || spans.is_empty()
                || spans.iter().any(|&(a, b)| {
                    a < *decl || a > b || b > self.len || self.view.slice(a, b) != cell
                })
                || clears.iter().any(|(end, _)| !self.semicolon(*end))
            {
                continue;
            }
            edits.push((*decl, *decl, format!(" int {key};")));
            edits.extend(spans.iter().map(|&(a, b)| (a, b, key.clone())));
            for (end, axis) in clears {
                edits.push((
                    *end,
                    *end,
                    format!(" if ({axis}=={slot}) {{ {key}=c_invalidDialogControlId; }}"),
                ));
            }
        }
    }

    fn group(&self, group: &Group, ordinal: usize, prior: &[Edit]) -> Result<Vec<Edit>, String> {
        let Group {
            chain,
            decl,
            stop,
            parts,
        } = group;
        let key = id("Layout50", &format!("{}#{ordinal}", owner(chain)?));
        let mut names: Vec<_> = chain.iter().map(String::as_str).collect();
        names.extend(
            parts
                .iter()
                .filter(|part| !part.1.is_empty())
                .map(|part| super::domains::root(&part.1)),
        );
        if self.conflict(&key, &names) {
            return Ok(vec![]);
        }
        if parts.is_empty() || !self.range(*decl, *stop) {
            return Err("Invalid layout group source range".into());
        }
        let host = format!("{key}_host");
        let mut decls = format!(" int {host};");
        let mut edits = vec![(
            *stop,
            *stop,
            format!(" {host} = DialogControlLastCreated();"),
        )];
        let (mut first, mut last) = (self.len, 0);
        for (n, (local, field, start, end, usage)) in parts.iter().enumerate() {
            if !(decl < start
                && start < end
                && end < stop
                && stop <= usage
                && self.at(*usage, local))
            {
                return Err("Invalid layout group member range".into());
            }
            let tokens = tokens(self.view.slice(*start, *end))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            if !tokens.iter().map(|t| t.text).eq([
                local.as_str(),
                "=",
                "DialogControlLastCreated",
                "(",
                ")",
                ";",
            ]) {
                return Err("Invalid layout group handle".into());
            }
            let width = local.chars().count();
            let target = if field.is_empty() {
                let name = format!("{key}_{n}");
                decls.push_str(&format!(" int {name};"));
                edits.push((*start, start + width, name.clone()));
                name
            } else {
                // Remove the redundant write token by token. Preserve comments.
                edits.extend(
                    tokens
                        .iter()
                        .map(|t| (start + t.start, start + t.end, String::new())),
                );
                field.clone()
            };
            edits.push((*usage, usage + width, target));
            first = first.min(*start);
            last = last.max(usage + width);
        }
        if prior.iter().any(|e| (first..=last).contains(&e.0)) {
            return Ok(vec![]);
        }
        edits.push((*decl, *decl, decls));
        Ok(edits)
    }

    fn columns(&self, rows: &[Column], edits: &mut Vec<Edit>) -> Result<(), String> {
        let prior = edits.len();
        for (field, width, decl, positions, clears) in rows {
            let prefix = id("Column50", field) + "_";
            if self.conflict(&prefix, &[field]) {
                continue;
            }
            if positions.is_empty()
                || !(1..=256).contains(width)
                || !self.at(*decl, "int")
                || positions.windows(2).any(|p| p[0] >= p[1])
                || positions
                    .iter()
                    .any(|&pos| pos <= *decl || !self.at(pos, field))
                || clears.iter().any(|(pos, _)| !self.semicolon(*pos))
            {
                return Err(format!("Bad player-loop control spans for {field}"));
            }
            if positions
                .iter()
                .any(|pos| edits[..prior].iter().any(|(a, b, _)| a <= pos && pos <= b))
            {
                continue;
            }
            let names: Vec<_> = (0..positions.len())
                .map(|n| format!("{prefix}{n}"))
                .collect();
            edits.push((
                *decl,
                *decl,
                names
                    .iter()
                    .map(|name| format!("int[{width}] {name}; "))
                    .collect(),
            ));
            for (&pos, name) in positions.iter().zip(&names) {
                edits.push((pos, pos + field.chars().count(), name.clone()));
            }
            for (end, axis) in clears {
                edits.push((
                    *end,
                    *end,
                    names
                        .iter()
                        .map(|n| format!(" {n}[{axis}]=c_invalidDialogControlId;"))
                        .collect(),
                ));
            }
        }
        Ok(())
    }
}

pub fn retain(sources: &[String], path: usize, facts: &Evidence) -> Result<Option<String>, String> {
    let source = sources.get(path).ok_or("Unknown control source")?;
    let unit = Source {
        sources,
        path,
        len: source.chars().count(),
        view: ScalarText::new(source),
    };
    let mut edits = vec![];
    unit.captions(&facts.captions, &mut edits)?;
    unit.anchors(&facts.anchors, &mut edits)?;
    unit.cells(&facts.cells, &mut edits);
    let prior = edits.len();
    for (ordinal, group) in facts.groups.iter().enumerate() {
        edits.extend(unit.group(group, ordinal, &edits[..prior])?);
    }
    unit.columns(&facts.columns, &mut edits)?;
    for (field, decl, offset) in &facts.overwritten {
        let key = id("Retained48", field);
        if unit.conflict(&key, &[field]) {
            continue;
        }
        if !unit.semicolon(*decl) || decl >= offset || !unit.at(*offset, field) {
            return Err(format!("Bad overwritten control span for {field}"));
        }
        edits.push((*decl, *decl, format!(" int {key};")));
        edits.push((*offset, offset + field.chars().count(), key));
    }
    if edits.is_empty() {
        return Ok(None);
    }
    edits.sort_unstable();
    patch(source, edits).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_cells_and_stale_offsets_are_never_rewritten() {
        let text = "/* 🚀 */ int label; void f(){label=DialogControlLastCreated();}";
        let decl = text.split_once(';').unwrap().0.chars().count() + 1;
        let offset = text.split_once("label=").unwrap().0.chars().count();
        let mut sources = vec![text.to_string()];
        let mut proof = Evidence {
            overwritten: vec![("label".into(), decl, offset)],
            ..Default::default()
        };
        let result = retain(&sources, 0, &proof).unwrap().unwrap();
        assert!(result.starts_with("/* 🚀 */ int label; int gv_umsRetained48_"));
        assert!(result.ends_with("=DialogControlLastCreated();}"));
        sources.push("void use(){Click(label);}".into());
        assert_eq!(retain(&sources, 0, &proof), Ok(None));
        sources.pop();
        proof.overwritten[0].2 += 1;
        assert!(retain(&sources, 0, &proof).is_err());
    }
    #[test]
    fn overlay_reset_requires_one_writer_per_parent() {
        let caption = || Caption {
            chain: vec!["Create".into()],
            ordinal: "one".into(),
            decl: 6,
            stop: 16,
            image: true,
            reset: Some(("panel".into(), 11)),
            dependencies: vec![],
        };
        let sources = vec!["int p; x=0; f();".into()];
        let mut proof = Evidence {
            captions: vec![caption(), caption()],
            ..Default::default()
        };
        assert_eq!(retain(&sources, 0, &proof), Ok(None));
        proof.captions.pop();
        assert!(retain(&sources, 0, &proof)
            .unwrap()
            .unwrap()
            .contains("c_invalidDialogControlId;"));
    }
}
