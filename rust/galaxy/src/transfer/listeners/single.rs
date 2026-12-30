//! Match single region subscriptions to one foreground registration, one
//! rollback worker and the exact checked call in each transfer phase.
use super::{
    closing, local,
    observation::{EVENT, WRAPPED},
    record, union,
};
use crate::{
    keys::binding_key,
    packed::{delimiters, positions, tokens, Words},
    presentation::{rewrite, Pass},
};
use std::collections::{BTreeSet, HashSet};

const OWNERS: [&str; 4] = [
    "UMS_AutoSave",
    "UMS_AutoCheckFields",
    "UMS_AutoPrepareFields",
    "UMS_AutoRestore",
];

#[derive(Default)]
struct Sites<'a> {
    files: Vec<Vec<&'a str>>,
    phases: [Option<(usize, usize, usize)>; 4],
}

impl<'a> Sites<'a> {
    fn collect(sources: &'a [String]) -> Result<Self, String> {
        let mut sites = Self::default();
        for src in sources {
            if !["UMSL50_IO", "UMSU50_IO", EVENT, "RegionAddRegion"]
                .iter()
                .any(|marker| src.contains(marker))
            {
                continue;
            }
            let words = tokens(src)?;
            let pairs = delimiters(&words)?;
            for (i, pair) in words.windows(2).enumerate() {
                if pair[1] != "(" {
                    continue;
                }
                let Some(id) = OWNERS.iter().position(|name| *name == pair[0]) else {
                    continue;
                };
                let start = pairs[i + 1] + 1;
                if words.get(start) == Some(&"{")
                    && sites.phases[id]
                        .replace((sites.files.len(), start + 1, pairs[start]))
                        .is_some()
                {
                    return Err(format!("Duplicate listener phase {}", pair[0]));
                }
            }
            sites.files.push(words);
        }
        Ok(sites)
    }

    fn count(&self, pat: Words) -> usize {
        self.files.iter().map(|w| positions(w, pat).count()).sum()
    }

    fn circle(&self, field: &str, circle: &super::Circle) -> Result<(), String> {
        let (index, callback, constructor, rows) = circle;
        let [_, radius, enter] = rows.first().map(Vec::as_slice).unwrap_or_default() else {
            return Err(format!("Missing circle sites for {field}"));
        };
        let wrapper = format!("UMSC47_Circle{index}");
        let helper = format!("UMSC47_IO{index}");
        let values = [
            ("id", index.to_string()),
            ("target", field.to_string()),
            ("callback", callback.to_string()),
            ("constructor", constructor.to_string()),
            ("radius", radius.to_string()),
            ("enter", enter.to_string()),
        ];
        let vars = values
            .iter()
            .map(|(k, v)| (*k, v.as_str()))
            .collect::<Vec<_>>();
        for body in [galaxy!("CircleRecord"), galaxy!("CircleReplay")] {
            let expected = rewrite(&crate::templates::render(body, &vars), Pass::Table)?;
            let mut proof = tokens(&expected)?;
            for w in &mut proof {
                *w = match *w {
                    EVENT => WRAPPED,
                    "TriggerDestroy" => "UMSX_TriggerDestroy",
                    _ => *w,
                };
            }
            if self.count(&proof) != 1 {
                return Err(format!("Unverified circle implementation {field}"));
            }
        }
        if self.count(&[&wrapper, "("]) != rows.len() + 1
            || self.count(&[&helper, "("]) != 5
            || self.count(&[EVENT, "(", field, ","]) != 0
            || self.count(&[WRAPPED, "(", field, ","]) != rows.len()
        {
            return Err(format!("Unexpected circle references {field}"));
        }
        let mut sites = std::collections::BTreeMap::new();
        for row in rows {
            let [center, r, e] = row.as_slice() else {
                return Err(format!("Invalid site {field}"));
            };
            if r != radius || e != enter {
                return Err(format!("Mixed circles {field}"));
            }
            let site = format!("{WRAPPED}({field},null,{wrapper}({center},{r}),{e});");
            *sites.entry(site).or_insert(0usize) += 1;
        }
        for (site, count) in sites {
            if self.count(&tokens(&site)?) != count {
                return Err(format!("Different circle operand or owner {field}"));
            }
        }
        for (phase, entry) in self.phases.iter().enumerate() {
            let (idx, start, end) =
                entry.ok_or_else(|| format!("Missing circle phase {}", OWNERS[phase]))?;
            let label = if phase == 1 {
                "Invalid circle subscriptions"
            } else {
                "Circle subscriptions"
            };
            let guard = closing::checked(&helper, phase as u8, &format!("{label} {field}"));
            if positions(&self.files[idx][start..end], &tokens(&guard)?).count() != 1 {
                return Err(format!(
                    "Missing circle validation {} in {}",
                    field, OWNERS[phase]
                ));
            }
        }
        Ok(())
    }

