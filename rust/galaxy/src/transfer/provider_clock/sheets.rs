//! Private continuations can share a transient modal window. Slice the
//! constructor at the UI boundary. Never call the original game entry on load.
use super::{binding_key, function, ident, once, tokens, Tree, Words, SITES};
use crate::{frames::registrations::patch, keys::fingerprint, packed::positions};
use std::collections::{BTreeMap, BTreeSet};
const RUNTIME: &str = galaxy!("ProviderSheet132");
const TAG: &str = "Continuation132\ttrigger\t";
type Cells = BTreeMap<String, String>;
struct Sheet {
    parent: String,
    cells: Cells,
    create: String,
}
fn collect(tree: &Tree, r: std::ops::Range<usize>, cells: &mut Cells, nested: bool) -> Option<()> {
    let w = tree.w;
    let mut kind = None;
    let mut bound = BTreeMap::new();
    for i in r.clone() {
        if w[i..].starts_with(&["const", "int"]) && w[i + 3] == "=" {
            if let Ok(n) = w[i + 4].parse::<usize>() {
                bound.insert(w[i + 2], n);
            }
        }
        if w[i] == "for" && nested {
            let end = tree.pairs[i + 1];
            let index = w[i + 3];
            let stop = (i + 4..end).find(|&j| w[j] == ";")?;
            let limit = w[stop - 1];
            if !ident(index)
                || !ident(limit)
                || w[i + 2..end] != tokens(&format!(";{index}<={limit};{index}+=1")).ok()?
                || i < 4
                || w[i - 4..i] != [index, "=", "0", ";"]
            {
                return None;
            }
            let n = *bound.get(limit)?;
            if n > 63 {
                return None;
            }
            bound.insert(index, n);
        }
        if w[i + 1] == "(" && ident(w[i]) {
            match w[i] {
                "DialogCreate" if !nested => (),
                "libNtve_gf_CreateDialogItemButton" => kind = Some("Button"),
                "libNtve_gf_CreateDialogItemLabel" => kind = Some("Label"),
                "DialogLastCreated"
                | "DialogControlLastCreated"
                | "DialogSetImage"
                | "DialogSetVisible"
                | "PlayerGroupAll"
                | "DialogControlSetVisible"
                | "TextExpressionAssemble"
                | "TextExpressionSetToken"
                | "StringExternal"
                | "StringToText"
                | "Color"
                | "ColorWithAlpha"
                | "for"
                | "libNtve_gf_SetDialogItemImage"
                | "libNtve_gf_SetDialogItemImage2"
                | "libNtve_gf_SetDialogItemColor"
                | "libNtve_gf_SetDialogItemDesaturated"
                | "libNtve_gf_SetDialogItemStyle" => (),
                f if !nested && w[i + 2..].starts_with(&[")", ";"]) => {
                    let child = function(tree, f)?;
                    collect(tree, child, cells, true)?;
                    kind = None;
                }
                _ => return None,
            }
        }
        if !w[i..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
            continue;
        }
        let start = (r.start..i)
            .rev()
            .find(|&j| matches!(w[j], ";" | "{" | "}"))?
            + 1;
        if !ident(w[start]) {
            return None;
        }
        let mut names = vec![w[start].to_owned()];
        let mut j = start + 1;
        while j < i {
            if w[j] == "." && ident(w[j + 1]) {
                for name in &mut names {
                    *name += &format!(".{}", w[j + 1]);
                }
                j += 2;
            } else if w[j] == "[" && w[j + 2] == "]" {
                let values = if let Ok(n) = w[j + 1].parse::<usize>() {
                    n..=n
                } else {
                    0..=*bound.get(w[j + 1])?
                };
                names = names
                    .iter()
                    .flat_map(|stem| values.clone().map(move |k| format!("{stem}[{k}]")))
                    .collect();
                j += 3;
            } else {
                return None;
            }
        }
        for f in names {
            if cells.insert(f, kind?.into()).is_some() {
                return None;
            }
        }
    }
    Some(())
}
impl Sheet {
    fn parse(tree: &Tree, entry: &str) -> Option<Self> {
        let w = tree.w;
        let r = function(tree, entry)?;
        let first = r.clone().find(|&i| w[i] == "DialogCreate")?;
        let mut end = r.end;
        for i in first..r.end {
            if w[i..].starts_with(&[
                "DialogSetVisible",
                "(",
                "DialogLastCreated",
                "(",
                ")",
                ",",
                "PlayerGroupAll",
                "(",
                ")",
                ",",
                "true",
                ")",
                ";",
            ]) {
                let after = i + 13;
                if w[after..r.end]
                    .iter()
                    .any(|t| t.starts_with("Trigger") || *t == "Wait")
                {
                    end = after;
                }
                break;
            }
        }
        let pub_at = first + once(&w[first..end], "=DialogLastCreated();").ok()?.start;
        if !ident(w[pub_at - 1]) || w[pub_at - 2] != ";" {
            return None;
        }
        let parent = w[pub_at - 1].to_owned();
        let mut cells = Cells::new();
        collect(tree, first..end, &mut cells, false)?;
        if cells.is_empty() || cells.len() > 128 {
            return None;
        }
        let mut create = String::new();
        for pos in r.start..first {
            if w[pos] == "int" && w[pos + 2] == ";" && w[first..end].contains(&w[pos + 1]) {
                let var = w[pos + 1];
                let eq = (pos + 3..first).find(|&k| w[k] == var && w[k + 1] == "=")?;
                w[eq + 2].parse::<i32>().ok()?;
                if w[eq + 3] != ";" {
                    return None;
                }
                create += &format!("int {var}={};\n", w[eq + 2]);
            }
        }
        for i in first..end {
            if w[i] == "=" && !matches!(w[i + 1], "DialogLastCreated" | "DialogControlLastCreated")
            {
                return None;
            }
            // The sheet is emitted into the worker prelude after the
            // observer pass. Journal UI operations like the other workers.
            if w.get(i + 1) == Some(&"(") && crate::observers::TARGETS.contains(w[i]) {
                create += "UMSX_";
            }
            create += w[i];
            create += if w[i] == ";" { "\n" } else { " " };
        }
        Some(Self {
            parent,
            cells,
            create,
        })
    }
    fn code(&self) -> String {
        let key = binding_key(&self.parent, "Dialog");
        let p = &self.parent;
        let mut calls = String::new();
        for (f, t) in &self.cells {
            let k = binding_key(f, "Control");
            calls+=&format!("    if (!UMSP132_Cell(\"{key}{k}\",{f},{p},c_triggerControlType{t},phase)) {{ return false; }}\n");
        }
        format!(
            r#"void UMSP132_{key}Create() {{
{}
}}
bool UMSP132_{key}Visit(int phase) {{
    if (phase==2 && !UMSP132_{key}Current()) {{
        UMSP132_{key}Create();
        UMSP132_{key}Adopt();
    }}
    if (phase!=1 && !UMSP132_{key}Current()) {{ return false; }}
{calls}    return true;
}}"#,
            self.create
        )
    }
    fn stamp(&self) -> String {
        let key = binding_key(&self.parent, "Dialog");
        let p = &self.parent;
        format!(
            r#"int umsp132{key}Id;
int umsp132{key}Epoch=-1;
void UMSP132_{key}Adopt() {{
    umsp132{key}Id={p};
    umsp132{key}Epoch=uxDialogEpoch;
}}
bool UMSP132_{key}Current() {{
    return umsp132{key}Epoch==uxDialogEpoch && umsp132{key}Id>0 && {p}==umsp132{key}Id;
}}"#
        )
    }
    fn owns(&self, w: Words) -> bool {
        w.contains(&self.parent.as_str())
            || self
                .cells
                .keys()
                .any(|f| w.contains(&f.split(['[', '.']).next().unwrap()))
    }
}

