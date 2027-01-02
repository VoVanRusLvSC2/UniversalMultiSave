//! Windows allocated by a waiting worker can escape into an indexed
//! field. The lifetime is per invocation, even after the slot is reused.
use super::{
    binding_key, ident, native, once, paired_delimiters, positions, tokens, BTreeMap, BTreeSet,
    Words,
};
use crate::{calls::Syntax, frames::registrations::patch};
pub const RUNTIME: &str = galaxy!("WorkerDraw127");
const TAG: &str = "WorkerDraw127\tDialog\t";
const DETAIL:&str="Waiting allocation. Independent lifetimes, child order, public slots and private frame references checked.";
const FWD:&str="void UMSO127_New(string key,int id);\nvoid UMSO127_Add(int id,int child,int kind);\nvoid UMSO127_Release(string key,int id);\nint UMSO127_Pack(string key,int id,bool item);\nbool UMSO127_Valid(string key,int raw,bool item);\nint UMSO127_Read(string key,int raw,bool item);\nint UMSO127_Get(string slot);\n";
const HOOKS: [&str; 3] = [
    "UMSW_Fields(i,k,true);",
    "current=UMS_LoadInt(k+\"id\");",
    "UMSW_Fields(i,k,false);",
];
pub struct Episode {
    pub path: String,
    width: usize,
    worker: usize,
    // map (worker -> integer spill slot -> child instead of window)
    refs: BTreeMap<usize, BTreeMap<usize, bool>>,
    births: usize,
    items: usize,
    drops: usize,
    parks: usize,
}
type Edit = (usize, usize, String);
fn unique(w: Words, needle: Words) -> Option<usize> {
    let mut hits = positions(w, needle);
    let at = hits.next()?;
    hits.next().is_none().then_some(at)
}
fn fixed_id(w: Words, i: usize) -> Option<usize> {
    w.get(i)?.strip_prefix("UMSW_Run")?.parse().ok()
}
fn worker(w: Words, pairs: &[usize], at: usize) -> Option<(usize, usize, usize)> {
    let i = (1..at).rev().find(|&j| {
        w[j - 1] == "bool"
            && fixed_id(w, j).is_some()
            && w[j + 1..].starts_with(&["(", ")", "{"])
            && pairs[j + 3] > at
    })?;
    Some((fixed_id(w, i)?, i + 3, pairs[i + 3]))
}
fn member<'a>(w: Words<'a>, at: usize, pairs: &[usize]) -> Option<(&'a str, usize)> {
    if w[at] != "=" {
        return None;
    }
    let i = if w[at - 1] == "]" {
        pairs[at - 1].checked_sub(1)?
    } else {
        at - 1
    };
    ident(w[i]).then_some((w[i], i))
}
fn spill(w: Words, pairs: &[usize], a: usize, b: usize, var: &str) -> BTreeSet<usize> {
    let mut result = BTreeSet::new();
    for at in positions(&w[a..b], &[var]).map(|x| a + x) {
        let j = if w[at + 1] == "[" {
            pairs[at + 1] + 1
        } else {
            at + 1
        };
        if w[j] == "=" && w[j + 2..].starts_with(&["[", "uwSlot", "]", ";"]) {
            if let Some(ix) = w[j + 1]
                .strip_prefix("uwDataint")
                .and_then(|n| n.parse::<usize>().ok())
            {
                result.insert(ix);
            }
        }
    }
    result
}
fn add_ref(e: &mut Episode, worker: usize, ix: usize, child: bool) -> Option<()> {
    let entry = e.refs.entry(worker).or_default();
    if entry.insert(ix, child).is_some_and(|c| c != child) {
        return None;
    }
    Some(())
}
impl Episode {
    fn key(&self) -> String {
        binding_key(&self.path, "Dialog")
    }
    pub fn name(&self) -> String {
        format!("UMSO127_Apply{}", self.key())
    }
    pub fn note(&self) -> String {
        format!(
            "{TAG}{}\t{}",
            self.path,
            serde_json::to_string(&(
                &self.path,
                self.width,
                self.worker,
                &self.refs,
                self.births,
                self.items,
                self.drops,
                self.parks
            ))
            .unwrap()
        )
    }
    pub fn verdict(&self) -> String {
        format!("Supported\tDialog\t{}\t{DETAIL}", self.path)
    }
    pub fn code(&self) -> String {
        let key = self.key();
        let name = self.name();
        let path = self.path.replace("[i0]", "[umsIndex]");
        let width = self.width;
        format!(
            r#"bool {name}(int phase) {{
    int umsIndex=0;
    int value;
    string slot;
    if (!UMSO127_Surface("{key}",phase)) {{ return false; }}
    while (umsIndex<{width}) {{
        slot="{key}public"+IntToString(umsIndex);
        if (phase==0) {{
            value=UMSO127_Pack("{key}",{path},false);
            if (value==0) {{ return false; }}
            UMS_SaveInt(slot,value);
        }}
        else {{
            value=UMS_LoadInt(slot);
            if (!UMSO127_Valid("{key}",value,false)) {{ return false; }}
            if (phase==2) {{ {path}=UMSO127_Read("{key}",value,false); }}
            if (phase>=2 && UMSO127_Pack("{key}",{path},false)!=value) {{ return false; }}
        }}
        umsIndex+=1;
    }}
    return true;
}}"#
        )
    }
    fn io(&self, phase: usize) -> String {
        let key = self.key();
        let mut code = String::new();
        for (worker, slots) in &self.refs {
            let when = if phase == 0 { "uwOwner[i]" } else { "owner" };
            code += &format!("\n    if ({when}=={worker}) {{\n");
            for (ix, item) in slots {
                let (tag, read) = if *ix == 0 {
                    (
                        format!(r#"k+"{key}cursor""#),
                        r#"UMSO127_Get("UMS.cursor127."+IntToString(i))"#.to_owned(),
                    )
                } else {
                    (format!("k+\"int{ix}\""), format!("uwDataint{ix}[i]"))
                };
                let token = format!("UMS_LoadInt({tag})");
                let unpack = format!("UMSO127_Read(\"{key}\",{token},{item})");
                let line = match phase {
                    0 => format!(
                        r#"if (UMSO127_Pack("{key}",{read},{item})==0) {{ DataTableSetString(true,"UMS.Block","Unknown waiting window"); return false; }} UMS_SaveInt({tag},UMSO127_Pack("{key}",{read},{item}));"#
                    ),
                    1 => format!(
                        r#"if (!UMSO127_Valid("{key}",{token},{item})) {{ return false; }}"#
                    ),
                    _ if *ix == 0 => {
                        format!("DataTableSetInt(true,\"UMS.cursor127.\"+IntToString(i),{unpack});")
                    }
                    _ => format!("{read}={unpack};"),
                };
                code += &format!("        {line}\n");
            }
            code += "    }\n";
        }
        code
    }
}

