//! A click handler can copy the engine's last control ID without owning it.
//! Reading properties through that copy can target a destroyed or reused
//! widget. Keep the integer exactly, only if no script ever consumes it.
use super::{Output, Phase, Plan, Row};
use crate::packed::{delimiters, positions, tokens, Words};
use std::collections::{BTreeMap, BTreeSet};

const TAG: &str = "CursorCopy64\tControl\t";
const SLOT: &str = "\"UMS.Cursor64\"";
const SAVE: &str = galaxy!("CursorCopy64Save");
const APPLY: &str = galaxy!("CursorCopy64Apply");
const CHECK: &str = galaxy!("CursorCopy64Check");

#[derive(Default)]
struct Evidence {
    width: Option<usize>,
    writes: Vec<usize>,
    rejected: bool,
}
fn click_only(body: Words) -> bool {
    body.contains(&"EventDialogControl")
        && body.windows(2).all(|p| {
            p[1] != "("
                || !p[0].starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                || matches!(
                    p[0],
                    "if" | "for"
                        | "while"
                        | "EventDialogControl"
                        | "EventPlayer"
                        | "IntToText"
                        | "PlayerGroupAll"
                        | "DialogControlLastCreated"
                        | "UMSL47_DialogControlLastCreated"
                        | "libNtve_gf_SetDialogItemText"
                        | "UMSX_libNtve_gf_SetDialogItemText"
                )
        })
}