struct Wait {
    path: String,
    owner: u32,
    steps: usize,
    callback: Option<String>,
    hash: String,
}
impl Wait {
    fn inspect(tree: &Tree, rows: &[String], path: &str, owner: u32) -> Option<Self> {
        if !ident(path) || owner == 0 {
            return None;
        }
        let w = tree.w;
        let worker = format!("UMSW_Run{owner}");
        let r = function(tree, &worker)?;
        let b = &w[r.clone()];
        let entry = format!("UMSW_LibraryEntry{owner}");
        let dispatch = &w[function(tree, &entry)?];
        let tail = format!("if(!runActions){{return true;}} return {worker}();");
        if dispatch!=tokens(&tail).ok()? && dispatch!=tokens(&format!("if(!testConds && runActions && uwHead[{owner}]>0){{return {worker}();}} if(testConds && !{path}_Func(true,false)){{return false;}}{tail}")).ok()?{return None;}
        once(
            b,
            &format!("uwSlot=UMSW_Claim({owner});uwParent=UMSW_Parent(uwMap[{owner}],uwSlot);"),
        )
        .ok()?;
        once(b, "uwPc=uwStep[uwSlot]; uwDelay=uwDeadline[uwSlot];").ok()?;
        let mut steps = 0;
        for i in positions(b, &["UMSW_Park", "("]) {
            steps += 1;
            let prefix = format!("if(uwPc=={steps}){{uwPc=0;}}else if(uwPc==0){{uwDelay=");
            let range = once(b, &prefix).ok()?;
            if !matches!(b.get(range.end..i)?, [_, ";", "uwSlot", "="]) {
                return None;
            }
            let alloc=once(b,&format!("uwSlot=UMSW_Park({owner},{steps},uwDelay,uwMap[{owner}]);if(uwSlot>0){{uwParentId[uwSlot]=uwParent;}}if(uwSlot>0){{uwReal[uwSlot]=true;uwDeadline[uwSlot]=UMSX_TimerGetElapsed(uwClock)+uwDelay;")).ok()?;
            let mut j = alloc.end;
            let mut saved = 0;
            while b[j].starts_with("uwData") {
                let [col, "[", "uwSlot", "]", "=", var, ";"] = b.get(j..j + 7)? else {
                    return None;
                };
                if !ident(var)
                    || !b[..range.start]
                        .windows(7)
                        .any(|s| s == [*var, "=", *col, "[", "uwSlot", "]", ";"])
                {
                    return None;
                }
                j += 7;
                saved += 1;
            }
            if saved == 0
                || !b[j..]
                    .starts_with(&tokens("} if(!UMSW_Sleep(uwSlot,uwDelay)){return true;}").ok()?)
            {
                return None;
            }
        }
        if steps == 0 || b.iter().filter(|&&s| s == "UMSW_Sleep").count() != steps + 1 {
            return None;
        }
        let dispatched = positions(b, &["TriggerExecute", "("])
            .map(|j| b[j + 2])
            .collect::<BTreeSet<_>>();
        let callback = if dispatched.len() == 1 {
            let target = *dispatched.first()?;
            if !ident(target)
                || !b
                    .windows(4)
                    .any(|s| s == ["TriggerIsEnabled", "(", target, ")"])
            {
                return None;
            }
            Some(target.to_owned())
        } else if dispatched.is_empty() {
            None
        } else {
            return None;
        };
        let prefix = format!("LibraryDispatchWitness\ttrigger\t{path}\towner {owner},");
        let click = format!("LibraryClick\t{owner}\t{path}\t");
        if !rows
            .iter()
            .any(|l| l.starts_with(&prefix) && callback.as_ref().is_none_or(|t| l.contains(t)))
            || !rows.iter().any(|l| {
                l.starts_with(&format!("LibraryEffects\ttrigger\t{path}\t"))
                    && l.contains("interface:")
            })
            || b.contains(&"EventDialogControl") && !rows.iter().any(|l| l.starts_with(&click))
        {
            return None;
        }
        let hash = fingerprint(&b.join(" "));
        Some(Self {
            path: path.to_owned(),
            owner,
            steps,
            callback,
            hash,
        })
    }
    fn verdict(&self) -> String {
        format!("Supported\ttrigger\t{}\tPrivate continuation {}. Verified real-time resume sites, captured locals, callback bindings and provider UI before dispatch.",self.path,self.owner)
    }
    fn note(&self, window: &str, gate: &str, digest: &str) -> String {
        format!(
            "{TAG}{}\t{}\t{}\t{}\t{window}\t{gate}\t{digest}",
            self.path, self.owner, self.steps, self.hash
        )
    }
    fn guard(&self, phase: usize, key: &str, gate: &str) -> String {
        let id = self.owner;
        let n = self.steps;
        let name = format!("UMSP132_{key}Visit");
        let active = if gate.is_empty() {
            "true".to_owned()
        } else {
            format!("TriggerIsEnabled({gate})")
        };
        let live=format!("uwStep[i]<1 || uwStep[i]>{n} || !uwReal[i] || uwClock==null || uwTrigger[i]!=uwMap[{id}] || uwMap[{id}]!={} || TriggerGetFunction(uwMap[{id}])!=\"UMSW_LibraryEntry{id}\"",self.path);
        match phase {
            0 => format!(
                r#"if (uwOwner[i]=={id}) {{
    UMS_SaveBool(k+"show132",{active});
    UMS_SaveInt(k+"pc132",uwStep[i]+1);
    if ({live} || ({active} && !{name}(0))) {{ DataTableSetString(true,"UMS.Block","Missing modal frame "+k); return false; }}
}}"#
            ),
            1 => format!(
                r#"if (owner=={id} && (step<1 || step>{n} || step+1!=UMS_LoadInt(k+"pc132") || !UMS_LoadBool(k+"rt") || (UMS_LoadBool(k+"show132") && !{name}(1)))) {{
    DataTableSetString(true,"UMS.Block","Invalid modal frame "+k); return false;
}}"#
            ),
            _ => format!(
                r#"if (uwOwner[i]=={id} && ({live} || uwStep[i]+1!=UMS_LoadInt(k+"pc132") || UMS_LoadBool(k+"show132")!=({active}) || ({active} && !{name}(2)))) {{
    DataTableSetString(true,"UMS.VerifyError","Changed modal frame "+k); return false;
}}"#
            ),
        }
    }
}
fn sites(t: &Tree) -> Option<[usize; 3]> {
    let mut result = [0; 3];
    for (i, (name, needle)) in SITES.iter().enumerate() {
        let a = once(t.w, needle).ok()?.start;
        if !function(t, name)?.contains(&a) {
            return None;
        }
        result[i] = a;
    }
    Some(result)
}
fn bind(
    wait: &Wait,
    tree: &Tree,
    sheets: &BTreeMap<String, Sheet>,
    targets: &BTreeMap<&str, u32>,
) -> Option<(String, String)> {
    let body = &tree.w[function(tree, &format!("UMSW_Run{}", wait.owner))?];
    if let Some(parent) = sheets.keys().find(|p| body.contains(&p.as_str())) {
        return Some((parent.clone(), String::new()));
    }
    let mut candidates = sheets.values().filter(|s| s.owns(body));
    let first = candidates.next()?;
    if candidates.next().is_none() {
        return Some((first.parent.clone(), String::new()));
    }
    let Some(target) = wait.callback.as_deref() else {
        return None;
    };
    let other = &tree.w[function(tree, &format!("UMSW_Run{}", targets.get(target)?))?];
    let mut choices = sheets.values().filter(|s| s.owns(body) && s.owns(other));
    let unique = choices.next()?;
    choices
        .next()
        .is_none()
        .then(|| (unique.parent.clone(), target.to_owned()))
}
fn digest(text: &str) -> Option<String> {
    Some(fingerprint(&tokens(text).ok()?.join(" ")))
}

