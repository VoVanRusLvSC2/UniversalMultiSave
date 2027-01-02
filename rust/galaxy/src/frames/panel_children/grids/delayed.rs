//! A contiguous image run reads the dialog cursor after a sequence of
//! waits. Keep native reads until load. Resumed workers use the published
//! owner only after its local identity was checked at the actual wait.
use super::super::variants::call_end;
use super::*;
use crate::keys::binding_key;
mod choice;

const TAG: &str = "DelayedImages108";
const LOCAL: &str = "umsCursor108";
const OBSERVE: &str = galaxy!("DelayedCursor108");
pub const RUNTIME: &str = galaxy!("DelayedImages108");

#[derive(Clone, Debug)]
pub enum Item {
    Images(Run),
    Label(choice::Label),
}
impl Item {
    pub fn binding(&self) -> (&str, &'static str) {
        match self {
            Self::Images(r) => (&r.owner, "c_triggerControlTypeImage"),
            Self::Label(l) => (&l.owner, "c_triggerControlTypeLabel"),
        }
    }
    pub fn field(&self) -> &str {
        match self {
            Self::Images(r) => &r.field,
            Self::Label(l) => &l.field,
        }
    }
    pub fn note(&self) -> String {
        match self {
            Self::Images(r) => r.note(),
            Self::Label(l) => l.note(),
        }
    }
    pub fn call(&self, phase: u8) -> String {
        match self {
            Self::Images(r) => r.call(phase),
            Self::Label(l) => l.call(phase),
        }
    }
    pub fn codec(&self) -> &'static str {
        match self {
            Self::Images(_) => "delayed-images-108",
            Self::Label(_) => "choice-label-109",
        }
    }
    pub fn description(&self) -> &'static str {
        match self {
            Self::Images(_) => {
                "Delayed images. Window cursor, contiguous slots and seat journals checked."
            }
            Self::Label(_) => {
                "Conditional label. Selector, common parent and seat journals checked."
            }
        }
    }
}

