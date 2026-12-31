//! Link placement mutations to the *field* which owns them. A manifest entry
//! alone proves neither the set of writers nor an undo for an absent override.
use crate::{
    keys::binding_key,
    packed::{delimiters, positions, tokens, Words},
    transfer::pipeline::Field,
};
use std::collections::{BTreeMap, BTreeSet};

mod tints;
pub use tints::{record_code, Code as RecordCode, ANIMATION};

type Ids = BTreeSet<i32>;

const TAG: &str = "PlacementField51\tdoodad\t";

fn baseline(report: &str) -> Ids {
    report
        .lines()
        .find_map(|r| r.strip_prefix("DoodadHeight50\t"))
        .and_then(|r| r.split_once('\t'))
        .map(|(_, coords)| {
            coords
                .split(',')
                .filter_map(|pair| {
                    let (id, z) = pair.split_once(':')?;
                    super::coordinate(z).then(|| id.parse().ok()).flatten()
                })
                .collect()
        })
        .unwrap_or_default()
}

struct View<'a> {
    w: Words<'a>,
    pairs: Vec<usize>,
    // Subtrees emitted by the placement journal are checked verbatim by
    // packed::verify. Their own lookups aren't independent map writers.
    journal: Vec<bool>,
}

impl<'a> View<'a> {
    fn new(w: Words<'a>) -> Result<Self, String> {
        let pairs = delimiters(w)?;
        let mut journal = vec![false; w.len()];
        for (i, &name) in w.iter().enumerate() {
            if !matches!(
                name,
                "UMSD47_Key"
                    | "UMSD47_One"
                    | "UMSD50_Valid"
                    | "UMSD47_Position"
                    | "UMS47_doodadKey"
                    | "UMS47_doodadLoad"
            ) || w.get(i + 1) != Some(&"(")
            {
                continue;
            }
            let start = pairs[i + 1] + 1;
            if w.get(start) == Some(&"{") {
                journal[start..=pairs[start]].fill(true);
            }
        }
        Ok(Self { w, pairs, journal })
    }

    /// Require one declared path. The array index may vary, but passing
    /// the record or a parent by reference invalidates the entire proof.
    fn height(&self, path: &str, skip: &[std::ops::Range<usize>]) -> Option<(Ids, usize)> {
        let want = tokens(path).ok()?;
        let root = *want.first()?;
        let w = self.w;
        let mut fields = Ids::new();
        let mut declarations = 0;
        let mut actions = 0;
        let mut writes = BTreeSet::new();
        for (i, &word) in w.iter().enumerate() {
            if word != root || skip.iter().any(|r| r.contains(&i)) {
                continue;
            }
            if i > 0 && w[i - 1] == "." {
                return None;
            }
            if w.get(i + 1) == Some(&";")
                && i > 0
                && w[i - 1].starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
                && w[i - 1] != "return"
            {
                declarations += 1;
                continue;
            }
            let mut j = i + 1;
            let mut k = 1;
            while k < want.len() {
                match want[k] {
                    "." => {
                        if w.get(j) != Some(&".") {
                            return None;
                        }
                        if w.get(j + 1) != want.get(k + 1) {
                            break;
                        }
                        j += 2;
                        k += 2;
                    }
                    "[" if w.get(j) == Some(&"[") && want.get(k + 2) == Some(&"]") => {
                        j = self.pairs[j] + 1;
                        k += 3;
                    }
                    _ => return None,
                }
            }
            if k != want.len() {
                continue;
            } // different record member
            if j >= w.len() {
                return None;
            }
            match w[j] {
                "=" if i > 0 && matches!(w[i - 1], ";" | "{" | "}") => {
                    let ["=", "DoodadFromId", "(", n, ")", ";", ..] = w[j..] else {
                        return None;
                    };
                    let id = n.parse::<i32>().ok()?;
                    if id <= 0 || n != id.to_string() {
                        return None;
                    }
                    fields.insert(id);
                    writes.insert(j + 1);
                }
                "," if i >= 2
                    && w[i - 2..i] == ["UMSD47_Height", "("]
                    && w.get(self.pairs[i - 1] + 1) == Some(&";") =>
                {
                    actions += 1
                }
                _ => return None,
            }
        }
        if declarations != 1 || fields.is_empty() || actions == 0 {
            return None;
        }
        // No second handle, variable placement lookup or unobserved action
        // may target the same ID. Fail closed even for read-only aliases.
        for (i, &name) in w.iter().enumerate() {
            if name != "DoodadFromId" || self.journal[i] || writes.contains(&i) {
                continue;
            }
            let ["DoodadFromId", "(", n, ")", ..] = w[i..] else {
                return None;
            };
            if fields.contains(&n.parse().ok()?) {
                return None;
            }
        }
        Some((fields, actions))
    }
}

