//! A cutscene integer may be reused after a stop or a natural end. Prove a
//! closed use set before giving a field a generation-aware reference. Run
//! the same analysis again over the linked and unpacked scripts.
type Change = (usize, usize, String);
use super::{
    handles::{once, Tree},
    pipeline::Field,
    Names, Phase, Plan,
};
use crate::{
    frames::registrations::patch,
    keys::binding_key,
    packed::{tokens, Words},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

pub const TAG: &str = "FilmBinding61\tCutscene\t";
#[derive(Clone, Debug)]
pub struct Film {
    pub path: String,
    pub overlay: bool,
    reads: usize,
}
impl Film {
    pub fn receipt(&self, field: &str) -> String {
        format!(
            "{TAG}{field}\t{}\t{}\t{}",
            self.overlay,
            self.reads,
            crate::keys::fingerprint(&self.path)
        )
    }
    fn publish(&self, key: &str) -> String {
        format!(r#"UMSF61_Publish("{key}",{},{})"#, self.path, self.overlay)
    }
}

// A blocking campaign call can be split into a parked branch followed by
// the common continuation. Only admit that exact join, with no intervening
// author actions. Map-space creation must immediately precede publication.
fn constructor(w: Words, at: usize) -> Option<Film> {
    let before = &w[..at];
    let (path, overlay) = match before {
        [.., "{" | ";" | "}", "UMS_FilmCreateNoPosition" | "CutsceneCreateNoPosition", "(", path, ",", "PlayerGroupAll", "(", ")", ",", "true", ")", ";"] => {
            (*path, false)
        }
        [.., "{" | ";" | "}", "UMS_FilmCampaign", "(", path, ")", ";", "if", "(", "!", "UMSW_EndBlock", "(", "uwSlot", ",", "uwGeneration", ")", ")", "{", "return", "true", ";", "}", "}", "if", "(", "uwPc", "==", "0", ")", "{"] => {
            (*path, true)
        }
        _ => return None,
    };
    (path.len() > 2 && path.starts_with('"') && path.ends_with('"')).then(|| Film {
        path: path.into(),
        overlay,
        reads: 0,
    })
}

fn prove(tree: &Tree<'_>, field: &str, skip: &[Range<usize>]) -> Option<(Film, Vec<Change>)> {
    let w = tree.w;
    let key = binding_key(field, "Cutscene");
    let mut init = false;
    let mut binding = None;
    let mut reads = 0;
    let mut patches = vec![];
    for (a, b) in tree.uses(field, "int", skip, |_| false)? {
        if w[b..].starts_with(&["=", "c_cutsceneNone", ";"]) && !init {
            init = true;
            continue;
        }
        if w.get(b) == Some(&"=") {
            if binding.is_some() {
                return None;
            }
            let origin = constructor(w, a)?;
            let expr = origin.publish(&key);
            if tree.packed {
                let mut expected = tokens(&expr).ok()?;
                expected.push(";");
                if !w[b + 1..].starts_with(&expected) {
                    return None;
                }
            } else {
                if !matches!(
                    w.get(b + 1..b + 5)?,
                    ["UMS_FilmLast" | "CutsceneLastCreated", "(", ")", ";"]
                ) {
                    return None;
                }
                patches.push((b + 1, b + 3, expr));
            }
            binding = Some(origin);
            continue;
        }
        let (start, end) = if tree.packed {
            let start = a.checked_sub(4)?;
            if w[start..a] != ["UMSF61_Current", "(", &format!("\"{key}\""), ","]
                || w.get(b) != Some(&")")
            {
                return None;
            }
            (start, b + 1)
        } else {
            patches.push((a, b - 1, format!(r#"UMSF61_Current("{key}",{field})"#)));
            (a, b)
        };
        // A movie wait parks the logical slot before the blocking native
        // call. Require the exact worker handoff, including the wait target.
        if start >= 2 && w[start - 2..start] == ["uwMovieId", "="] {
            if !matches!(&w[end..],[";","uwSlot","=","UMSW_Park","(",owner,",",pc,",","uwDelay",",",_,")",";",
                "if","(","uwSlot",">","0",")","{","uwFilm","[","uwSlot","]","=","UMS_FilmSlot","(","uwMovieId",")",";","}",
                "uwGeneration","=","uwEpoch",";","if","(","uwMovieId","!=","c_cutsceneNone",")","{","WaitForCutsceneToEnd","(","uwMovieId",")",";","}",..]
                if owner.parse::<usize>().is_ok() && pc.parse::<usize>().is_ok())
            {
                return None;
            }
            reads += 1;
            continue;
        }
        let name = w[start.checked_sub(2)?];
        let op = if tree.packed {
            name.strip_prefix("UMS_Film")?
        } else {
            name.strip_prefix("UMS_Film")
                .or_else(|| name.strip_prefix("Cutscene"))?
        };
        if w[start - 1] != "("
            || !match op {
                "Stop" => w[end..].starts_with(&[")", ";"]),
                "Show" => matches!(w.get(end..end + 4)?, [",", "true" | "false", ")", ";"]),
                _ => false,
            }
        {
            return None;
        }
        reads += 1;
    }
    let mut film = binding?;
    film.reads = reads;
    (init && reads > 0).then_some((film, patches))
}

pub fn lower(
    fields: &[Field],
    absent: &Names,
    docs: &mut [&mut String],
) -> Result<BTreeMap<String, Film>, String> {
    let mut result = BTreeMap::new();
    let mut candidates = fields
        .iter()
        .filter(|f| f.kind == "Cutscene" && f.axes.is_empty() && !absent.contains(&f.path))
        .peekable();
    if candidates.peek().is_none() {
        return Ok(result);
    }
    let mut w = vec![];
    let mut locations = vec![];
    let mut edits = vec![vec![]; docs.len()];
    for (doc, s) in docs.iter().enumerate() {
        let bom = usize::from(s.starts_with('\u{feff}'));
        for token in crate::tokens(s.trim_start_matches('\u{feff}')) {
            let t = token.map_err(|e| e.to_string())?;
            locations.push((doc, t.start + bom, t.end + bom));
            w.push(t.text);
        }
    }
    let tree = Tree::new(&w, false)?;
    for field in candidates {
        let Some((film, changes)) = prove(&tree, &field.path, &[]) else {
            continue;
        };
        for (i, j, expr) in changes {
            let (doc, start, _) = locations[i];
            let (last, _, end) = locations[j];
            if last != doc {
                return Err(format!("Split film expression {}", field.path));
            }
            edits[doc].push((start, end, expr));
        }
        result.insert(field.path.clone(), film);
    }
    for (code, edits) in docs.iter_mut().zip(edits) {
        if !edits.is_empty() {
            **code = patch(code, edits)?;
        }
    }
    Ok(result)
}

pub fn verify<'a>(
    words: Words,
    rows: &[String],
    includes: impl Iterator<Item = &'a str>,
) -> Result<(), String> {
    let proofs = rows
        .iter()
        .filter_map(|s| s.strip_prefix(TAG))
        .collect::<Vec<_>>();
    let publications = words
        .windows(2)
        .filter(|p| *p == ["UMSF61_Publish", "("])
        .count();
    let mut all = words.to_vec();
    if proofs.is_empty() && publications <= 1 {
        return Ok(());
    }
    for s in includes {
        all.extend(tokens(s.trim_start_matches('\u{feff}'))?);
    }
    if proofs.is_empty()
        || all
            .windows(2)
            .filter(|p| *p == ["UMSF61_Publish", "("])
            .count()
            != proofs.len() + 1
    {
        return Err("Missing or orphaned cutscene binding".into());
    }
    // Check executable helpers too. The presentation pass may wrap the
    // table keys, but a missing serial advance must never pass the audit.
    let module = crate::frames::cinema::module(words.contains(&"UMS_FilmOverlay"));
    let wrapped = crate::presentation::rewrite(&module, crate::presentation::Pass::Table)?;
    for method in [
        "UMS_FilmSlot",
        "UMS_FilmTrack",
        "UMS_FilmRelease",
        "UMSF61_Bind",
        "UMSF61_Current",
        "UMSF61_Publish",
        "UMSF61_Record",
        "UMSF61_Matches",
        "UMS_FilmSave",
        "UMS_FilmRestore",
    ] {
        let body = |s: &str| -> Result<String, String> {
            let signature = s
                .lines()
                .find(|line| {
                    !line.starts_with(' ')
                        && line.contains(&format!(" {method}("))
                        && line.ends_with('{')
                })
                .ok_or_else(|| format!("Missing film template {method}"))?;
            let part = s
                .split_once(signature)
                .and_then(|(_, part)| part.split_once("\n}"))
                .ok_or_else(|| format!("Missing film body {method}"))?
                .0;
            Ok(format!("{signature}{part}\n}}"))
        };
        if once(words, &body(&module)?).is_err() {
            once(words, &body(&wrapped)?)?;
        }
    }
    let tree = Tree::new(&all, true)?;
    let mut seen = BTreeSet::new();
    for proof in proofs {
        let path = proof.split('\t').next().unwrap_or_default();
        if path.is_empty()
            || !seen.insert(path)
            || !rows
                .iter()
                .any(|r| r.starts_with(&format!("Supported\tCutscene\t{path}\t")))
        {
            return Err(format!("Invalid cutscene receipt {path}"));
        }
        let key = binding_key(path, "Cutscene");
        let needle = format!(r#"UMSF61_Publish("{key}","#);
        let prefix = tokens(&needle)?;
        let at = once(&all, &needle)?.start + prefix.len();
        let [asset, ",", overlay, ")"] = all.get(at..at + 4).ok_or("Missing film publication")?
        else {
            return Err("Invalid film publication".into());
        };
        let film = Film {
            path: (*asset).into(),
            overlay: overlay.parse().map_err(|_| "Invalid film mode")?,
            reads: 0,
        };
        let mut plan = Plan {
            expanded: true,
            ..Default::default()
        };
        plan.owned_films.insert(path.into(), film);
        let mut skip = vec![];
        for phase in [Phase::Save, Phase::Restore] {
            let row = plan.row(path, "Cutscene", vec![], phase)?;
            let stmt = plan.statement(&row)?;
            let mut section = row.begin();
            section.extend(row.finish(&stmt.code)?);
            skip.push(once(words, &section.join("\n"))?);
            if row.save() {
                once(words, &stmt.checks.join("\n"))?;
            }
        }
        let (actual, _) =
            prove(&tree, path, &skip).ok_or_else(|| format!("Unverified movie use {path}"))?;
        if actual.receipt(path) != format!("{TAG}{proof}") {
            return Err(format!("Changed movie origin {path}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = r#"record scene;
void Reset(){scene.handle=c_cutsceneNone;}
void Start(){
    UMS_FilmCreateNoPosition("clip", PlayerGroupAll(),true);
    scene.handle=UMS_FilmLast();
}
void Stop(){UMS_FilmStop(scene.handle);UMS_FilmShow(scene.handle,false);}"#;
    fn lower_one(source: &str, other: &str) -> Option<(Film, String)> {
        let field = Field {
            kind: "Cutscene".into(),
            path: "scene.handle".into(),
            axes: vec![],
        };
        let mut text = source.to_owned();
        let mut other = other.to_owned();
        let mut docs = vec![&mut text, &mut other];
        let film = lower(&[field], &Names::new(), &mut docs)
            .unwrap()
            .remove("scene.handle")?;
        Some((film, text))
    }
    #[test]
    fn only_a_closed_publication_and_consumers_can_use_the_slot() {
        let (film, text) = lower_one(SOURCE, "").unwrap();
        assert_eq!(film.reads, 2);
        let packed = tokens(&text).unwrap();
        let tree = Tree::new(&packed, true).unwrap();
        assert!(prove(&tree, "scene.handle", &[]).is_some());
        assert_eq!(text.matches("UMSF61_Current(").count(), 2);
        for extra in [
            "void Alias(){Copy(scene);}",
            "void Alias(){Copy(scene.handle);}",
            "void Alias(){scene.handle=Next();}",
            "void Alias(){UMS_FilmPlay(scene.handle);}",
        ] {
            assert!(lower_one(SOURCE, extra).is_none());
        }
        for (old, new) in [
            ("scene.handle=UMS", "Wait(1.0,0);scene.handle=UMS"),
            ("\"clip\"", "asset"),
            ("UMS_FilmShow", "OtherShow"),
            ("scene.handle,false", "scene.handle,flag"),
            ("scene.handle=UMS_FilmLast()", "scene.handle=someId"),
        ] {
            assert!(lower_one(&SOURCE.replace(old, new), "").is_none(), "{new}");
        }
    }
    #[test]
    fn campaign_join_cannot_read_the_previous_native_cursor() {
        let code=SOURCE.replace("UMS_FilmCreateNoPosition(\"clip\", PlayerGroupAll(),true);",
           "if(uwPc==0){UMS_FilmCampaign(\"clip\");if(!UMSW_EndBlock(uwSlot,uwGeneration)){return true;}} if(uwPc==0){")
           .replace("UMS_FilmLast();","UMS_FilmLast();}");
        let (film, out) = lower_one(&code, "").unwrap();
        assert!(film.overlay);
        assert!(out.contains("UMSF61_Publish(") && !out.contains("UMS_FilmLast()"));
        assert!(lower_one(&code.replace("uwGeneration", "other"), "").is_none());
    }
}