fn infer(
    path: &str,
    width: usize,
    src: Words,
    map: Words,
    w: Words,
    pairs: &[usize],
) -> Option<(Episode, Vec<Edit>, Vec<Edit>)> {
    let base = tokens(path.strip_suffix("[i0]")?).ok()?;
    let find = |words: Words| {
        positions(words, &base)
            .filter(|i| {
                let rest = &words[i + base.len()..];
                rest.first() == Some(&"[")
                    && rest.get(2..).is_some_and(|s| {
                        s.starts_with(&["]", "=", "DialogLastCreated", "(", ")", ";"])
                    })
            })
            .collect::<Vec<_>>()
    };
    if find(src).len() != 1 || !find(map).is_empty() {
        return None;
    }
    let sites = find(w);
    let [at] = sites[..] else { return None };
    let axis = w[at + base.len() + 1];
    if !ident(axis) {
        return None;
    }
    let (id, open, close) = worker(w, pairs, at)?;
    let segment = &w[open..close];
    if !segment.contains(&"UMSW_Park")
        || segment.iter().any(|t| {
            t.starts_with("UMSO123_")
                || t.starts_with("UMSW97_")
                || t.starts_with("DialogControlCreate")
                || t.starts_with("UMSX_DialogControlCreate")
        })
    {
        return None;
    }
    let mut e = Episode {
        path: path.into(),
        width,
        worker: id,
        refs: BTreeMap::new(),
        births: 0,
        items: 0,
        drops: 0,
        parks: 0,
    };
    let key = e.key();
    let mut edits = vec![(open, open, " int umsWindow127=0;".to_owned())];
    let mut in_map = vec![];
    let mut windows = BTreeSet::new();
    let mut vars = BTreeMap::new();
    let mut seen = false;
    let mut child = false;
    let mut parked = false;
    let mut resumed_cursor = false;
    let mut late = false;
    let mut claim = false;
    let owner = w[at..at + base.len() + 3].concat();
    for i in open + 1..close {
        if i == at {
            if !seen || parked {
                return None;
            }
            late = e.items > 0;
        }
        if w[i] == "UMSW_Claim" && w[i - 2..i] == ["uwSlot", "="] {
            let end = pairs[i + 1] + 1;
            if claim || w[end] != ";" {
                return None;
            }
            claim = true;
            edits.push((end,end,r#" if (uwSlot>0) { umsWindow127=UMSO127_Get("UMS.cursor127."+IntToString(uwSlot)); }"#.to_owned()));
        }
        if w[i..].starts_with(&["DialogCreate", "("]) {
            let end = pairs[i + 1] + 1;
            if w[end] != ";" || !matches!(w[i - 1], "{" | ";" | "}") {
                return None;
            }
            seen = true;
            child = false;
            parked = false;
            e.births += 1;
            edits.push((
                end,
                end,
                format!(" umsWindow127=DialogLastCreated();UMSO127_New(\"{key}\",umsWindow127);"),
            ));
        }
        if w[i] == "UMSW_Park" {
            let end = pairs[i + 1] + 1;
            if w[end] != ";" || !seen {
                return None;
            }
            parked = true;
            e.parks += 1;
            edits.push((end,end,r#" if (uwSlot>0) { DataTableSetInt(true,"UMS.cursor127."+IntToString(uwSlot),umsWindow127); }"#.into()));
        }
        if !seen {
            continue;
        }
        if w[i..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"])
            && i != at + base.len() + 3
        {
            let (f, _) = member(w, i, pairs)?;
            if !segment.windows(3).any(|s| s == ["int", f, ";"]) || !windows.insert(f) {
                return None;
            }
            vars.insert(f, false);
        }
        if let Some(kind) = native(w[i]).strip_prefix("libNtve_gf_CreateDialogItem") {
            if !matches!(kind, "Image" | "Label" | "Button" | "CheckBox")
                || w[i + 1] != "("
                || !w[i].starts_with("UMSX_")
            {
                return None;
            }
            let end = pairs[i + 1] + 1;
            if w[end] != ";" {
                return None;
            }
            if w[i + 2..].starts_with(&["DialogLastCreated", "(", ")", ","]) {
                if parked {
                    resumed_cursor = true;
                    edits.push((i + 2, i + 4, "umsWindow127".into()));
                }
            } else if !windows.contains(w[i + 2]) || w[i + 3] != "," {
                return None;
            }
            edits.push((end,end,format!(" UMSO127_Add(umsWindow127,DialogControlLastCreated(),c_triggerControlType{kind});")));
            e.items += 1;
            child = true;
        }
        if w[i..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
            let (f, _) = member(w, i, pairs)?;
            if !child || !segment.windows(2).any(|s| s == [f, ";"]) {
                return None;
            }
            vars.insert(f, true);
        }
        if w[i..].starts_with(&["UMSX_DialogDestroy", "("]) {
            let local = w[i + 2];
            if !windows.contains(local) || !w[i + 3..].starts_with(&[")", ";"]) {
                return None;
            }
            e.drops += 1;
            edits.push((i-1,i-1,format!(" if ({owner}=={local}) {{ {owner}=c_invalidDialogId; }} UMSO127_Release(\"{key}\",{local});")));
        }
    }
    if !claim || e.items == 0 || e.parks == 0 || !(1..=2).contains(&e.births) {
        return None;
    }
    if !late && windows.is_empty() && e.births == 1 {
        return None;
    }
    // Drop a dead native cursor at the first park when its value is
    // never consumed again. A feed entry can expire during that wait.
    if resumed_cursor {
        add_ref(&mut e, id, 0, false)?;
    } else {
        edits.retain(|(_, _, s)| !s.contains("UMS.cursor127."));
        e.refs.entry(id).or_default();
    }
    for (var, item) in vars {
        for ix in spill(w, pairs, open, close, var) {
            add_ref(&mut e, id, ix, item)?;
        }
        if !item {
            continue;
        }
        // An asynchronous action can borrow a member as its first
        // parameter. Follow the generated handoff through the actual
        // staging variable, and reject a second caller with another input.
        for j in positions(segment, &[var]).map(|k| k + open) {
            if j < 2
                || w[j - 1] != "("
                || !ident(w[j - 2])
                || w[j + 1] != "["
                || w[pairs[j + 1] + 1] != ","
            {
                continue;
            }
            let helper = w[j - 2];
            if native(helper).starts_with("libNtve_")
                || native(helper).starts_with("Dialog")
                || helper.starts_with("UMSX_")
            {
                continue;
            }
            let Some(decl) = positions(map, &["void", helper, "(", "int"]).find(|&at| {
                map[at + 5..].starts_with(&[","])
                    && map[at..].iter().find(|t| matches!(**t, "{" | ";")) == Some(&"{")
            }) else {
                continue;
            };
            let param = map[decl + 4];
            let after = decl + map[decl..].iter().position(|t| *t == "{")? + 1;
            if !map[after + 1..].starts_with(&["=", param, ";"]) {
                continue;
            }
            let stage = map[after];
            if !ident(stage) {
                return None;
            }
            let Some(use_at) = unique(w, &[param, "=", stage, ";"]) else {
                continue;
            };
            let (borrower, a, b) = worker(w, pairs, use_at)?;
            let slots = spill(w, pairs, a, b, param);
            if slots.is_empty() {
                continue;
            }
            if [map, w].iter().any(|code| {
                positions(code, &[helper, "("])
                    .any(|at| at == 0 || code[at - 1] != "void" && code[at + 2] != var)
            }) {
                return None;
            }
            for ix in slots {
                add_ref(&mut e, borrower, ix, true)?;
            }
        }
    }
    if late {
        // Removal helpers receive the array value and its index. The
        // physical window is released only on the destruction branch.
        for i in positions(map, &base) {
            let p = i + base.len();
            if map.get(p) != Some(&"[")
                || !map
                    .get(p + 2..)?
                    .starts_with(&["]", "=", "c_invalidDialogId", ";"])
            {
                continue;
            }
            let tail = &map[p + 6..];
            // The synchronous removal helper may still be native here.
            // The packed proof below requires the routed destroy call
            // immediately after our release, with the same argument.
            let Some(j) = tail
                .iter()
                .take(32)
                .position(|s| matches!(native(s), "DialogDestroy" | "{" | "}"))
            else {
                continue;
            };
            if native(tail[j]) != "DialogDestroy"
                || tail.get(j + 1) != Some(&"(")
                || !tail.get(j + 3..)?.starts_with(&[")", ";"])
            {
                continue;
            }
            let value = tail[j + 2];
            if !ident(value) {
                return None;
            }
            in_map.push((
                p + 5 + j,
                p + 5 + j,
                format!(" UMSO127_Release(\"{key}\",{value});"),
            ));
            e.drops += 1;
        }
        if in_map.is_empty() {
            return None;
        }
    }
    if e.births == 2 && !e.refs.keys().any(|n| *n != id) {
        return None;
    }
    Some((e, edits, in_map))
}

fn edits(t: &Syntax<'_>, ops: Vec<Edit>) -> Vec<Edit> {
    ops.into_iter()
        .map(|(i, j, s)| {
            let at = if i == j {
                t.items[i].end
            } else {
                t.items[i].start
            };
            (at, t.items[j].end, s)
        })
        .collect()
}
pub fn install(
    src: &str,
    map: &mut String,
    frames: &mut String,
    candidates: &BTreeMap<String, usize>,
) -> Result<Vec<Episode>, String> {
    if candidates.is_empty() || !frames.contains("UMSW_Park(") {
        return Ok(vec![]);
    }
    let source = Syntax::parse(src)?;
    let normal = Syntax::parse(map)?;
    let tasks = Syntax::parse(frames)?;
    let [raw, body, w] =
        [&source, &normal, &tasks].map(|s| s.items.iter().map(|t| t.text).collect::<Vec<_>>());
    if raw
        .iter()
        .any(|s| s.starts_with("UMSO127_") || *s == "umsWindow127" || *s == "DialogDestroyAll")
    {
        return Ok(vec![]);
    }
    let pairs = paired_delimiters(&w)?;
    let mut plans = vec![];
    let mut actions = vec![];
    let mut code = vec![];
    let mut owners = BTreeSet::new();
    for (p, n) in candidates {
        let Some((e, changes, ordinary)) = infer(p, *n, &raw, &body, &w, &pairs) else {
            continue;
        };
        if e.refs.keys().any(|a| owners.contains(a)) {
            continue;
        }
        owners.extend(e.refs.keys().copied());
        actions.extend(changes);
        code.extend(ordinary);
        plans.push(e);
    }
    if plans.is_empty() {
        return Ok(plans);
    }
    for (phase, line) in HOOKS.iter().enumerate() {
        let needle = tokens(line)?;
        let Some(at) = unique(&w, &needle) else {
            return Ok(vec![]);
        };
        let end = at + needle.len() - 1;
        actions.push((end, end, plans.iter().map(|e| e.io(phase)).collect()));
    }
    *frames = patch(frames, edits(&tasks, actions))?;
    *map = patch(map, edits(&normal, code))?;
    map.insert_str(0, FWD);
    Ok(plans)
}
pub(super) fn verify(w: Words, rows: &[String]) -> Result<bool, String> {
    let mut entries = vec![];
    let mut owners = BTreeSet::new();
    for row in rows.iter().filter(|s| s.starts_with(TAG)) {
        let data = row.splitn(4, '\t').nth(3).ok_or("Malformed waiting UI")?;
        let (path, width, worker, refs, births, items, drops, parks) =
            serde_json::from_str(data).map_err(|e| e.to_string())?;
        let e = Episode {
            path,
            width,
            worker,
            refs,
            births,
            items,
            drops,
            parks,
        };
        if e.note() != *row
            || !rows.contains(&e.verdict())
            || !e.path.ends_with("[i0]")
            || !(1..=64).contains(&e.width)
            || e.refs.keys().any(|n| !owners.insert(*n))
            || !(1..=2).contains(&e.births)
            || e.items == 0
            || e.parks == 0
        {
            return Err("Invalid waiting allocation".into());
        }
        let name = e.name();
        once(w, &e.code())?;
        for phase in 0..4 {
            once(
                w,
                &format!("if(!{name}({phase})){{return UMSF54_OrderIssue({phase},\"{name}\");}}"),
            )?;
        }
        let key = e.key();
        let mut births = 0;
        let mut drops = 0;
        for i in positions(w, &["UMSO127_New", "("]) {
            if w.get(i + 2) == Some(&format!("\"{key}\"").as_str()) {
                if !w[i + 3..].starts_with(&[",", "umsWindow127", ")", ";"])
                    || !w[..i].ends_with(&["umsWindow127", "=", "DialogLastCreated", "(", ")", ";"])
                {
                    return Err("Lost waiting publication".into());
                }
                births += 1;
            }
        }
        for i in positions(w, &["UMSO127_Release", "("]) {
            if w.get(i + 2) == Some(&format!("\"{key}\"").as_str()) {
                if !w[i + 5..].starts_with(&[
                    ")",
                    ";",
                    "UMSX_DialogDestroy",
                    "(",
                    w[i + 4],
                    ")",
                    ";",
                ]) {
                    return Err("Lost worker retirement".into());
                }
                drops += 1;
            }
        }
        let signature = format!("bool UMSW_Run{}() {{", e.worker);
        let head = tokens(&signature)?;
        let start = unique(w, &head).ok_or("Missing draw worker")? + head.len() - 1;
        let end = paired_delimiters(w)?[start];
        let worker = &w[start..end];
        if births != e.births
            || drops != e.drops
            || positions(worker, &["UMSO127_Add", "("]).count() != e.items
            || positions(worker, &["UMSW_Park", "("]).count() != e.parks
            || positions(worker, &["DialogCreate", "("]).count() != births
        {
            return Err(format!("Incomplete waiting UI {}", e.path));
        }
        entries.push(e);
    }
    if entries.is_empty() {
        if w.iter().any(|s| s.starts_with("UMSO127_")) {
            return Err("Missing worker draw evidence".into());
        }
        return Ok(false);
    }
    once(w, FWD)?;
    once(w, RUNTIME)?;
    for (phase, line) in HOOKS.iter().enumerate() {
        let mut code = line.to_string();
        for e in &entries {
            code += &e.io(phase);
        }
        once(w, &code)?;
    }
    Ok(true)
}