fn describe(path: &str, width: &str, ids: &Ids, actions: usize) -> String {
    let keys = ids.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    format!("{TAG}{path}\t{width}\t{keys}\t{actions}")
}

/// The reference codec transfers every slot, including unused/null cells.
/// Restrict the contract to a single dense axis with a constant bound.
pub fn collect<'a>(
    fields: &[Field],
    report: &str,
    sources: impl Iterator<Item = &'a str>,
) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    let defaults = baseline(report);
    let tint = report.lines().any(|r| r.starts_with("DoodadTint50\t"));
    let animated = report.lines().any(|r| {
        r.strip_prefix("DoodadJournal50\t")
            .and_then(|n| n.parse::<usize>().ok())
            .is_some_and(|n| n > 0)
    });
    if defaults.is_empty() && !tint && !animated {
        return result;
    }
    let sources = sources.collect::<Vec<_>>().join("\n");
    let Ok(words) = tokens(&sources) else {
        return result;
    };
    let Ok(view) = View::new(&words) else {
        return result;
    };
    for field in fields.iter().filter(|f| f.kind == "doodad") {
        let [(axis, width)] = field.axes.as_slice() else {
            continue;
        };
        if axis != "i0"
            || !field.path.contains("[i0]")
            || !width.parse::<usize>().is_ok_and(|n| n > 0)
        {
            continue;
        }
        if let Some(receipt) = view.record(&field.path, width, &[]) {
            if (tint && receipt.starts_with(tints::TAG))
                || (animated && receipt.starts_with(ANIMATION))
            {
                result.insert(field.path.clone(), receipt);
                continue;
            }
        }
        if let Some((ids, actions)) = view.height(&field.path, &[]) {
            if ids.is_subset(&defaults) {
                result.insert(
                    field.path.clone(),
                    describe(&field.path, width, &ids, actions),
                );
            }
        }
    }
    result
}

fn once(words: Words, raw: &str) -> Result<std::ops::Range<usize>, String> {
    let needle = tokens(raw)?;
    let mut at = positions(words, &needle);
    let pos = at
        .next()
        .filter(|_| at.next().is_none())
        .ok_or("Missing or repeated placement transfer")?;
    Ok(pos..pos + needle.len())
}