fn restore(field: &str, owner: &str, kind: &str) -> String {
    format!("{field}=UMSF108_Restore(k,{field},{owner},{kind}); if (DataTableGetString(true,\"UMS.VerifyError\")!=\"\") {{ return; }}")
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Run {
    pub field: String,
    owner: String,
    first: usize,
    count: usize,
    width: usize,
    worker: usize,
    low: usize,
    high: usize,
}
impl Run {
    pub fn note(&self) -> String {
        format!(
            "{TAG}\tControl\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.field,
            self.owner,
            self.width,
            self.first,
            self.count,
            self.worker,
            self.low,
            self.high
        )
    }
    pub fn call(&self, phase: u8) -> String {
        let field = &self.field;
        let owner = &self.owner;
        if phase == 3 {
            return restore(field, owner, "c_triggerControlTypeImage");
        }
        let first = self.first;
        let end = first + self.count;
        let root = field.strip_suffix("[i0]").unwrap();
        let k = binding_key(field, "Control");
        let parent = binding_key(owner, "Dialog");
        let fail = if phase == 0 {
            "return;"
        } else {
            "return false;"
        };
        format!("if (!UMSF108_Item(k,{field},{owner},\"{parent}\",c_triggerControlTypeImage,\"{k}_{first}\",{root}[{first}],i0>={first} && i0<{end},{phase})) {{ {fail} }}")
    }
    fn parent(&self) -> String {
        format!("UMSW108_Parent({LOCAL},{},DialogLastCreated())", self.owner)
    }
    fn transfer(&self) -> String {
        let Self {
            worker,
            low,
            high,
            owner,
            ..
        } = self;
        format!("if (uwOwner[i]=={worker} && uwStep[i]>={low} && uwStep[i]<={high}) {{ UMSW108_Field(i,key,save,uwStep[i],{owner}); }}")
    }
    fn check(&self) -> String {
        let Self {
            worker,
            low,
            high,
            owner,
            ..
        } = self;
        let k = binding_key(owner, "Dialog");
        format!("if (owner=={worker} && step>={low} && step<={high} && !UMSW108_Valid(k,step,\"{k}\")) {{ return false; }}")
    }
}

fn reserved(t: &str) -> bool {
    t == LOCAL || t.starts_with("UMSW108_") || t.starts_with("UMSF108_")
}

// Only an editor's detached action may intervene. Its synchronous prefix
// copies arguments and launches a private trigger without waiting.
fn detached(p: &Program<'_>, name: &str) -> Option<()> {
    let w = p.w;
    let (a, b) = p.body(name)?;
    let end = p.pairs[b];
    if w[a - 2] != "void" {
        return None;
    }
    let mut launch = false;
    for i in b + 1..end {
        if w[i + 1] != "(" || !identifier(w[i]) {
            continue;
        }
        match w[i] {
            "if" | "TriggerCreate" => (),
            "TriggerExecute"
                if !launch
                    && call_end(p, i)? == end - 1
                    && w[i + 2..p.pairs[i + 1]].ends_with(&[",", "false", ",", "false"]) =>
            {
                launch = true
            }
            _ => return None,
        }
    }
    launch.then_some(())
}

fn raw_interval(p: &Program<'_>, begin: usize, finish: usize) -> Option<usize> {
    let w = p.w;
    let mut waits = 0;
    let mut detached_actions = BTreeSet::new();
    for i in begin..finish {
        if matches!(w[i], "{" | "}" | "?" | "return" | "break" | "continue") {
            return None;
        }
        if w[i + 1] != "(" || !identifier(w[i]) {
            continue;
        }
        match w[i] {
            "Wait" => {
                call_end(p, i)?;
                waits += 1;
            }
            "DialogSetImageVisible"
            | "DialogSetVisible"
            | "DialogControlFadeTransparency"
            | "DialogLastCreated"
            | "DialogControlLastCreated"
            | "PlayerGroupAll"
            | "StringToText"
            | "StringExternal"
            | "Color"
            | "ColorWithAlpha"
            | "libNtve_gf_CreateDialogItemImage"
            | "libNtve_gf_CreateDialogItemLabel"
            | "libNtve_gf_CreateDialogItemButton"
            | "libNtve_gf_SetDialogItemColor"
            | "libNtve_gf_SetDialogItemStyle" => (),
            name if detached_actions.insert(name) => detached(p, name)?,
            _ => (),
        }
    }
    (waits > 0).then_some(waits)
}

struct Draw {
    slot: usize,
    start: usize,
    after: usize,
}

fn draws(
    p: &Program<'_>,
    field: &str,
    width: usize,
    raw: bool,
    journal: Option<&str>,
) -> Option<Vec<Draw>> {
    let root = field.strip_suffix("[i0]")?;
    let marker = journal.map(|parent| {
        format!("UMSO123_Add({parent},DialogControlLastCreated(),c_triggerControlTypeImage);")
    });
    let marker = marker.as_deref().map(tokens).transpose().ok()?;
    let w = p.w;
    let mut declared = false;
    let mut init = false;
    let mut result = vec![];
    for i in positions(w, &[root]) {
        if i < 2 {
            return None;
        }
        if w.get(i + 1) != Some(&"[") {
            if !raw {
                continue;
            }
            if declared
                || w[i - 1] != "]"
                || w[p.pairs[i - 1].checked_sub(1)?] != "int"
                || w.get(i + 1) != Some(&";")
            {
                return None;
            }
            declared = true;
            continue;
        }
        let end = p.pairs[i + 1] + 1;
        let tail = w.get(end..)?;
        if tail.starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
            let start = p.pairs[i - 2].checked_sub(1)?;
            let slot = w[i + 2].parse::<usize>().ok()?;
            if end != i + 4
                || w[i + 2] != slot.to_string()
                || slot >= width
                || call_end(p, start)? + 1 != i
                || bare(w[start]) != "libNtve_gf_CreateDialogItemImage"
                || !matches!(w[start.checked_sub(1)?], ";" | "{" | "}")
            {
                return None;
            }
            sections::stock_args(p, start, 12)?;
            let mut after = end + 5;
            if let Some(record) = &marker {
                if w[after..].starts_with(record) {
                    after += record.len();
                }
            }
            result.push(Draw { slot, start, after });
            continue;
        }
        if !raw {
            continue;
        }
        if !init
            && tail.starts_with(&["=", "c_invalidDialogControlId", ";"])
            && w[shapes::enter(p, i)? + 1] == "InitGlobals"
        {
            init = true;
            continue;
        }
        if w[i - 1] != "("
            || tail.first() != Some(&",")
            || !matches!(
                w[i - 2],
                "DialogControlFadeTransparency"
                    | "DialogControlSetPosition"
                    | "DialogControlSetVisible"
                    | "libNtve_gf_SetDialogItemImage"
                    | "libNtve_gf_SetDialogItemRotation"
            )
        {
            return None;
        }
        call_end(p, i - 2)?;
    }
    if raw && !(init && declared)
        || result.is_empty()
        || result
            .windows(2)
            .any(|s| s[1].slot != s[0].slot + 1 || s[0].after != s[1].start)
    {
        return None;
    }
    Some(result)
}

