//! Independent verification of indexed controls. Match Galaxy tokens
//! inside the correct binding and phase, never substrings of user strings.
use super::{
    calls::{endpoints, lex},
    key, CHECK, PREP, RESET, SAVE,
};
use std::collections::{HashMap, HashSet};

struct Field<'a> {
    path: &'a str,
    parent: &'a str,
    constructor: &'a str,
    inputs: Vec<&'a str>,
    image: bool,
}
#[derive(Default)]
struct Plan<'a> {
    fields: HashMap<String, Field<'a>>,
    siblings: HashMap<&'a str, Vec<&'a str>>,
}

fn locate(words: &[&str], code: &str) -> Result<Option<usize>, String> {
    let needle = lex(code)?;
    if needle.is_empty() {
        return Err("Empty UI witness".into());
    }
    Ok(words
        .windows(needle.len())
        .position(|slice| slice == needle))
}
fn has(words: &[&str], code: &str) -> Result<bool, String> {
    Ok(locate(words, code)?.is_some())
}

impl<'a> Plan<'a> {
    fn parse(rows: &'a [String]) -> Result<Self, String> {
        let mut plan = Self::default();
        for row in rows.iter().filter(|r| r.starts_with("IndexedWidget48\t")) {
            let cells: Vec<_> = row.split('\t').collect();
            let [_, path, parent, constructor, inputs] = cells.as_slice() else {
                return Err("Malformed indexed UI route".into());
            };
            let kind = if *parent == "-" { "Dialog" } else { "Control" };
            let field = Field {
                path,
                parent,
                constructor,
                inputs: inputs.split(',').collect(),
                image: false,
            };
            if plan.fields.insert(key(path, kind), field).is_some() {
                return Err(format!("Duplicate indexed UI route for {path}"));
            }
            if *parent != "-" {
                plan.siblings.entry(parent).or_default().push(path);
            }
        }
        for row in rows
            .iter()
            .filter(|r| r.starts_with("IndexedImageCheck49\t"))
        {
            let cells: Vec<_> = row.split('\t').collect();
            let [_, "Control", path, "fixed" | "fade"] = cells.as_slice() else {
                return Err("Invalid indexed image route".into());
            };
            let Some(field) = plan.fields.get_mut(&key(path, "Control")) else {
                return Err(format!("Invalid indexed image route for {path}"));
            };
            if field.image || field.constructor != "libNtve_gf_CreateDialogItemImage" {
                return Err(format!("Invalid indexed image route for {path}"));
            }
            field.image = true;
        }
        Ok(plan)
    }
}

