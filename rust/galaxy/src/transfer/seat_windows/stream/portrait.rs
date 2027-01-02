//! Persistent trigger portraits need the native portrait handle as
//! well as the owning dialog control. Capture a closed model selector.
use super::{binding_key, once, paired_delimiters, positions, tokens, BTreeMap, BTreeSet, Words};
use crate::{calls::Syntax, frames::registrations::patch};
const TAG: &str = "PortraitBinding129\tControl\t";
const FWD: &str = "void UMSO129_Set(string key,int option);\n";
pub const RUNTIME: &str = galaxy!("PinnedPortrait129");
pub struct Portrait {
    pub path: String,
    pub owner: String,
    control: String,
    alias: String,
    models: Vec<String>,
}
impl Portrait {
    fn key(&self) -> String {
        binding_key(&self.path, "Control")
    }
    pub fn note(&self) -> String {
        format!(
            "{TAG}{}\t{}",
            self.path,
            serde_json::to_string(&(&self.owner, &self.control, &self.alias, &self.models))
                .unwrap()
        )
    }
    pub fn verdict(&self) -> String {
        format!("Supported\tControl\t{}\tPersistent portrait. Owner, native alias, model selector and mapped visibility checked.",self.path)
    }
    pub fn call(&self, phase: u8) -> String {
        let error = if phase == 2 {
            "UMS.VerifyError"
        } else {
            "UMS.Block"
        };
        format!("if (!UMSO129_Apply{}({phase})) {{ DataTableSetString(true,\"{error}\",\"Invalid portrait {}\"); return false; }}",self.key(),self.key())
    }
    pub fn code(&self) -> String {
        let (key, child, alias, parent) = (self.key(), &self.control, &self.alias, &self.owner);
        let mut select = String::new();
        for (i, model) in self.models.iter().enumerate() {
            select += &format!(
                "        if (option=={}) {{ PortraitSetModel(nativeId,{model},false); }}\n",
                i + 1
            );
        }
        let count = self.models.len();
        format!(
            r#"bool UMSO129_Apply{key}(int phase) {{
    int nativeId;
    int option;
    if ({child}<=0 || {parent}<=0 || DialogControlGetDialog({child})!={parent} ||
        DialogControlGetType({child})!=c_triggerControlTypePortrait) {{ return false; }}
    nativeId=PortraitGetTriggerControl({child});
    if (nativeId==c_invalidPortraitId) {{ return false; }}
    if (phase==0) {{
        if ({alias}!=nativeId) {{ return false; }}
        option=UMSO129_Get("{key}");
        UMS_SaveInt("{key}Portrait",option);
    }}
    else {{ option=UMS_LoadInt("{key}Portrait"); }}
    if (option<1 || option>{count}) {{ return false; }}
    if (phase==2) {{
        {alias}=nativeId;
{select}        UMSO129_Set("{key}",option);
        if (PortraitGetTriggerControl({child})!={alias}) {{ return false; }}
    }}
    return UMSO129_Seats("{key}",nativeId,phase);
}}"#
        )
    }
}
fn discover(
    w: Words,
    pairs: &[usize],
    path: &str,
    parent: &str,
) -> Option<(Portrait, Vec<(usize, String)>)> {
    let base = tokens(path.strip_suffix("[i0]")?).ok()?;
    let mut at = None;
    for i in positions(w, &base) {
        let j = i + base.len();
        if w[j] != "[" {
            continue;
        }
        let end = pairs[j] + 1;
        if w[end..].starts_with(&["=", "c_invalidDialogControlId", ";"]) {
            continue;
        }
        if w[end..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
            if w[j + 1].parse::<usize>().is_err()
                || end != j + 3
                || at.replace((i, end + 5)).is_some()
            {
                return None;
            }
        } else if i < 2 || !w[..i].ends_with(&["PortraitGetTriggerControl", "("]) {
            return None;
        }
    }
    let (i, end) = at?;
    let ctor = (0..i)
        .rev()
        .find(|&j| w[j] == "UMSX_DialogControlCreate" || w[j] == "DialogCreate")?;
    if !w[ctor..].starts_with(&[
        "UMSX_DialogControlCreate",
        "(",
        "DialogLastCreated",
        "(",
        ")",
        ",",
        "c_triggerControlTypePortrait",
        ")",
        ";",
    ]) {
        return None;
    }
    if !w.get(end + 1..)?.starts_with(&[
        "[",
        w[end + 2],
        "]",
        "=",
        "PortraitLastCreated",
        "(",
        ")",
        ";",
    ]) || w[end + 2].parse::<usize>().is_err()
    {
        return None;
    }
    let alias = w[end..end + 4].concat();
    let control = w[i..end - 5].concat();
    let owner = tokens(parent).ok()?;
    let root = (end..w.len()).find(|&k| {
        w[k..].starts_with(&owner) || matches!(w[k], "DialogCreate" | "UMSW_Park" | "UMSW_Claim")
    })?;
    if !w[root..].starts_with(&owner)
        || !w[root + owner.len()..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"])
    {
        return None;
    }
    let mut p = Portrait {
        path: path.to_owned(),
        owner: parent.to_owned(),
        control,
        alias,
        models: vec![],
    };
    let mut sites = vec![];
    let key = p.key();
    let target = format!("PortraitGetTriggerControl({})", p.control);
    let native = tokens(&target).ok()?;
    let mut initial = false;
    for site in positions(w, &["PortraitSetModel", "("]) {
        let args = &w[site + 2..pairs[site + 1]];
        let size = if args.starts_with(&native) {
            native.len()
        } else if site > end
            && site < root
            && args.starts_with(&[
                "PortraitGetTriggerControl",
                "(",
                "DialogControlLastCreated",
                "(",
                ")",
                ")",
            ])
        {
            initial = true;
            6
        } else {
            continue;
        };
        let [",", model, ",", "false"] = args[size..] else {
            return None;
        };
        let semi = pairs[site + 1] + 1;
        if !model.starts_with('"')
            || w.get(semi) != Some(&";")
            || !matches!(w[site - 1], "{" | "}" | ";")
        {
            return None;
        }
        let index = p
            .models
            .iter()
            .position(|m| m == model)
            .unwrap_or(p.models.len());
        if index == p.models.len() {
            p.models.push(model.to_string());
        }
        sites.push((semi, format!("UMSO129_Set(\"{key}\",{});", index + 1)));
    }
    for i in positions(w, &tokens(&p.alias).ok()?) {
        if i != end && (i < 2 || !w[..i].ends_with(&["PortraitSetVisible", "("])) {
            return None;
        }
    }
    (initial && !p.models.is_empty()).then_some((p, sites))
}
pub fn install(
    frames: &mut String,
    src: &str,
    map: &str,
    candidates: &BTreeMap<String, String>,
) -> Result<Vec<Portrait>, String> {
    let mut proofs = vec![];
    if candidates.is_empty() || !frames.contains("PortraitLastCreated(") || src.contains("UMSO129_")
    {
        return Ok(proofs);
    }
    let syntax = Syntax::parse(frames)?;
    let w = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let pairs = paired_delimiters(&w)?;
    let mut edits = vec![];
    for (f, parent) in candidates {
        let Some((p, sites)) = discover(&w, &pairs, f, parent) else {
            continue;
        };
        if map.contains(&p.alias) || map.contains(&p.control) {
            continue;
        }
        for (i, call) in sites {
            let at = syntax.items[i].end;
            edits.push((at, at, call));
        }
        proofs.push(p);
    }
    if !proofs.is_empty() {
        edits.push((0, 0, FWD.into()));
        *frames = patch(frames, edits)?;
    }
    Ok(proofs)
}
pub(super) fn verify(w: Words, rows: &[String]) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    let mut total = 0;
    for row in rows.iter().filter_map(|s| s.strip_prefix(TAG)) {
        let (f, encoded) = row.split_once('\t').ok_or("Missing portrait path")?;
        let (owner, control, alias, models) =
            serde_json::from_str(encoded).map_err(|e| e.to_string())?;
        let p = Portrait {
            path: f.into(),
            owner,
            control,
            alias,
            models,
        };
        if !seen.insert(f)
            || p.models.is_empty()
            || !rows.contains(&p.verdict())
            || !rows.contains(&format!("LiveOwnerCheck\tControl\t{f}\t{}", p.owner))
        {
            return Err("Lost portrait owner".into());
        }
        once(w, &p.code())?;
        for phase in 0..3 {
            once(w, &p.call(phase))?;
        }
        let key = format!("\"{}\"", p.key());
        let target = format!("PortraitGetTriggerControl({})", p.control);
        let native = tokens(&target)?;
        let pairs = paired_delimiters(w)?;
        let mut observed = BTreeSet::new();
        for i in positions(w, &["PortraitSetModel", "("]) {
            let end = pairs[i + 1] + 1;
            let marked = w
                .get(end + 1..)
                .is_some_and(|s| s.starts_with(&["UMSO129_Set", "(", &key, ","]));
            if !marked {
                if w[i + 2..].starts_with(&native) {
                    return Err("Unobserved portrait assignment".into());
                }
                continue;
            }
            let option = w[end + 5].parse::<usize>().map_err(|e| e.to_string())?;
            if option == 0
                || p.models.get(option - 1).map(String::as_str) != w.get(end - 4).copied()
            {
                return Err("Changed portrait selector".into());
            }
            observed.insert(option);
            total += 1;
        }
        if observed.len() != p.models.len() {
            return Err("Incomplete portrait selector".into());
        }
        total += 1;
    }
    if !seen.is_empty() {
        once(w, FWD)?;
        once(w, RUNTIME)?;
        total += 2;
    }
    if w.iter().filter(|&&s| s == "UMSO129_Set").count() != total {
        return Err("Unexpected portrait observer".into());
    }
    Ok(())
}