fn inspect(
    w: Words,
    candidates: &mut BTreeMap<String, Evidence>,
    skip: &[std::ops::Range<usize>],
) -> Result<(), String> {
    let pairs = delimiters(w)?;
    let mut end = 0;
    let mut body = None;
    let mut click = None;
    for (i, &word) in w.iter().enumerate() {
        if word == "{" && i >= end {
            end = pairs[i];
            body = (i > 0 && w[i - 1] == ")").then_some(i + 1..end);
            click = None;
        }
        let Some(e) = candidates.get_mut(word) else {
            continue;
        };
        if e.rejected || skip.iter().any(|r| r.contains(&i)) {
            continue;
        }
        if i >= end
            && i >= 4
            && w[i - 4..i - 2] == ["int", "["]
            && w[i - 1] == "]"
            && w.get(i + 1) == Some(&";")
            && (i == 4 || matches!(w[i - 5], ";" | "}"))
        {
            let width = w[i - 2].parse::<usize>().unwrap_or_default();
            e.rejected = width == 0 || e.width.replace(width).is_some();
            continue;
        }
        if i == 0 || i >= end || body.is_none() || !matches!(w[i - 1], ";" | "{" | "}") {
            e.rejected = true;
            continue;
        }
        match &w[i + 1..] {
            ["[", _, "]", "=", "c_invalidDialogControlId", ";", ..] => (),
            ["[", index, "]", "=", "DialogControlLastCreated" | "UMSL47_DialogControlLastCreated", "(", ")", ";", ..] =>
            {
                let Some(slot) = index.parse::<usize>().ok() else {
                    e.rejected = true;
                    continue;
                };
                if !*click.get_or_insert_with(|| body.clone().is_some_and(|r| click_only(&w[r]))) {
                    e.rejected = true;
                }
                e.writes.push(slot);
            }
            _ => e.rejected = true,
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Copy {
    width: usize,
    writes: Vec<usize>,
}
impl Evidence {
    fn finish(self) -> Option<Copy> {
        let width = self.width?;
        if self.rejected || self.writes.is_empty() || self.writes.iter().any(|&v| v >= width) {
            return None;
        }
        Some(Copy {
            width,
            writes: self.writes,
        })
    }
}
pub fn collect<'a>(
    paths: impl Iterator<Item = &'a str>,
    scripts: impl Iterator<Item = &'a str>,
) -> Result<BTreeMap<String, Copy>, String> {
    let mut names: BTreeMap<_, _> = paths
        .filter_map(|p| p.strip_suffix("[i0]"))
        .filter(|s| !s.is_empty() && s.chars().all(crate::word))
        .map(|s| (s.to_owned(), Evidence::default()))
        .collect();
    if !names.is_empty() {
        for src in scripts {
            inspect(
                &tokens(src.trim_start_matches('\u{feff}'))?,
                &mut names,
                &[],
            )?;
        }
    }
    Ok(names
        .into_iter()
        .filter_map(|(n, e)| Some((format!("{n}[i0]"), e.finish()?)))
        .collect())
}

impl Copy {
    fn note(&self, path: &str) -> String {
        let cells = self
            .writes
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",");
        format!("{TAG}{path}\t{}\t{cells}", self.width)
    }
    pub fn step(&self, row: &Row) -> Result<Output, String> {
        if row.kind != "Control"
            || row.field != row.path
            || row.axes != [("i0".into(), self.width.to_string())]
        {
            return Err(format!("Inconsistent cursor storage {}", row.path));
        }
        let mut out = Output::default();
        match row.phase {
            Phase::Save => {
                out.code = SAVE.replace("@field", &row.field);
                out.checks = row.begin();
                out.checks.extend(row.finish(CHECK)?);
                out.report.push(self.note(&row.path));
                out.report.push(format!("Supported\tControl\t{}\tWrite-only click cursor. Integer slots checked and restored without touching the referenced widgets.",row.path));
            }
            Phase::Prepare => out.code = APPLY.replace("@field", &row.field),
            Phase::Restore | Phase::Refresh => (),
        }
        Ok(out)
    }
}

pub(super) fn inside(
    words: Words,
    ends: &[usize],
    phase: &str,
    code: &str,
) -> Result<std::ops::Range<usize>, String> {
    let pat = tokens(code)?;
    let mut sites = positions(words, &pat);
    let at = sites
        .next()
        .ok_or_else(|| format!("Missing cursor transfer in {phase}"))?;
    let range = at..at + pat.len();
    if sites.next().is_some()
        || !positions(words, &[phase, "("]).any(|i| {
            let open = ends[i + 1] + 1;
            words.get(open) == Some(&"{") && open < at && range.end <= ends[open]
        })
    {
        return Err(format!("Duplicate or misplaced cursor transfer in {phase}"));
    }
    Ok(range)
}

pub fn verify<'a>(
    words: Words,
    rows: &[String],
    includes: impl Iterator<Item = &'a str>,
) -> Result<(), String> {
    let includes = includes.collect::<Vec<_>>();
    super::event_cursor::verify(words, rows, includes.iter().copied())?;
    let proofs = rows
        .iter()
        .filter(|s| s.starts_with(TAG))
        .collect::<Vec<_>>();
    // A user-facing string matching the suffix alone is not a storage access.
    let keys = positions(words, &["k", "+", SLOT]).count();
    if keys != 4 * proofs.len() {
        return Err(format!(
            "Missing or orphaned click cursor transfer ({} keys for {} proofs)",
            keys,
            proofs.len()
        ));
    }
    if proofs.is_empty() {
        return Ok(());
    }
    let ends = delimiters(words)?;
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let mut seen = BTreeSet::new();
    let mut all = words.to_vec();
    for file in includes {
        all.extend(tokens(file.trim_start_matches('\u{feff}'))?);
    }
    for proof in proofs {
        let cols = proof.split('\t').collect::<Vec<_>>();
        let [_, _, path, width, _] = cols.as_slice() else {
            return Err("Invalid cursor proof".into());
        };
        let root = path
            .strip_suffix("[i0]")
            .filter(|n| !n.is_empty() && n.chars().all(crate::word))
            .ok_or("Invalid cursor path")?;
        if !seen.insert(root)
            || !rows.iter().any(|s| {
                s.starts_with(&format!(
                    "Supported\tControl\t{path}\tWrite-only click cursor."
                ))
            })
        {
            return Err(format!("Inconsistent cursor proof {path}"));
        }
        let mut skip = vec![];
        for (phase, name, stmt) in [
            (Phase::Save, "UMS_AutoSave", SAVE),
            (Phase::Prepare, "UMS_AutoPrepareFields", APPLY),
            (Phase::Save, "UMS_AutoCheckFields", CHECK),
        ] {
            let row = plan.row(
                path,
                "Control",
                vec![("i0".into(), width.to_string())],
                phase,
            )?;
            let mut lines = row.begin();
            lines.extend(row.finish(&stmt.replace("@field", path))?);
            skip.push(inside(words, &ends, name, &lines.join("\n"))?);
        }
        let mut fields = BTreeMap::from([(root.to_owned(), Evidence::default())]);
        inspect(&all, &mut fields, &skip)?;
        if fields
            .remove(root)
            .and_then(Evidence::finish)
            .map(|p| p.note(path))
            .as_ref()
            != Some(proof)
        {
            return Err(format!("Unproved last-control copy {path}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIELD: &str = "memo[i0]";
    const SCRIPT: &str = r#"
    int[3] memo;
    void Init(){memo[j]=c_invalidDialogControlId;}
    bool Handle(){if(EventDialogControl()==button){memo[1]=DialogControlLastCreated();}return true;}"#;
    #[test]
    fn only_a_non_owning_assignment_is_safe() {
        let ok = |s: &str, t: &str| {
            collect([FIELD].into_iter(), [s, t].into_iter())
                .unwrap()
                .contains_key(FIELD)
        };
        assert!(ok(SCRIPT, "// read(memo[0])"));
        for code in [
            "int[3] memo;",
            "void f(){return memo[1];}",
            "void f(){link(memo);}",
            "void f(){memo[0]+=1;}",
            "void f(){x=memo[0]=c_invalidDialogControlId;}",
        ] {
            assert!(!ok(SCRIPT, code), "{code}");
        }
        for stmt in [
            "create();memo[1]",
            "DialogControlCreate(x,y);memo[1]",
            "memo[2+1]",
            "memo[3]",
            "memo[other]",
            "record.memo[1]",
        ] {
            assert!(!ok(&SCRIPT.replace("memo[1]", stmt), ""), "{stmt}");
        }
    }

    #[test]
    fn confirm_full_storage_and_reprove_in_packed_handlers() {
        let p = collect([FIELD].into_iter(), [SCRIPT].into_iter())
            .unwrap()
            .remove(FIELD)
            .unwrap();
        let mut code = SCRIPT.to_owned();
        let mut report = vec![];
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        for (phase, name) in [
            (Phase::Save, "UMS_AutoSave"),
            (Phase::Restore, "UMS_AutoRestore"),
            (Phase::Refresh, "UMS_AutoRefresh"),
            (Phase::Prepare, "UMS_AutoPrepareFields"),
        ] {
            let row = plan
                .row(FIELD, "Control", vec![("i0".into(), "3".into())], phase)
                .unwrap();
            let step = p.step(&row).unwrap();
            report.extend(step.report);
            if row.save() {
                code += &format!(
                    "bool UMS_AutoCheckFields(){{{} return true;}}",
                    step.checks.join("\n")
                );
            }
            if matches!(phase, Phase::Refresh | Phase::Restore) {
                assert!(step.code.is_empty());
                continue;
            }
            let mut lines = row.begin();
            lines.extend(row.finish(&step.code).unwrap());
            code += &format!("void {name}(){{{}}}", lines.join("\n"));
        }
        let check = |s: &str, inc: &str| verify(&tokens(s).unwrap(), &report, [inc].into_iter());
        check(&code, "").unwrap();
        check(
            &format!(r#"{code}void label(){{Print("UMS.Cursor64");}}"#),
            "",
        )
        .unwrap();
        assert!(check(&code, "void f(){call(memo[0]);}").is_err());
        for (a, b) in [
            ("UMS_AutoSave", "Wrong"),
            ("UMS_LoadInt", "Other"),
            ("i0<3", "i0<2"),
            ("memo[1]", "memo[2]"),
            ("BankKeyExists", "BankKeyIgnored"),
        ] {
            assert!(check(&code.replace(a, b), "").is_err(), "{a}");
        }
        assert!(verify(&tokens(&code).unwrap(), &[], std::iter::empty()).is_err());
    }
}
