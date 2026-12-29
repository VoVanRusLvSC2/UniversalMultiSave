//! Independently verify non-owning references in the shipped Galaxy.
//! Keep phase boundaries, binding keys and token boundaries throughout.
use super::{
    calls::{endpoints, has, lex, locate},
    workers::{count, rows_of, Bodies},
    CHECK, PREP, RESET, SAVE,
};
use crate::{keys::binding_key, transfer::art_order::fingerprint};
use std::collections::{BTreeMap, HashMap, HashSet};

type Result<T> = std::result::Result<T, String>;
type Words<'a> = &'a [&'a str];

struct Claim<'a> {
    field: &'a str,
    owner: &'a str,
    parent: &'a str,
    role: &'static str,
    raw: Option<&'a str>,
    requires_readback: bool,
    digest: Option<&'a str>,
}

fn claims(rows: &[String]) -> Result<BTreeMap<String, Claim<'_>>> {
    let mut roots = HashSet::new();
    let mut raw = HashMap::new();
    let mut profiles = HashSet::new();
    let mut split = HashSet::new();
    let mut builders = HashSet::new();
    let mut supported = HashSet::new();
    let mut page_refs = HashSet::new();
    for row in rows {
        let mut cols = row.split('\t');
        let (Some(tag), Some(kind), Some(path)) = (cols.next(), cols.next(), cols.next()) else {
            continue;
        };
        match (tag, kind) {
            ("WindowSlots50", "Dialog") => {
                roots.insert(path);
            }
            ("GraphControl49", "Control") => {
                profiles.insert(path);
            }
            ("SplitChild48" | "ProjectedChild48", _) => {
                if let Some(parent) = cols.next() {
                    split.insert((path, parent));
                }
            }
            ("BuilderControl49", _) => {
                if let (Some(parent), Some(ty), Some("Raw48")) =
                    (cols.next(), cols.next(), cols.next())
                {
                    builders.insert((path, parent, ty));
                }
            }
            ("Supported", _) => {
                supported.insert((kind, path));
                if kind == "Dialog"
                    && cols
                        .next()
                        .is_some_and(|s| s.starts_with("Page reference into "))
                {
                    page_refs.insert(path);
                }
            }
            _ => {}
        }
    }
    for [_, path, _, kind] in rows_of(rows, "LiveControl48")? {
        if raw.insert(path, kind).is_some() {
            return Err(format!("Duplicate live control {path}"));
        }
    }
    let mut items = BTreeMap::new();
    let mut paths = HashSet::new();
    for (tag, role) in [
        ("SelectionBinding48", "Control"),
        ("DialogSelection50", "Dialog"),
    ] {
        for [field, owner, parent] in rows_of(rows, tag)? {
            if role == "Dialog" {
                if !roots.contains(owner) || parent != "-" {
                    return Err(format!("Unverified dialog selection owner for {field}"));
                }
                page_refs.remove(field);
            }
            let key = binding_key(field, role);
            let record = Claim {
                field,
                owner,
                parent,
                role,
                raw: raw.get(owner).copied(),
                requires_readback: false,
                digest: None,
            };
            if !paths.insert(field) || items.insert(key, record).is_some() {
                return Err(format!("Two selection plans for {field}"));
            }
        }
    }
    if !page_refs.is_empty() {
        return Err("Missing selected page binding".into());
    }
    let mut uses = HashSet::new();
    for [role, field, owner, parent] in rows_of(rows, "SelectionUse50")? {
        let error = || format!("Unverified selection effects for {field}");
        let record = items
            .get_mut(&binding_key(field, "Control"))
            .ok_or_else(error)?;
        let ty = record.raw.ok_or_else(error)?;
        if role != "Control"
            || record.role != role
            || record.field != field
            || record.owner != owner
            || record.parent != parent
            || parent == "-"
            || !uses.insert(field)
            || !supported.contains(&(role, owner))
            || !(profiles.contains(owner)
                || (split.contains(&(owner, parent)) && builders.contains(&(owner, parent, ty))))
        {
            return Err(error());
        }
        record.requires_readback = supported.contains(&(role, field));
    }
    for [field, owner, actions] in rows_of(rows, "PageUses50")? {
        let error = || format!("Invalid page usage proof {field}");
        let record = items.get(&binding_key(field, "Dialog")).ok_or_else(error)?;
        if record.field != field
            || record.owner != owner
            || record.role != "Dialog"
            || !uses.insert(field)
            || actions != "-"
                && actions.split(',').any(|a| {
                    !matches!(
                        a,
                        "DialogSetVisible" | "DialogIsVisible" | "DialogSetPositionRelative"
                    )
                })
        {
            return Err(error());
        }
    }
    for record in items.values_mut() {
        if supported.contains(&(record.role, record.field)) {
            if !uses.contains(record.field) {
                return Err(format!("Missing selection usage proof {}", record.field));
            }
            record.requires_readback = true;
        }
    }
    for [role, field, owner, digest] in rows_of(rows, "SelectionReadback50")? {
        let error = || format!("Invalid selection readback {field}");
        let record = items.get_mut(&binding_key(field, role)).ok_or_else(error)?;
        if record.role != role
            || record.field != field
            || record.owner != owner
            || record.digest.replace(digest).is_some()
            || (role == "Control" && !record.requires_readback)
        {
            return Err(error());
        }
    }
    Ok(items)
}

