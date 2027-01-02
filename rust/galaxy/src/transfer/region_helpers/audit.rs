//! Prove packed geometry code against the same immutable domains used to
//! generate it. Keep token boundaries and each sparse ID, including gaps.
use super::{domain, mixed, scope};
use crate::{
    keys::binding_key,
    packed::{delimiters, positions, tokens, Words},
};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;

const OWNERS: [&str; 3] = ["UMS_AutoSave", "UMS_AutoRestore", "UMS_AutoCheckFields"];

struct Script<'a> {
    words: Words<'a>,
    links: Vec<usize>,
    phases: HashMap<&'a str, Words<'a>>,
}

fn local(word: &str) -> &str {
    let Some(s) = word.strip_prefix("umsLocal_") else {
        return word;
    };
    let short = s.trim_end_matches('_');
    if short == "k"
        || short
            .strip_prefix('i')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    {
        short
    } else {
        word
    }
}

impl<'a> Script<'a> {
    fn parse(words: Words<'a>) -> Result<Self, String> {
        let links = delimiters(words)?;
        let mut phases = HashMap::new();
        for (i, pair) in words.windows(2).enumerate() {
            if pair[1] != "(" || !OWNERS.contains(&pair[0]) {
                continue;
            }
            let start = links[i + 1] + 1;
            if words.get(start) == Some(&"{")
                && phases
                    .insert(pair[0], &words[start + 1..links[start]])
                    .is_some()
            {
                return Err(format!("Duplicate region transfer phase {}", pair[0]));
            }
        }
        if phases.len() != 3 {
            return Err("Missing region transfer phase".into());
        }
        Ok(Self {
            words,
            links,
            phases,
        })
    }

    fn verify(&self, path: &str, recipe: &str, route: &str, dims: &[usize]) -> Result<(), String> {
        if positions(self.words, &tokens(recipe)?).count() != 1 {
            return Err(format!("Modified region codec {path}"));
        }
        let key = binding_key(path, "region");
        let mut head = String::new();
        let mut tail = String::new();
        let mut bank = format!("k=\"{key}\"");
        for (axis, size) in dims.iter().enumerate() {
            write!(head, "i{axis}=0;while(i{axis}<{size}){{").unwrap();
            write!(bank, "+\"_\"+IntToString(i{axis})").unwrap();
        }
        for axis in (0..dims.len()).rev() {
            write!(tail, "i{axis}+=1;}}").unwrap()
        }
        let valid = if route == "UMSF50_Scope" {
            "Check"
        } else {
            "Valid"
        };
        let actions = [
            format!("{route}Save{key}(k,{path});"),
            format!("{path}={route}Load{key}(k,{path});"),
            format!(
                r#"if(!{route}{valid}{key}(k)){{DataTableSetString(true,"UMS.Block","Invalid region reference "+k);return false;}}"#
            ),
        ];
        for ((phase, stmt), verb) in OWNERS.into_iter().zip(actions).zip(["Save", "Load", valid]) {
            let helper = format!("{route}{verb}{key}");
            let seq = format!("{head}{bank};{stmt}{tail}");
            if positions(self.phases[phase], &tokens(&seq)?).count() != 1
                || self.phases[phase].iter().filter(|w| **w == helper).count() != 1
                || (route == "UMSF50_Scope"
                    && self.words.iter().filter(|w| **w == helper).count() != 2)
            {
                return Err(format!("Invalid {phase} region transfer {path}"));
            }
        }
        Ok(())
    }

    fn witnesses(&self, path: &str, key: &str, count: usize) -> Result<(), String> {
        let helper = format!("UMSF50_RecordRect{key}");
        let mut hits = 0;
        let mut total = 0;
        for (i, &word) in self.words.iter().enumerate() {
            if word != helper {
                continue;
            }
            total += 1;
            if i < 2 || self.words[i - 2..i] != [path, "="] {
                continue;
            }
            if !matches!(
                self.words.get(i + 1..i + 4),
                Some(["(", "RegionRect" | "UMSR47_RegionRect", "("])
            ) || self.links[i + 3] + 1 != self.links[i + 1]
                || self.words.get(self.links[i + 1] + 1) != Some(&";")
            {
                return Err(format!("Changed rectangle witness {path}"));
            }
            hits += 1;
        }
        if count != hits || total != hits + 3 {
            return Err(format!("Rectangle witness count mismatch {path}"));
        }
        Ok(())
    }
}

