//! Ordered mission goals. A variable can be overwritten while the earlier
//! objective remains visible. Transfer the live sequence once and store a
//! reference per field. Never run the map's constructors on restore.
use super::{
    handles::{ident, once},
    pipeline::Field,
    Names,
};
use crate::{calls::Syntax, frames::registrations::patch, packed::Words, vision::camera};
use std::collections::BTreeMap;

const JOURNAL: &str = galaxy!("GoalJournal140");
const TAG: &str = "GoalJournal140\tObjective\t";
const SPLIT: &str = "int UMSG140_Index";
pub fn helpers() -> &'static str {
    &JOURNAL[JOURNAL.find(SPLIT).unwrap()..]
}

#[derive(Default, Debug, PartialEq)]
struct Sites {
    writes: BTreeMap<String, usize>,
    clears: usize,
    creates: usize,
}
type Edit = (usize, usize, String);

// Accept a closed family or none. No indirect reads of numeric IDs, no
// individual destroy, partial audience reset, callbacks or unowned cursor.
fn scan(source: &str, names: &Names, sites: &mut Sites) -> Option<Vec<Edit>> {
    let code = source.trim_start_matches('\u{feff}');
    let bom = source[..source.len() - code.len()].chars().count();
    let tree = Syntax::parse(code).ok()?;
    let t = &tree.items;
    let at = |i: usize| t.get(i).map_or("", |x| x.text);
    let mut edits = vec![];
    let mut last = None;
    for (i, v) in t.iter().enumerate() {
        let prev = at(i.wrapping_sub(1));
        if v.text.starts_with("UMSG140_") || v.text.starts_with("ug140") {
            return None;
        }
        if v.text == "PlayerGroupAll" && prev == "playergroup" {
            return None;
        }
        if names.contains(v.text) {
            if prev == "int" && at(i + 1) == ";" {
                continue;
            }
            if at(i + 1) == "="
                && matches!(at(i + 2), "c_invalidObjectiveId" | "ObjectiveLastCreated")
                && matches!(prev, ";" | "{" | "}")
                && (at(i + 3) == ";" || at(i + 2) == "ObjectiveLastCreated")
            {
                if at(i + 2) == "ObjectiveLastCreated" {
                    last = Some(i + 2);
                }
                continue;
            }
            if prev == "(" && at(i.wrapping_sub(2)) == "ObjectiveSetState" && at(i + 1) == "," {
                continue;
            }
            return None;
        }
        if !v.text.starts_with("Objective") {
            continue;
        }
        if at(i + 1) != "(" {
            return None;
        }
        let end = tree.closing_token(i + 1)?;
        match v.text {
            "ObjectiveCreate" if matches!(prev, ";" | "{" | "}") && at(end + 1) == ";" => {
                sites.creates += 1;
                edits.push((v.start + bom, v.start + bom, "UMSG140_Publish(".into()));
                edits.push((t[end].end + bom, t[end].end + bom, ")".into()));
            }
            "ObjectiveLastCreated" if last == Some(i) && end == i + 2 && at(end + 1) == ";" => {
                last = None;
                *sites.writes.entry(at(i - 2).to_owned()).or_default() += 1;
                edits.push((
                    v.start + bom,
                    t[end].end + bom,
                    "UMSG140_Observe(ObjectiveLastCreated())".into(),
                ));
            }
            "ObjectiveDestroyAll"
                if matches!(prev, ";" | "{" | "}")
                    && end == i + 5
                    && at(i + 2) == "PlayerGroupAll"
                    && at(i + 3) == "("
                    && at(i + 4) == ")"
                    && at(end + 1) == ";" =>
            {
                sites.clears += 1;
                edits.push((v.start + bom, v.end + bom, "UMSG140_Clear".into()));
            }
            "ObjectiveSetState" if names.contains(at(i + 2)) && at(i + 3) == "," => {}
            _ => return None,
        }
    }
    Some(edits)
}

#[derive(Default, Debug)]
pub struct Journal {
    fields: Vec<String>,
    sites: Sites,
}
impl Journal {
    pub fn first(&self) -> Option<&str> {
        self.fields.first().map(String::as_str)
    }
    pub fn receipt(&self, path: &str) -> Option<String> {
        Some(format!(
            "{TAG}{path}\t{}\t{}\t{}",
            self.sites.writes.get(path)?,
            self.sites.clears,
            self.sites.creates
        ))
    }
    pub fn lower<'a>(
        fields: &[Field],
        absent: &Names,
        original: &str,
        locals: impl Iterator<Item = &'a str>,
        code: &mut String,
        frames: &mut String,
    ) -> Result<Self, String> {
        let fields = fields
            .iter()
            .filter(|f| f.kind == "Objective")
            .collect::<Vec<_>>();
        let skip = || Ok(Self::default());
        if fields.is_empty()
            || fields
                .iter()
                .any(|f| !f.axes.is_empty() || !ident(&f.path) || absent.contains(&f.path))
        {
            return skip();
        }
        let fields = fields
            .into_iter()
            .map(|f| f.path.clone())
            .collect::<Vec<_>>();
        let names = fields.iter().cloned().collect::<Names>();
        let mut sites = Sites::default();
        if scan(original, &names, &mut sites).is_none()
            || sites.writes.len() != fields.len()
            || sites.creates == 0
            || locals
                .filter(|s| s.contains("Objective") || names.iter().any(|n| s.contains(n)))
                .any(|s| {
                    crate::tokens(s).any(|x| {
                        x.map_or(true, |t| {
                            t.text.starts_with("Objective") || names.contains(t.text)
                        })
                    })
                })
        {
            return skip();
        }
        let mut emitted = Sites::default();
        let Some(a) = scan(code, &names, &mut emitted) else {
            return skip();
        };
        let Some(b) = scan(frames, &names, &mut emitted) else {
            return skip();
        };
        if sites != emitted {
            return skip();
        }
        let mut out = patch(code, a)?;
        let Some(start) = camera::native_header(&out).filter(|i| out.is_char_boundary(*i)) else {
            return skip();
        };
        out.insert_str(
            start,
            &format!("\n{}\n", JOURNAL.split_once(SPLIT).unwrap().0),
        );
        *frames = patch(frames, b)?;
        *code = out;
        Ok(Self { fields, sites })
    }
}