fn stamped(script: &str, sources: &[String]) -> Option<(String, BTreeMap<String, Sheet>)> {
    let syntax = crate::calls::Syntax::parse(script).ok()?;
    let w = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let mut sheets = BTreeMap::new();
    let mut changes = vec![];
    let mut prelude = RUNTIME.to_owned();
    prelude.push('\n');
    for source in sources {
        if !source.contains("DialogCreate") {
            continue;
        }
        let lib = tokens(source).ok()?;
        let tree = Tree::new(&lib, false).ok()?;
        for i in positions(&lib, &["void"]) {
            if lib.get(i + 2..i + 5) != Some(&["(", ")", "{"][..]) {
                continue;
            }
            let name = lib[i + 1];
            let mut calls = positions(&w, &[name, "(", ")", ";"]).collect::<Vec<_>>();
            if calls.len() != 1 {
                continue;
            }
            let Some(sheet) = Sheet::parse(&tree, name) else {
                continue;
            };
            let p = &sheet.parent;
            let key = binding_key(p, "Dialog");
            let retire = format!("UMSX_DialogDestroy({p});");
            let Ok(site) = once(&w, &retire) else {
                continue;
            };
            let at = syntax.items[site.end - 1].end;
            changes.push((at, at, format!("umsp132{key}Epoch=-1;")));
            let pos = syntax.items[calls.pop()? + 3].end;
            changes.push((pos, pos, format!("UMSP132_{key}Adopt();")));
            prelude += &sheet.stamp();
            prelude += "\n";
            prelude += &sheet.code();
            prelude += "\n";
            if sheets.insert(p.clone(), sheet).is_some() {
                return None;
            }
        }
    }
    if sheets.is_empty() {
        return None;
    }
    Some((prelude + &patch(script, changes).ok()?, sheets))
}
pub fn install(
    script: &mut String,
    rows: &mut Vec<String>,
    sources: &[String],
    notes: &[String],
    frame_notes: &[String],
) -> Result<(), String> {
    if !rows.iter().any(|r| r.starts_with("Published131\t")) || script.contains("UMSP132_") {
        return Ok(());
    }
    let Some((observed, sheets)) = stamped(script, sources) else {
        return Ok(());
    };
    let syntax = crate::calls::Syntax::parse(&observed)?;
    let w = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let tree = Tree::new(&w, false)?;
    let Some(sites) = sites(&tree) else {
        return Ok(());
    };
    // Completion appends the dispatch and click witnesses after the
    // adapter is emitted. Use the same evidence here without publishing
    // duplicate rows or inferring the target from its name.
    let evidence = rows
        .iter()
        .chain(notes)
        .chain(frame_notes)
        .flat_map(|r| r.lines())
        .filter(|s| {
            matches!(
                s.split('\t').next(),
                Some("LibraryEffects" | "LibraryDispatchWitness" | "LibraryClick")
            )
        })
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut workers = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        let Some((f, detail)) = r
            .strip_prefix("Partial\ttrigger\t")
            .and_then(|v| v.split_once('\t'))
        else {
            continue;
        };
        let Some(owner) = detail
            .strip_prefix("Private frame ")
            .and_then(|s| s.split_once(' '))
            .and_then(|(id, _)| id.parse().ok())
        else {
            continue;
        };
        if let Some(wait) = Wait::inspect(&tree, &evidence, f, owner) {
            workers.insert(i, wait);
        }
    }
    let targets = workers
        .values()
        .map(|wait| (wait.path.as_str(), wait.owner))
        .collect();
    let mut entries = vec![];
    let mut used = BTreeSet::new();
    for (index, wait) in &workers {
        if let Some((parent, gate)) = bind(wait, &tree, &sheets, &targets) {
            used.insert(parent.clone());
            entries.push((*index, wait, parent, gate));
        }
    }
    if entries.is_empty() || used.len() != sheets.len() {
        return Ok(());
    }
    let mut hashes = BTreeMap::new();
    for sheet in sheets.values() {
        let body = sheet.code();
        hashes.insert(
            sheet.parent.clone(),
            digest(&body).ok_or("Invalid modal recipe")?,
        );
    }
    let mut guards = [String::new(), String::new(), String::new()];
    for (i, wait, parent, gate) in entries {
        let key = binding_key(&parent, "Dialog");
        for (phase, snippet) in guards.iter_mut().enumerate() {
            *snippet += &format!("{}\n", wait.guard(phase, &key, &gate));
        }
        rows[i] = wait.verdict();
        rows.push(wait.note(&parent, &gate, &hashes[&parent]));
    }
    let edits = sites
        .into_iter()
        .zip(guards)
        .map(|(i, part)| {
            let at = syntax.items[i].start;
            (at, at, part)
        })
        .collect();
    *script = patch(&observed, edits)?;
    Ok(())
}
pub(super) fn verify(w: Words, rows: &[String]) -> Result<(), String> {
    let claims = rows
        .iter()
        .filter_map(|s| s.strip_prefix(TAG))
        .collect::<Vec<_>>();
    if claims.is_empty() {
        if w.contains(&"UMSP132_Cell") {
            return Err("Lost private worker evidence".into());
        }
        return Ok(());
    }
    once(w, RUNTIME)?;
    let tree = Tree::new(w, true)?;
    let sites = sites(&tree).ok_or("Lost private worker phases")?;
    let mut guards = [String::new(), String::new(), String::new()];
    for r in claims {
        let [f, id, _, _, parent, gate, digest] = r.split('\t').collect::<Vec<_>>()[..] else {
            return Err("Invalid private wait evidence".into());
        };
        let owner = id.parse().map_err(|_| "Invalid wait owner")?;
        let wait =
            Wait::inspect(&tree, rows, f, owner).ok_or_else(|| format!("Changed callback {f}"))?;
        let key = binding_key(parent, "Dialog");
        let a =
            function(&tree, &format!("UMSP132_{key}Create")).ok_or("Missing modal constructor")?;
        let b = function(&tree, &format!("UMSP132_{key}Visit")).ok_or("Missing modal binding")?;
        if a.start < 5
            || a.start > b.end
            || fingerprint(&w[a.start - 5..=b.end].join(" ")) != digest
            || !rows.contains(&wait.verdict())
            || wait.note(parent, gate, digest) != format!("{TAG}{r}")
        {
            return Err(format!("Invalid provider binding {parent}"));
        }
        for (phase, snippet) in guards.iter_mut().enumerate() {
            *snippet += &format!("{}\n", wait.guard(phase, &key, gate));
        }
    }
    for (at, part) in sites.into_iter().zip(guards) {
        if !w[..at].ends_with(&tokens(&part)?) {
            return Err("Broken modal resume guard".into());
        }
    }
    Ok(())
}