pub fn verify_mixed(
    words: Words,
    rows: &[String],
    manifest: Option<&BTreeSet<i64>>,
) -> Result<(), String> {
    verify_cuts(words, rows, manifest)?;
    let mut witnesses = HashMap::new();
    let mut vision = BTreeSet::new();
    let mut entries = vec![];
    for row in rows {
        if let Some(raw) = row.strip_prefix("RectangleWitness50\t") {
            let fields: Vec<_> = raw.split('\t').collect();
            let [path, n, absent] = fields.as_slice() else {
                return Err("Incomplete rectangle witness".into());
            };
            let count = n
                .parse::<usize>()
                .map_err(|_| format!("Invalid witness count {path}"))?;
            let mut seen = HashSet::new();
            for id in absent.split(',') {
                let id = id
                    .parse::<i64>()
                    .map_err(|_| format!("Invalid rectangle ID {id}"))?;
                if id <= 0 || !seen.insert(id) || manifest.is_some_and(|ids| ids.contains(&id)) {
                    return Err(format!("Invalid rectangle witness {path}"));
                }
            }
            if count == 0 || witnesses.insert(*path, count).is_some() {
                return Err(format!("Duplicate or empty rectangle witness {path}"));
            }
        } else if let Some(path) = row.strip_prefix("RectangleVision50\t") {
            if !vision.insert(path) {
                return Err(format!("Duplicate rectangle vision witness {path}"));
            }
        } else if row.starts_with("MixedRect49\t") {
            entries.push(row)
        }
    }
    let mut present: HashSet<_> = words
        .iter()
        .copied()
        .filter(|w| w.starts_with("UMSF49_MixedAllowed"))
        .collect();
    super::vision::verify(words, &vision)?;
    if present.is_empty() && entries.is_empty() && witnesses.is_empty() && vision.is_empty() {
        return Ok(());
    }
    let script = Script::parse(words)?;
    for line in entries {
        let fields: Vec<_> = line.split('\t').collect();
        let [_, "region", path, encoded, effects @ ..] = fields.as_slice() else {
            return Err("Invalid mixed region record".into());
        };
        let key = binding_key(path, "region");
        let ids = domain(path, encoded)?;
        if !present.remove(format!("UMSF49_MixedAllowed{key}").as_str())
            || ids
                .iter()
                .any(|id| *id < 1 || manifest.is_some_and(|set| !set.contains(&i64::from(*id))))
        {
            return Err(format!("Invalid mixed region inventory {path}"));
        }
        let guarded = rows
            .iter()
            .any(|r| r.starts_with(&format!("RegionEffects117\tregion\t{path}\t")));
        let status = if effects.is_empty() || guarded {
            "Supported"
        } else {
            "Partial"
        };
        let note = format!("{status}\tregion\t{path}\tPlaced ID or constructed rectangle");
        if rows.iter().filter(|r| r.starts_with(&note)).count() != 1 {
            return Err(format!("Missing mixed region coverage {path}"));
        }
        let proof = witnesses.remove(*path);
        if vision.remove(*path) && (proof.is_none() || !effects.contains(&"VisRevealerCreate/2/1"))
        {
            return Err(format!("Unproven rectangle vision source {path}"));
        }
        if proof.is_some() != effects.contains(&"UnlistedOrigin") {
            return Err(format!("Missing rectangle witness {path}"));
        }
        if let Some(count) = proof {
            script.witnesses(path, &key, count)?
        }
        script.verify(
            path,
            &mixed(path, &key, encoded, proof.is_some())?,
            "UMSF49_Mixed",
            &[],
        )?;
    }
    if rows.iter().any(|r| r.starts_with("RegionEffects117\t")) {
        super::effects::verify(words, rows)?;
    }
    if !present.is_empty() || !witnesses.is_empty() || !vision.is_empty() {
        return Err("Unreported mixed region helper".into());
    }
    Ok(())
}