// The emitter renames its own locals to avoid shadowing globals. Normalize
// only its reserved loop variables, never strings or arbitrary identifiers.
fn local(word: &str) -> &str {
    let Some(name) = word.strip_prefix("umsLocal_") else {
        return word;
    };
    let name = name.trim_end_matches('_');
    let numbered = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    if matches!(name, "k" | "mask" | "p")
        || name.strip_prefix("slot").is_some_and(numbered)
        || name.strip_prefix('i').is_some_and(numbered)
    {
        name
    } else {
        word
    }
}

struct Phase<'a> {
    words: Vec<&'a str>,
    ranges: HashMap<&'a str, Option<(usize, usize)>>,
}
impl<'a> Phase<'a> {
    fn new(body: Words<'a>) -> Self {
        let words = body.iter().map(|w| local(w)).collect::<Vec<_>>();
        let mut ranges = HashMap::new();
        let mut end = words.len();
        for (i, &word) in words.iter().enumerate().rev() {
            if i >= 2 && words[i - 2..i] == ["k", "="] && word.starts_with("\"A") {
                ranges
                    .entry(word.trim_matches('"'))
                    .and_modify(|v| *v = None)
                    .or_insert(Some((i + 1, end)));
                end = i;
            }
        }
        Self { words, ranges }
    }
    fn section(&self, key: &str) -> Result<(usize, Words<'_>)> {
        let &(start, end) = self
            .ranges
            .get(key)
            .and_then(Option::as_ref)
            .ok_or_else(|| format!("Missing or duplicate selection route {key}"))?;
        Ok((start, &self.words[start..end]))
    }
}