fn worker(
    p: &Program<'_>,
    field: &str,
    width: usize,
    owner: &str,
    packed: bool,
) -> Option<(Run, Vec<WorkerEdit>)> {
    let w = p.w;
    let images = draws(p, field, width, false, packed.then_some(owner))?;
    let first = images.first()?;
    let at = factory::site(p, owner, packed)?;
    let scope = shapes::enter(p, at)?;
    let worker = w[scope + 1]
        .strip_prefix("UMSW_Run")?
        .parse::<usize>()
        .ok()?;
    let open = p.pairs[scope + 2] + 1;
    let end = p.pairs[open];
    if at >= first.start
        || images.last()?.after > end
        || w[at..first.start].contains(&"DialogCreate")
    {
        return None;
    }
    let id = worker.to_string();
    let claim = open
        + single(positions(
            &w[open..at],
            &["uwSlot", "=", "UMSW_Claim", "(", &id, ")", ";"],
        ))?;
    let mut parks = vec![];
    for j in positions(&w[at..first.start], &["UMSW_Park", "("]).map(|j| at + j) {
        if w[j - 2..j] != ["uwSlot", "="] || w[j + 2] != id || w[j + 3] != "," || w[j + 5] != "," {
            return None;
        }
        let step = w[j + 4].parse::<usize>().ok()?;
        if step == 0
            || !w[open..j]
                .windows(5)
                .any(|s| s == ["uwPc", "==", w[j + 4], ")", "{"])
        {
            return None;
        }
        parks.push((step, call_end(p, j)? + 1));
    }
    if parks
        .windows(2)
        .any(|s| s[0].0.checked_add(1) != Some(s[1].0))
    {
        return None;
    }
    let low = parks.first()?.0;
    let high = parks.last()?.0;
    let run = Run {
        field: field.into(),
        owner: owner.into(),
        first: first.slot,
        count: images.len(),
        width,
        worker,
        low,
        high,
    };
    let mut edits = vec![];
    let mut insert = |i: usize, code: String| -> Option<()> {
        if packed && !w.get(i..)?.starts_with(&tokens(&code).ok()?) {
            return None;
        }
        edits.push((i, i, format!("\n        {code}\n        ")));
        Some(())
    };
    insert(open + 1, format!("string {LOCAL};"))?;
    insert(claim+7,format!("{LOCAL}=\"\"; if (uwSlot>0 && uwStep[uwSlot]>={low} && uwStep[uwSlot]<={high}) {{ {LOCAL}=UMSW108_Read(uwSlot); }}"))?;
    let parent = run.parent();
    for (_, i) in parks {
        insert(
            i,
            format!("if (uwSlot>0) {{ UMSW108_Pin(uwSlot,{parent}); }}"),
        )?;
    }
    for draw in images {
        let i = draw.start + 2;
        let expected = if packed {
            tokens(&parent).ok()?
        } else {
            vec!["DialogLastCreated", "(", ")"]
        };
        if !w[i..].starts_with(&expected) || w.get(i + expected.len()) != Some(&",") {
            return None;
        }
        edits.push((i, i + expected.len(), parent.clone()));
    }
    Some((run, edits))
}