// The engine lookup survives only in the transfer module and the two
// generated registries that resolve immutable placements by ordinal.
fn closed_lookups(words: Words, links: &[usize], id: &str, key: &str) -> bool {
    let copy = format!("UMSF52_Copy{key}");
    let valid = format!("UMSF52_CutsValid{key}");
    let mut allowed = HashSet::new();
    let mut owner = "";
    let mut level = 0usize;
    for (i, &word) in words.iter().enumerate() {
        if level == 0 && i > 0 && word == "(" && words.get(links[i] + 1) == Some(&"{") {
            owner = words[i - 1];
        } else if word == "{" {
            level += 1;
        } else if word == "}" {
            level = level.saturating_sub(1);
            if level == 0 {
                owner = ""
            }
        }
        if word != "RegionFromId" || words.get(i + 1..i + 4) != Some(&["(", id, ")"]) {
            continue;
        }
        if !(owner == copy
            || owner == valid
            || matches!(
                owner,
                "UMSR47_Recipe" | "UMSR47_Placed" | "UMSF47_RegionValue" | "UMSF47_FindPlaced"
            ))
            || !allowed.insert(owner)
        {
            return false;
        }
    }
    allowed.contains(copy.as_str()) && allowed.contains(valid.as_str())
}

fn verify_cuts(
    words: Words,
    rows: &[String],
    manifest: Option<&BTreeSet<i64>>,
) -> Result<(), String> {
    let mut helpers = words
        .iter()
        .copied()
        .filter(|w| w.starts_with("UMSF52_CutsSave"))
        .collect::<HashSet<_>>();
    let claims = rows
        .iter()
        .filter_map(|row| row.strip_prefix("RegionCuts52\t"))
        .collect::<Vec<_>>();
    if claims.is_empty() && helpers.is_empty() {
        return Ok(());
    }
    let script = Script::parse(words)?;
    let mut ids = HashSet::new();
    for line in claims {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [path, id, radius, count] = fields.as_slice() else {
            return Err("Invalid circular exclusion inventory".into());
        };
        let key = binding_key(path, "region");
        let module = super::cuts(&key, id, radius)?;
        let n = count
            .parse::<usize>()
            .map_err(|_| "Invalid exclusion reference count")?;
        if n == 0
            || !ids.insert(*id)
            || !helpers.remove(format!("UMSF52_CutsSave{key}").as_str())
            || manifest.is_some_and(|set| !set.contains(&id.parse::<i64>().unwrap_or(-1)))
        {
            return Err(format!("Invalid exclusion owner {path}"));
        }
        script.verify(path, &module, "UMSF52_Cuts", &[])?;
        let get = format!("UMSF52_Get{key}");
        let cut = format!("UMSF52_Cut{key}");
        let exact = |s: &str, num: usize| -> Result<bool, String> {
            Ok(positions(words, &tokens(s)?).count() == num)
        };
        if !exact(&format!("{path}=UMSF52_Get{key}({id});"), 1)?
            || !exact(&format!("UMSF52_Get{key}({id})"), n)?
            || !exact(&format!("UMSF52_Cut{key}({path},false,"), 1)?
            || !closed_lookups(words, &script.links, id, &key)
            || words.iter().filter(|w| **w == get).count() != n.saturating_add(2)
            || words.iter().filter(|w| **w == cut).count() != 3
        {
            return Err(format!("Unverified exclusion route {path}"));
        }
    }
    if !helpers.is_empty() {
        return Err("Missing circular exclusion inventory".into());
    }
    Ok(())
}