/// Check the emitted bank key, array extent, binding, nulls and readback
/// independently on the linked script and the packed archive.
pub fn verify<'a>(
    words: Words<'a>,
    rows: &[String],
    includes: impl Iterator<Item = &'a str>,
) -> Result<(), String> {
    let paths: BTreeSet<_> = rows
        .iter()
        .filter_map(|line| {
            line.strip_prefix("Supported\tdoodad\t")?
                .split_once('\t')
                .map(|p| p.0)
        })
        .collect();
    let receipts: Vec<_> = rows
        .iter()
        .filter(|r| r.starts_with(TAG) || r.starts_with(tints::TAG) || r.starts_with(ANIMATION))
        .collect();
    let tints = receipts
        .iter()
        .filter(|s| s.starts_with(tints::TAG))
        .count();
    let helpers = words
        .windows(2)
        .filter(|p| p[0].starts_with("UMSF52_Tint") && p[1] == "(")
        .count();
    let animation_calls = words
        .windows(2)
        .filter(|p| p[0].starts_with("UMSF56_Anim") && !p[0].ends_with("Slot") && p[1] == "(")
        .count();
    let animated = receipts.iter().filter(|s| s.starts_with(ANIMATION)).count();
    if animation_calls != 4 * animated
        || (animated > 0 && !rows.iter().any(|s| s.starts_with("DoodadJournal50\t")))
    {
        return Err("Missing or orphaned animation checks".into());
    }
    if helpers != 4 * tints {
        return Err("Missing or orphaned tint checks".into());
    }
    if paths.is_empty() && receipts.is_empty() {
        return Ok(());
    }
    if paths.len() != receipts.len() {
        return Err("Missing doodad field evidence".into());
    }
    let mut seen = BTreeSet::new();
    let mut all = words.to_vec();
    for text in includes {
        all.extend(tokens(text.trim_start_matches('\u{feff}'))?);
    }
    let view = View::new(&all)?;
    let defaults = baseline(&rows.join("\n"));
    let mut has_height = false;
    let tint = rows.iter().any(|r| r.starts_with("DoodadTint50\t"));
    for row in receipts {
        let cols = row.split('\t').collect::<Vec<_>>();
        let [_, _, path, width, ..] = cols.as_slice() else {
            return Err("Invalid placement receipt".into());
        };
        let valid_width = if row.starts_with(ANIMATION) {
            cols.len() == 8
        } else if row.starts_with(tints::TAG) {
            matches!(cols.len(), 7 | 8)
        } else {
            cols.len() == 6
        };
        if !valid_width
            || !seen.insert(*path)
            || !paths.contains(*path)
            || !width.parse::<usize>().is_ok_and(|n| n > 0)
        {
            return Err("Invalid placement field".into());
        }
        let key = binding_key(path, "doodad");
        let body = |action: &str| {
            format!(
                r#"i0=0; while(i0<{width}) {{ k="{key}"+"_"+IntToString(i0); {action} i0+=1; }}"#
            )
        };
        let save = once(words, &body(&format!("UMS47_doodadSave(k,{path});")))?;
        let load = once(
            words,
            &body(
                &galaxy!("ReferenceRestore50")
                    .replace("@type", "doodad")
                    .replace("@field", path),
            ),
        )?;
        once(
            words,
            &body(
                r#"if (!UMS47_doodadValid(k)) { DataTableSetString(true,"UMS.Block","Invalid doodad reference "+k); return false; }"#,
            ),
        )?;
        let ids = if let Some(code) = record_code(row)? {
            if !tint && row.starts_with(tints::TAG) {
                return Err("Missing tint journal".into());
            }
            tints::verify(&view, words, row, code, path, width, [save, load])?
        } else {
            has_height = true;
            let (ids, actions) = view
                .height(path, &[save, load])
                .ok_or_else(|| format!("Untracked placed object use {path}"))?;
            if !ids.is_subset(&defaults) || describe(path, width, &ids, actions) != *row {
                return Err(format!("Inconsistent placement field {path}"));
            }
            ids
        };
        for id in ids {
            let code = format!("DoodadFromId({id})");
            let lookup = tokens(&code)?;
            let mut keys = positions(words, &lookup).filter_map(|i| {
                if i < 4 || words[i - 4..i] != ["if", "(", "value", "=="] {
                    return None;
                }
                let [")", "{", "return", key, ";", "}", ..] = words[i + lookup.len()..] else {
                    return None;
                };
                key.parse::<usize>().ok()
            });
            let n = keys
                .next()
                .filter(|n| *n > 0 && keys.next().is_none())
                .ok_or("Missing placed identity")?;
            once(
                words,
                &format!("if(key=={n}) {{ return DoodadFromId({id}); }}"),
            )?;
            once(words, &format!("UMSD47_One({id},save);"))?;
        }
    }
    if has_height {
        once(words, galaxy!("DoodadHeightCheck51"))?;
    }
    once(words, "UMSD47_IO(true);")?;
    once(words, "UMSD47_IO(false);")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIELD: &str = "state.walls[i0].door";
    const SCRIPT: &str = r#"storage state;
        void init(){
            state.walls[2].door=DoodadFromId(23);
            state.walls[4].door=DoodadFromId(31);
            state.walls[2].count=3;
        }
        void set(int i){ UMSD47_Height(state.walls[idx[i]].door,0.0); }
    "#;
    const REPORT: &str = "DoodadHeight50\t-\t23:0,31:-9.75";
    fn derive(other: &str, report: &str) -> Option<String> {
        let fields = [Field {
            kind: "doodad".into(),
            path: FIELD.into(),
            axes: vec![("i0".into(), "5".into())],
        }];
        collect(&fields, report, [SCRIPT, other].into_iter()).remove(FIELD)
    }

    #[test]
    fn joins_literal_origins_to_every_height_site() {
        assert_eq!(
            derive("", REPORT).unwrap(),
            format!("{TAG}{FIELD}\t5\t23,31\t1")
        );
        assert!(derive("void other(){int v=0;}", "DoodadHeight50\t-\t23:0").is_none());
        for use_site in [
            "borrow(state.walls[i]);",
            "borrow(state);",
            "expose(state.walls[i].door);",
            "state.walls[i].door=unknown;",
            "effect(DoodadFromId(31));",
            "effect(DoodadFromId(index));",
            "UMSD47_Animation(state.walls[i].door,1);",
        ] {
            assert!(
                derive(&format!("void lib(){{{use_site}}}"), REPORT).is_none(),
                "{use_site}"
            );
        }
    }

    #[test]
    fn changing_a_single_axis_or_identity_rejects_the_packed_claim() {
        let receipt = derive("", REPORT).unwrap();
        let rows = [
            receipt,
            REPORT.to_owned(),
            format!("Supported\tdoodad\t{FIELD}\tverified"),
        ];
        let key = binding_key(FIELD, "doodad");
        let body = |action: &str| {
            format!(r#"i0=0; while(i0<5) {{ k="{key}"+"_"+IntToString(i0); {action} i0+=1; }}"#)
        };
        let mut code = SCRIPT.to_owned();
        code += &body(&format!("UMS47_doodadSave(k,{FIELD});"));
        code += &body(
            &galaxy!("ReferenceRestore50")
                .replace("@type", "doodad")
                .replace("@field", FIELD),
        );
        code += &body(
            r#"if (!UMS47_doodadValid(k)) { DataTableSetString(true,"UMS.Block","Invalid doodad reference "+k); return false; }"#,
        );
        code += r#"int UMS47_doodadKey(doodad value){if(value==DoodadFromId(23)){return 1;}if(value==DoodadFromId(31)){return 2;}}
            doodad UMS47_doodadLoad(){if(key==1){return DoodadFromId(23);}if(key==2){return DoodadFromId(31);}}
            UMSD47_One(23,save);UMSD47_One(31,save);UMSD47_IO(true);UMSD47_IO(false);"#;
        code += galaxy!("DoodadHeightCheck51");
        let check = |s: &str| verify(&tokens(s).unwrap(), &rows, std::iter::empty());
        check(&code).unwrap();
        for (old, new) in [
            ("i0<5", "i0<4"),
            ("key==2", "key==3"),
            ("UMS47_doodadMatches", "other"),
            ("UMSD47_One(31,save);", ""),
            ("UMSD47_IO(false);", ""),
            ("DataTableGetFixed", "fake"),
        ] {
            assert!(check(&code.replacen(old, new, 1)).is_err(), "{old}");
        }
    }
}