fn hooks(p: &Program<'_>, runs: &[Run], packed: bool) -> Option<Vec<WorkerEdit>> {
    let (_, fields) = p.body("UMSW_Fields")?;
    let (_, valid) = p.body("UMSW_Validate")?;
    let commit = valid
        + single(positions(
            &p.w[valid..p.pairs[valid]],
            &["previous", "=", "current", ";"],
        ))?;
    let mut edits = vec![];
    for (end, lines) in [
        (
            p.pairs[fields],
            runs.iter().map(Run::transfer).collect::<Vec<_>>(),
        ),
        (commit, runs.iter().map(Run::check).collect()),
    ] {
        let text = lines.join("\n    ");
        if packed && !p.w[..end].ends_with(&tokens(&text).ok()?) {
            return None;
        }
        edits.push((end, end, format!("\n    {text}\n    ")));
    }
    Some(edits)
}

fn original(
    p: &Program<'_>,
    path: &str,
    width: usize,
    owners: &BTreeSet<String>,
) -> Option<(String, usize, usize, usize)> {
    let w = p.w;
    let images = draws(p, path, width, true, None)?;
    let first = images.first()?;
    let scope = shapes::enter(p, first.start)?;
    let open = p.pairs[scope + 2] + 1;
    let at = (open + 1..first.start)
        .rev()
        .find(|&i| w[i] == "DialogCreate" && w[i + 1] == "(")?;
    let site = call_end(p, at)? + 1;
    let name = w[site];
    if !owners.contains(name)
        || factory::site(p, name, false)? != site
        || (open + 1..at).any(|i| w[i] == "{" && p.pairs[i] > at)
    {
        return None;
    }
    let mut init = false;
    for i in positions(w, &[name, "="]) {
        if i == site {
            continue;
        }
        if init
            || !w[i + 2..].starts_with(&["c_invalidDialogId", ";"])
            || w[shapes::enter(p, i)? + 1] != "InitGlobals"
        {
            return None;
        }
        init = true;
    }
    if !init
        || images
            .iter()
            .any(|d| !w[d.start + 2..].starts_with(&["DialogLastCreated", "(", ")", ","]))
    {
        return None;
    }
    let waits = raw_interval(p, site + 6, images.last()?.after)?;
    Some((name.into(), first.slot, images.len(), waits))
}