    fn validate(
        &self,
        field: &str,
        handler: &str,
        body: &str,
        is_union: bool,
    ) -> Result<(), String> {
        let expected = rewrite(body, Pass::Table)?;
        let mut proof = tokens(&expected)?;
        for word in &mut proof {
            *word = match *word {
                EVENT => WRAPPED,
                "TriggerDestroy" => "UMSX_TriggerDestroy",
                _ => *word,
            }
        }
        let helper = if is_union {
            format!("UMSU50_IO{}", binding_key(field, "region"))
        } else {
            format!("UMSL50_IO{}", binding_key(field, "bool"))
        };
        if self.count(&proof) != 1 || self.count(&[&helper, "("]) != 5 {
            return Err(format!("Invalid region listener replay {field}"));
        }
        if self.count(&[EVENT, "(", handler, ","]) != 0
            || self.count(&[WRAPPED, "(", handler, ","]) != 1
        {
            return Err(format!("Unexpected region registration for {handler}"));
        }
        let fields = BTreeSet::from([field.to_string()]);
        for (phase, entry) in self.phases.iter().enumerate() {
            let (idx, start, end) =
                entry.ok_or_else(|| format!("Missing listener phase {}", OWNERS[phase]))?;
            let call = closing::listeners(&fields, phase as u8, is_union);
            let block = &self.files[idx][start..end];
            if positions(block, &tokens(&call[0])?).count() != 1 {
                return Err(format!(
                    "Invalid listener transfer for {field} in {}",
                    OWNERS[phase]
                ));
            }
        }
        Ok(())
    }
}

pub fn verify(sources: &[String], rows: &[String]) -> Result<usize, String> {
    let entries: Vec<_> = rows
        .iter()
        .filter(|r| {
            r.starts_with("UnionListener50\t")
                || r.starts_with("LocalListener50\t")
                || r.starts_with("CircleEvents\t")
        })
        .collect();
    if entries.is_empty() {
        return Ok(0);
    }
    let sites = Sites::collect(sources)?;
    let mut owners = HashSet::new();
    for row in &entries {
        let parts: Vec<_> = row.split('\t').collect();
        if let ["CircleEvents", field, raw] = parts.as_slice() {
            let circle: super::Circle = serde_json::from_str(raw)
                .map_err(|_| format!("Invalid circle manifest {field}"))?;
            if !owners.insert(*field) {
                return Err(format!("Duplicate circle {field}"));
            }
            sites.circle(field, &circle)?;
            continue;
        }
        let [kind, field, handler, callback, rest @ ..] = parts.as_slice() else {
            return Err("Invalid listener entry".into());
        };
        if !owners.insert(*field) || !owners.insert(*handler) {
            return Err(format!("Conflicting region listener ownership {handler}"));
        }
        let (body, area, direction, shape) = match (*kind, rest) {
            ("UnionListener50", [direction, base, part]) => {
                let plan = (
                    handler.to_string(),
                    callback.to_string(),
                    direction.to_string(),
                    base.to_string(),
                    part.to_string(),
                );
                (union(field, &plan), field, direction, Some(*part))
            }
            ("LocalListener50", [area, direction]) => {
                let plan = (
                    handler.to_string(),
                    callback.to_string(),
                    area.to_string(),
                    direction.to_string(),
                );
                (local(field, &plan), area, direction, None)
            }
            _ => return Err(format!("Incomplete region listener {field}")),
        };
        let hook = format!("{WRAPPED}({handler},null,{area},{direction});");
        if !matches!(*direction, "true" | "false") || sites.count(&tokens(&hook)?) != 1 {
            return Err(format!("Invalid foreground region listener {handler}"));
        }
        if let Some(part) = shape {
            let tag = format!("Supported\tregion\t{area}\tOwned union.");
            if rows.iter().filter(|row| row.starts_with(&tag)).count() != 1 {
                return Err(format!("Missing union geometry proof {area}"));
            }
            let line = format!(
                "RegionAddRegion({area},{part});{hook}{}",
                record(area, handler)
            );
            let original = tokens(&line)?;
            // The vision pass may intercept the literal operand. Never replace
            // substrings in identifiers, comments or quoted arguments.
            let mut wrapped = original.clone();
            for w in &mut wrapped {
                *w = match *w {
                    "RegionRect" => "UMSR47_RegionRect",
                    "RegionCircle" => "UMSR47_RegionCircle",
                    _ => *w,
                }
            }
            let matches = sites.count(&original)
                + if original == wrapped {
                    0
                } else {
                    sites.count(&wrapped)
                };
            if matches != 1 {
                return Err(format!(
                    "Missing or repeated foreground region union {area}"
                ));
            }
        } else if sites.count(&tokens(&format!("{hook}{field}=false;"))?) != 1 {
            return Err(format!("Incorrect foreground rectangle listener {handler}"));
        }
        sites.validate(field, handler, &body, shape.is_some())?;
    }
    Ok(entries.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn correct_call_in_wrong_phase_is_rejected() {
        let mut chunks = vec![format!(
            "void Init(){{{WRAPPED}(gt,null,tmp,true);first=false;}}"
        )];
        let body = local(
            "first",
            &("gt".into(), "Enter".into(), "tmp".into(), "true".into()),
        );
        let body = rewrite(&body, Pass::Table)
            .unwrap()
            .replace("TriggerDestroy(", "UMSX_TriggerDestroy(")
            .replace(
                "TriggerAddEventUnitRegion(",
                "UMSX_TriggerAddEventUnitRegion(",
            );
        chunks.push(body);
        let names = BTreeSet::from(["first".to_string()]);
        for (i, name) in OWNERS.iter().enumerate() {
            let lines = closing::listeners(&names, i as u8, false);
            chunks.push(format!("void {name}(){{{}}}", lines[0]));
        }
        let rows = ["LocalListener50\tfirst\tgt\tEnter\ttmp\ttrue".into()];
        assert_eq!(verify(&chunks, &rows), Ok(1));
        chunks.push(format!("void Extra(){{{EVENT}(gt,null,tmp,true);}}"));
        assert!(verify(&chunks, &rows).is_err());
        chunks.pop();
        chunks[2] = chunks[2].replace(OWNERS[0], OWNERS[3]);
        chunks[5] = chunks[5].replace(OWNERS[3], OWNERS[0]);
        assert!(verify(&chunks, &rows).is_err());
    }
}