fn stacking(
    before: &[&str],
    after: &[&str],
    path: &str,
    siblings: &[&str],
    prefix: &str,
) -> Result<(), String> {
    if siblings.len() < 2 {
        return Ok(());
    }
    let marker = format!(r#""UMS49.repair."+{prefix}+"_"+IntToString(i0)"#);
    for value in [marker.clone(), format!("UMSX_TableKey({marker})")] {
        let clear = format!("DataTableValueRemove(true,{value})");
        let starts = if siblings.first() == Some(&path) {
            has(before, &clear)?
        } else {
            has(before, &format!("if(DataTableValueExists(true,{value})&&"))?
                && has(before, &format!("UMSL47_DialogControlDestroy({path})"))?
        };
        let finish = if siblings.last() == Some(&path) {
            clear
        } else {
            format!("DataTableSetBool(true,{value},true)")
        };
        if starts && has(after, &finish)? {
            return Ok(());
        }
    }
    Err(format!("Incorrect sibling repair route for {path}"))
}

impl Field<'_> {
    fn check(&self, phase: &str, section: &[&str], plan: &Plan<'_>) -> Result<(), String> {
        let (path, parent) = (self.path, self.parent);
        if self.image {
            let check = match phase {
                SAVE => format!("UMSL48_CheckArtwork(k,{path})"),
                CHECK => "!UMSL48_HasArtwork(k)".into(),
                PREP => format!("UMSX_CheckStock47(k,{path});UMSX_CheckStartupImage47(k,{path})"),
                _ => String::new(),
            };
            if !check.is_empty() && !has(section, &check)? {
                return Err(format!(
                    "Missing indexed image checks for {path} in {phase}"
                ));
            }
        }
        if phase == RESET && parent != "-" {
            let prefix = key(parent, "Dialog");
            let call = format!("{}({parent},", self.constructor);
            // The packer instruments NativeLib creators with an exact UMSX_
            // wrapper. A suffix match would also accept unrelated functions.
            let start = locate(section, &call)?
                .or(locate(section, &format!("UMSX_{call}"))?)
                .ok_or_else(|| format!("Missing generation guard for {path}"))?;
            let (before, after) = section.split_at(start);
            stacking(before, after, path, &plan.siblings[parent], &prefix)?;
            if !has(
                before,
                &format!(r#"UMSL47_Owns({prefix}+"_"+IntToString(i0),false,{parent})"#),
            )? {
                return Err(format!("Missing generation guard for {path}"));
            }
            if !has(after, &format!("UMSL47_ChildLive({path},{parent})"))? {
                return Err(format!("Missing child check for {path}"));
            }
        }
        if matches!(phase, CHECK | RESET) {
            for (marker, guard, load) in [
                ("@offsetX", "HasOffsets", r#"UMS_LoadInt(k+"surfx")"#),
                ("@offsetY", "HasOffsets", r#"UMS_LoadInt(k+"surfy")"#),
                ("@artwork", "HasArtwork", "UMSL48_Artwork(k)"),
                ("@caption", "HasCaption", "UMSL48_Caption(k)"),
                ("@tint", "HasTint", "UMSL48_Tint(k)"),
            ] {
                if !self.inputs.contains(&marker) {
                    continue;
                }
                if phase == CHECK && !has(section, &format!("!UMSL48_{guard}(k)"))? {
                    return Err(format!("Unchecked {marker} for {path}"));
                }
                if phase == RESET && !has(section, load)? {
                    return Err(format!("Missing {marker} for {path}"));
                }
            }
        }
        Ok(())
    }
}

pub fn verify(words: &[&str], rows: &[String]) -> Result<usize, String> {
    let plan = Plan::parse(rows)?;
    if plan.fields.is_empty() {
        return Ok(0);
    }
    let ends = endpoints(words)?;
    let mut seen = HashSet::new();
    let mut actual = HashMap::<&str, Vec<&str>>::new();
    for (i, pair) in words.windows(2).enumerate() {
        let phase = pair[0];
        if pair[1] != "(" || !matches!(phase, CHECK | SAVE | RESET | PREP) {
            continue;
        }
        let start = ends[i + 1] + 1;
        if words.get(start) != Some(&"{") {
            continue;
        }
        let end = ends[start];
        let mut positions = (start + 2..end)
            .filter(|&j| words[j - 1] == "=" && words[j].starts_with("\"A"))
            .peekable();
        while let Some(pos) = positions.next() {
            let Some(field) = plan.fields.get(words[pos]) else {
                continue;
            };
            if !field.image && matches!(phase, SAVE | PREP) {
                continue;
            }
            if !seen.insert((phase, field.path)) {
                return Err(format!("Repeated {phase} for {}", field.path));
            }
            let stop = positions.peek().copied().unwrap_or(end);
            field.check(phase, &words[pos + 1..stop], &plan)?;
            if phase == RESET && field.parent != "-" {
                actual.entry(field.parent).or_default().push(field.path);
            }
        }
    }
    for field in plan.fields.values() {
        if field.image
            && [CHECK, SAVE, PREP]
                .iter()
                .any(|phase| !seen.contains(&(phase, field.path)))
        {
            return Err(format!("Missing indexed image checks for {}", field.path));
        }
        if !seen.contains(&(RESET, field.path)) || !seen.contains(&(CHECK, field.path)) {
            return Err("Missing or reordered indexed UI factory".into());
        }
    }
    if actual != plan.siblings {
        return Err("Missing or reordered indexed UI factory".into());
    }
    Ok(plan.fields.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preflight_must_be_executable_for_the_right_field() {
        let rows = ["IndexedWidget48\tpanels[i0]\t-\tDialogCreate\t@caption".into()];
        let key = key("panels[i0]", "Dialog");
        let source = format!(
            r#"void {RESET}(){{k={key}; UMSL48_Caption(k);}} bool {CHECK}(){{k={key}; if(!UMSL48_HasCaption(k)){{return false;}}}}"#
        );
        assert_eq!(verify(&lex(&source).unwrap(), &rows), Ok(1));
        for replacement in [
            r#""!UMSL48_HasCaption(k)""#,
            "!BadUMSL48_HasCaption(k)",
            "false",
        ] {
            let damaged = source.replace("!UMSL48_HasCaption(k)", replacement);
            assert!(verify(&lex(&damaged).unwrap(), &rows).is_err());
        }
    }
    #[test]
    fn image_claim_requires_a_creator() {
        let rows = ["IndexedImageCheck49\tControl\ticon[i0]\tfade".into()];
        assert!(verify(&[], &rows).is_err());
    }
}