pub fn verify_scopes(words: Words, rows: &[String]) -> Result<(), String> {
    let mut plans = vec![];
    let mut claims = HashSet::new();
    for row in rows {
        if row.starts_with("ScopeRegion50\t") {
            plans.push(row)
        } else if row.starts_with("Supported\tregion\t")
            && row.contains("\tRead-only map scope.")
            && !claims.insert(row.split('\t').nth(2).unwrap())
        {
            return Err("Duplicate scope claim".into());
        }
    }
    let mut present: HashSet<_> = words
        .iter()
        .copied()
        .filter(|w| w.starts_with("UMSF50_ScopeSave"))
        .collect();
    if plans.is_empty() && claims.is_empty() && present.is_empty() {
        return Ok(());
    }
    let normalized: Vec<_> = words.iter().map(|w| local(w)).collect();
    let script = Script::parse(&normalized)?;
    for line in plans {
        let fields: Vec<_> = line.split('\t').collect();
        let [_, "region", path, ids, sizes] = fields.as_slice() else {
            return Err("Invalid whole-map record".into());
        };
        let key = binding_key(path, "region");
        if !claims.remove(*path) || !present.remove(format!("UMSF50_ScopeSave{key}").as_str()) {
            return Err(format!("Missing or repeated scope entry {path}"));
        }
        let mut dims = vec![];
        if *sizes != "-" {
            for n in sizes.split(',') {
                let size = n
                    .parse::<usize>()
                    .ok()
                    .filter(|v| *v > 0 && v.to_string() == n)
                    .ok_or("Bad scope dimension")?;
                dims.push(size);
            }
        }
        let field = tokens(path)?;
        let mut labels = 0;
        for (i, w) in field.iter().enumerate() {
            if *w == "[" {
                if field.get(i + 1..i + 3) != Some(&[format!("i{labels}").as_str(), "]"]) {
                    return Err(format!("Bad scope index {path}"));
                }
                labels += 1;
            }
        }
        if labels != dims.len() {
            return Err(format!("Bad whole-map dimensions {path}"));
        }
        script.verify(path, &scope(path, &key, ids)?, "UMSF50_Scope", &dims)?;
    }
    if !present.is_empty() || !claims.is_empty() {
        return Err("Missing or repeated scope entries".into());
    }
    Ok(())
}

#[test]
fn circular_exclusions_require_the_same_owner_and_replay_order() {
    let key = binding_key("zone", "region");
    let codec = super::cuts(&key, "7", "3.0").unwrap();
    let full = format!(
        r#"region UMSF52_Get{key}(int id);
    void UMSF52_Cut{key}(region area,bool positive,point center,fixed radius);
    void Open(){{zone=UMSF52_Get{key}(7);UMSF52_Cut{key}(zone,false,p,3.0);}}
    {codec}
    void UMS_AutoSave(){{k="{key}";UMSF52_CutsSave{key}(k,zone);}}
    void UMS_AutoRestore(){{k="{key}";zone=UMSF52_CutsLoad{key}(k,zone);}}
    bool UMS_AutoCheckFields(){{k="{key}";if(!UMSF52_CutsValid{key}(k)){{DataTableSetString(true,"UMS.Block","Invalid region reference "+k);return false;}}}}"#
    );
    let rows = ["RegionCuts52\tzone\t7\t3.0\t1".to_string()];
    let verify =
        |body: &str| verify_cuts(&tokens(body).unwrap(), &rows, Some(&BTreeSet::from([7])));
    verify(&full).unwrap();
    for bad in [
        full.replace("zone,false,p", "other,false,p"),
        full.replace("next,false,center", "next,true,center"),
        full.replace("zone=UMSF52_CutsLoad", "other=UMSF52_CutsLoad"),
        format!("{full} void Other(){{Read(RegionFromId(7));}}"),
    ] {
        assert!(verify(&bad).is_err())
    }
    assert!(verify_cuts(&tokens(&full).unwrap(), &[], None).is_err());
}