fn slots(target: &str) -> Result<String> {
    let mut indices = String::new();
    for w in lex(target)?.windows(3) {
        if w[0] == "["
            && w[2] == "]"
            && w[1]
                .strip_prefix("slot")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
        {
            indices += &format!(r#"+"_"+IntToString({})"#, w[1]);
        }
    }
    Ok(indices)
}

struct Routes<'a> {
    save: Phase<'a>,
    check: Phase<'a>,
    replay: Phase<'a>,
}
impl Routes<'_> {
    fn verify(&self, key: &str, record: &Claim, bodies: &Bodies) -> Result<()> {
        let Claim {
            field,
            owner,
            parent,
            role,
            ..
        } = *record;
        let (_, save) = self.save.section(key)?;
        let (_, check) = self.check.section(key)?;
        let (position, replay) = self.replay.section(key)?;
        let target = owner.replace("[i", "[slot");
        if !has(save, &format!("{target}=={field}"))?
            || !has(save, r#"UMS_SaveInt(k+"Alias",1)"#)?
            || !has(save, r#"UMS_SaveInt(k+"Peer"+IntToString(mask),-1)"#)?
        {
            return Err(format!("Missing selection capture for {field}"));
        }
        let preflight = locate(check, r#"UMSF48_CheckSelection(k,UMS_LoadInt(k+"Alias"),"#)?
            .ok_or_else(|| format!("Missing selection preflight for {field}"))?;
        let assignment = locate(replay, &format!("{field}={target};"))?
            .ok_or_else(|| format!("Missing selection replay for {field}"))?;
        if !has(replay, r#"UMS_LoadInt(k+"Peer"+IntToString(mask))"#)? {
            return Err(format!("Missing selection peer for {field}"));
        }
        let prefix = binding_key(owner, role);
        let indices = slots(&target)?;
        let address = format!(r#""{prefix}"{indices}"#);
        let page = role == "Dialog";
        if page || (parent != "-" && record.raw.is_some()) {
            let helper = format!("UMSF48_Selected{prefix}");
            let call = format!("{helper}(k)");
            let expected = if page {
                format!(r#"!UMS_LoadBool({address}+"Live")"#)
            } else {
                format!(
                    r#"UMS_LoadInt({address}+"Raw48")!={}+2"#,
                    record.raw.unwrap_or_default()
                )
            };
            if count(check, &call)? != 1
                || locate(check, &call)?.is_none_or(|i| i <= preflight)
                || !has(bodies.get(&helper)?, &expected)?
                || self.replay.section(&prefix)?.0 >= position
            {
                return Err(format!("Missing selection target preflight for {field}"));
            }
        }
        if page {
            if !has(save, &format!(r#"UMS_SaveInt(k+"Empty50",{field});"#))?
                || !has(check, r#""I"+k+"Empty50""#)?
                || !has(replay, &format!(r#"{field}=UMS_LoadInt(k+"Empty50");"#))?
            {
                return Err(format!("Missing dialog reference proof for {field}"));
            }
        } else if parent != "-" {
            let parent = parent.replace("[i", "[slot");
            let guard = format!("UMSF48_SelectionOwner({address},{target},{parent})");
            if count(replay, &guard)? != 1
                || locate(replay, &guard)?.is_none_or(|i| i >= assignment)
            {
                return Err(format!("Missing selection owner guard for {field}"));
            }
        }
        Ok(())
    }
}

fn readback(key: &str, record: &Claim, words: Words, ends: &[usize], index: &Bodies) -> Result<()> {
    let field = record.field;
    let name = format!("UMSF50_Selection{key}");
    let Some(digest) = record.digest else {
        if record.requires_readback || words.contains(&name.as_str()) {
            return Err(format!("Missing selection readback {field}"));
        }
        return Ok(());
    };
    let mut sites = words
        .iter()
        .enumerate()
        .filter(|(_, w)| **w == name)
        .map(|(i, _)| i);
    let (Some(first), Some(last), None) = (sites.next(), sites.next(), sites.next()) else {
        return Err(format!("Invalid selection readback {field}"));
    };
    if first == 0
        || words[first - 1] != "bool"
        || !words[first + 1..].starts_with(&["(", ")", "{"])
        || fingerprint(&words[first - 1..=ends[first + 3]]) != digest
    {
        return Err(format!("Modified selection readback {field}"));
    }
    let &(start, end) = index
        .ranges
        .get(PREP)
        .and_then(Option::as_ref)
        .ok_or("Missing layout phase")?;
    let guard = galaxy!("SelectionCheck50").trim_end().replace("@key", key);
    if last < start + 3
        || last >= end
        || !has(&words[start..last], "UMSX_EndLayout(")?
        || !words[last - 3..end].starts_with(&lex(&guard)?)
    {
        return Err(format!("Selection readback must follow layout {field}"));
    }
    Ok(())
}

pub fn verify(words: Words, rows: &[String]) -> Result<usize> {
    let items = claims(rows)?;
    if items.is_empty() {
        return Ok(0);
    }
    let ends = endpoints(words)?;
    let index = Bodies::new(words, &ends);
    let routes = Routes {
        save: Phase::new(index.get(SAVE)?),
        check: Phase::new(index.get(CHECK)?),
        replay: Phase::new(index.get(RESET)?),
    };
    if items.values().any(|r| r.parent != "-") && count(words, galaxy!("SelectionOwner48"))? != 1 {
        return Err("Missing or modified selection owner validation".into());
    }
    for (key, record) in &items {
        routes.verify(key, record, &index)?;
        readback(key, record, words, &ends, &index)?;
    }
    Ok(items.len())
}