pub fn verify(words: Words, rows: &[String]) -> Result<(), String> {
    let mut total = 0usize;
    let mut clears = None;
    let mut names = Names::new();
    let mut first_save = usize::MAX;
    let mut first_load = usize::MAX;
    let mut created = None;
    for row in rows.iter().filter_map(|s| s.strip_prefix(TAG)) {
        let mut parts = row.split('\t');
        let path = parts.next().ok_or("Missing objective path")?;
        let n = parts
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|n| *n > 0)
            .ok_or("Invalid goal count")?;
        let m = parts
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .ok_or("Invalid reset count")?;
        let births = parts
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|&n| n > 0)
            .ok_or("Missing objective constructor count")?;
        if created.replace(births).is_some_and(|c| c != births)
            || clears.replace(m).is_some_and(|c| c != m)
            || !ident(path)
            || !names.insert(path.to_string())
            || parts.next().is_some()
        {
            return Err("Invalid objective receipt".into());
        }
        total = total.checked_add(n).ok_or("Objective count overflow")?;
        let save = once(words, &format!("UMS_SaveInt(k,UMSG140_Index({path}));"))?;
        let load = once(words, &format!("{path}=UMSG140_Resolve(UMS_LoadInt(k));"))?;
        first_save = first_save.min(save.start);
        first_load = first_load.min(load.start);
    }
    let Some(clears) = clears else {
        return if words.contains(&"UMSG140_Publish") {
            Err("Unreported objective journal".into())
        } else {
            Ok(())
        };
    };
    if once(words, "UMSG140_Save();")?.end > first_save
        || once(words, "UMSG140_Load();")?.end > first_load
    {
        return Err("Objective field used before its journal".into());
    }
    for fragment in [
        JOURNAL.split_once(SPLIT).unwrap().0,
        helpers(),
        galaxy!("ObjectiveMember50"),
    ] {
        once(words, fragment)?;
    }
    let count = |name: &str| words.iter().filter(|s| **s == name).count();
    if count("UMSG140_Publish") != created.unwrap() + 2
        || words
            .windows(4)
            .filter(|q| *q == ["UMSG140_Publish", "(", "ObjectiveCreate", "("])
            .count()
            != created.unwrap()
        || count("UMSG140_Observe") != total + 1
        || count("ObjectiveLastCreated") != total
        || count("UMSG140_Clear") != clears + 1
        || count("ObjectiveDestroyAll") != 1
        || count("UMSG140_Valid") != names.len() + 1
        || count("UMSG140_Check") != 3
    {
        return Err("Missing objective publications, checks or resets".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SRC: &str = r#"include "TriggerLibs/NativeLib"
int slot;
void Init(){slot=c_invalidObjectiveId;}
void Create(){
    ObjectiveCreate(Title(),Text(),state,true);
    slot=ObjectiveLastCreated();
    ObjectiveSetState(slot,state);
    ObjectiveDestroyAll(PlayerGroupAll());
}"#;
    #[test]
    fn only_a_closed_publication_survives_worker_lowering() {
        let names = Names::from(["slot".to_owned()]);
        let mut sites = Sites::default();
        let edits = scan(SRC, &names, &mut sites).unwrap();
        let lowered = patch(SRC, edits).unwrap();
        assert_eq!(sites.clears, 1);
        assert!(lowered.contains("slot=UMSG140_Observe(ObjectiveLastCreated());"));
        assert!(lowered.contains("UMSG140_Publish(ObjectiveCreate("));
        let delayed = SRC.replace("slot=Objective", "Wait(1,c_timeGame);slot=Objective");
        assert!(scan(&delayed, &names, &mut Sites::default()).is_some());
        assert_eq!(lowered.matches("Title()").count(), 1);
        for bad in [
            SRC.replace(
                "slot=Objective",
                "int alias=ObjectiveLastCreated();slot=Objective",
            ),
            SRC.replace("slot=Objective", "if (ok) slot=Objective"),
            SRC.replace("PlayerGroupAll()", "players"),
            SRC.replace("ObjectiveSetState(slot,state);", "Alias(slot);"),
            SRC.replace("ObjectiveSetState(slot,state);", "ObjectiveDestroy(slot);"),
            format!("{SRC} void Escape(){{int x=ObjectiveLastCreated();}}"),
        ] {
            assert!(scan(&bad, &names, &mut Sites::default()).is_none(), "{bad}");
        }
    }
}