pub fn install(
    frames: &mut String,
    source: &str,
    owners: &BTreeSet<String>,
    sizes: &BTreeMap<String, usize>,
    ints: &BTreeSet<&str>,
) -> Result<Vec<Item>, String> {
    if owners.is_empty() || sizes.is_empty() || !frames.contains("DialogLastCreated(") {
        return Ok(vec![]);
    }
    let words = tokens(source.trim_start_matches('\u{feff}'))?;
    if words
        .iter()
        .any(|s| reserved(s) || matches!(*s, "DialogDestroyAll" | "DialogControlDestroyAll"))
    {
        return Ok(vec![]);
    }
    let raw = Program::parse(&words)?;
    // Index the possible cells once instead of searching every field
    // declaration in large maps with no delayed cursor reads.
    let mut candidates = BTreeSet::new();
    for i in positions(&words, &["DialogLastCreated", "(", ")", ","]) {
        if i < 2 || words[i - 2] != "libNtve_gf_CreateDialogItemImage" {
            continue;
        }
        let Some(end) = call_end(&raw, i - 2) else {
            continue;
        };
        let Some(&root) = words.get(end + 1) else {
            continue;
        };
        let path = format!("{root}[i0]");
        if sizes.contains_key(&path) {
            candidates.insert(path);
        }
    }
    let candidates = candidates
        .into_iter()
        .filter_map(|path| {
            let width = sizes[&path];
            let proof = original(&raw, &path, width, owners)?;
            Some((path, width, proof))
        })
        .collect::<Vec<_>>();
    let labels = choice::candidates(&raw, owners, sizes, ints);
    if candidates.is_empty() && labels.is_empty() {
        return Ok(vec![]);
    }
    let syntax = Syntax::parse(frames)?;
    let words = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let p = Program::parse(&words)?;
    let mut items = labels
        .into_iter()
        .filter(|l| choice::matches_worker(&p, l))
        .map(Item::Label)
        .collect::<Vec<_>>();
    let mut edits = vec![];
    let mut runs = vec![];
    let mut ids = BTreeSet::new();
    for (path, width, (owner, first, n, waits)) in candidates {
        let Some((r, changes)) = worker(&p, &path, width, &owner, false) else {
            continue;
        };
        if r.first != first || r.count != n || r.high - r.low + 1 != waits || !ids.insert(r.worker)
        {
            continue;
        }
        runs.push(r);
        edits.extend(changes);
    }
    if runs.is_empty() {
        return Ok(items);
    }
    let Some(extra) = hooks(&p, &runs, false) else {
        return Ok(items);
    };
    edits.extend(extra);
    let spans = edits
        .into_iter()
        .map(|(i, j, code)| {
            let start = syntax.items[i].start;
            (
                start,
                if i == j {
                    start
                } else {
                    syntax.items[j - 1].end
                },
                code,
            )
        })
        .collect();
    *frames = format!("{OBSERVE}\n{}", patch(frames, spans)?);
    items.extend(runs.into_iter().map(Item::Images));
    Ok(items)
}

pub(super) fn verify(w: Words, rows: &[String]) -> Result<(), String> {
    let entries = rows
        .iter()
        .filter(|l| l.split('\t').next() == Some(TAG))
        .collect::<Vec<_>>();
    let count = |words: Words| words.iter().filter(|s| reserved(s)).count();
    if entries.is_empty()
        && !rows
            .iter()
            .any(|l| l.split('\t').next() == Some(choice::TAG))
    {
        return if count(w) == 0 {
            Ok(())
        } else {
            Err("Missing delayed image proof".into())
        };
    }
    let p = Program::parse(w)?;
    let mut expected = choice::verify(&p, rows)?;
    check::once(w, RUNTIME)?;
    expected += count(&tokens(RUNTIME)?);
    if !entries.is_empty() {
        check::once(w, OBSERVE)?;
        expected += count(&tokens(OBSERVE)?);
    }
    let mut ids = BTreeSet::new();
    let mut runs = vec![];
    for line in entries {
        let mut cols = line.split('\t').skip(2);
        let field = cols.next().ok_or("Missing image array")?;
        let owner = cols.next().ok_or("Missing image owner")?;
        let width = cols
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or("Missing image width")?;
        let (run, changes) = worker(&p, field, width, owner, true)
            .ok_or_else(|| format!("Changed delayed images {field}"))?;
        if run.note() != *line
            || !ids.insert(run.worker)
            || !rows
                .iter()
                .any(|r| r.starts_with(&format!("Supported\tControl\t{field}\tDelayed images.")))
        {
            return Err(format!("Conflicting delayed image binding {field}"));
        }
        for (_, _, text) in changes {
            expected += count(&tokens(&text)?);
        }
        let key = binding_key(field, "Control");
        for phase in 0..4 {
            let code = format!(
                r#"i0=0;while(i0<{width}){{k="{key}"+"_"+IntToString(i0);{}i0+=1;}}"#,
                run.call(phase)
            );
            check::once(w, &code)?;
            expected += count(&tokens(&code)?);
        }
        runs.push(run);
    }
    if !runs.is_empty() {
        for (_, _, text) in hooks(&p, &runs, true).ok_or("Changed delayed cursor transfer")? {
            expected += count(&tokens(&text)?);
        }
    }
    if count(w) != expected {
        return Err("Unexpected delayed image operation".into());
    }
    Ok(())
}
