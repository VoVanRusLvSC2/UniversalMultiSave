//! A persistent heading and private rows share a control array with a
//! suspended dialog. Transfer the exact cell, never the entire array.
use super::*;

const TAG: &str = "List105";
const FORWARD: &str = "void UMSW105_Add(int id,int child,string kind,bool first);\n";
const OBSERVE: &str = galaxy!("ListPublish105");
pub const RUNTIME: &str = galaxy!("ListSurface105");

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct List {
    pub owner: String,
    family: String,
    slot: usize,
    callback: String,
}

impl List {
    pub(super) fn title(&self) -> String {
        self.family.replace("[i0]", &format!("[{}]", self.slot))
    }
    pub fn note(&self) -> String {
        format!(
            "{TAG}\tDialog\t{}\t{}\t{}\t{}",
            self.owner, self.family, self.slot, self.callback
        )
    }
    pub fn call(&self, phase: u8) -> String {
        let owner = &self.owner;
        let title = self.title();
        match phase {
            3 => format!(
                r#"{owner}=UMSF105_Replace(k,{owner}); if (DataTableGetString(true,"UMS.VerifyError")!="") {{ return; }} {title}=UMSF105_Title({owner});"#
            ),
            1 => "if (!UMSF105_List(k,0,0,1)) { return false; }".into(),
            _ => {
                let fail = if phase == 0 {
                    "return;"
                } else {
                    "return false;"
                };
                format!("if (!UMSF105_List(k,{owner},{title},{phase})) {{ {fail} }}")
            }
        }
    }
}

impl Window {
    fn accepts(&self, list: &List) -> bool {
        self.families.get(&list.family) == Some(&false)
            && !self.fields.contains(&list.title())
            && !self
                .lists
                .iter()
                .any(|l| l.title() == list.title() || l.owner == list.owner)
    }
    pub(super) fn exclusions(&self, family: &str) -> String {
        self.lists
            .iter()
            .filter(|l| l.family == family)
            .map(|l| format!("i0!={} && ", l.slot))
            .collect()
    }
}

// Locals may be used for per-seat setters but cannot be retained or passed
// to another action. No unrecorded dialog creation or suspension is allowed.
fn private(p: &Program<'_>, scope: usize, at: usize, name: &str, kind: char) -> Option<()> {
    let w = p.w;
    let body = p.pairs[scope + 2] + 1;
    let end = p.pairs[body];
    let decl = single(positions(&w[body..at], &["int", name, ";"]))? + body + 1;
    let setter = if kind == 'I' {
        "libNtve_gf_SetDialogItemRotation"
    } else {
        "libNtve_gf_SetDialogItemText"
    };
    for i in positions(&w[body..end], &[name]).map(|j| body + j) {
        if i == at
            || i == decl
            || w[i - 1] == "."
            || i < at && w[i + 1..].starts_with(&["=", "c_invalidDialogControlId", ";"])
        {
            continue;
        }
        if i < at || w[i - 1] != "(" || bare(w[i - 2]) != setter || w[i + 1] != "," {
            return None;
        }
        call_end(p, i - 2)?;
    }
    Some(())
}

type Marks = Vec<(usize, String)>;
fn inspect(p: &Program<'_>, owner: &str, raw: bool) -> Option<(List, Marks)> {
    let w = p.w;
    let start = single(positions(
        w,
        &[owner, "=", "DialogLastCreated", "(", ")", ";"],
    ))?;
    let create = p.pairs[start.checked_sub(2)?].checked_sub(1)?;
    if w[create] != "DialogCreate"
        || call_end(p, create)? + 1 != start
        || !matches!(w[create.checked_sub(1)?], "{" | "}" | ";")
        || w[create + 2..start].contains(&"(")
    {
        return None;
    }
    let setup = format!(
        "DialogSetVisible({owner},PlayerGroupAll(),true);DialogSetImageVisible({owner},false);"
    );
    let prefix = tokens(&setup).ok()?;
    if !w[start + 6..].starts_with(&prefix) {
        return None;
    }
    let heading = start + 6 + prefix.len();
    let (kind, semi, title) = discover::child(p, heading)?;
    if kind != 'L' || w[heading + 2] != owner || w[heading + 3] != "," {
        return None;
    }
    let (root, index) = title.split_once('[')?;
    let slot = index.strip_suffix(']')?.parse::<usize>().ok()?;
    if title != format!("{root}[{slot}]") {
        return None;
    }
    let family = indexed_path(&title);
    let mut marks = vec![
        (create, format!("UMSW105_Previous({owner});")),
        (
            semi + 10,
            format!("UMSW105_Add({owner},{title},\"L\",true);"),
        ),
    ];
    let hide = if raw {
        "DialogDestroy"
    } else {
        "UMSL47_HideDialog"
    };
    let retire = single(positions(w, &[hide, "(", owner, ")", ";"]))?;
    let scope = shapes::enter(p, start)?;
    if retire <= semi || shapes::enter(p, retire)? != scope {
        return None;
    }
    marks.push((retire + 5, format!("UMSW105_Retired({owner});")));
    let mut assigned = false;
    for i in positions(w, &[root, "["]) {
        let end = p.pairs[i + 1] + 1;
        if w.get(end) != Some(&"=") || w.get(end + 1) == Some(&"c_invalidDialogControlId") {
            continue;
        }
        if !raw && w.get(end + 1..end + 6) == Some(&["UMSF105_Title", "(", owner, ")", ";"]) {
            continue;
        }
        if end != i + 4 {
            return None;
        }
        if w[i + 2].parse::<usize>().ok()? == slot {
            if i != semi + 1 || assigned {
                return None;
            }
            assigned = true;
        }
    }
    if !assigned {
        return None;
    }
    let mut rows = vec![];
    let mut uses = BTreeSet::from([start, heading + 2, retire + 2]);
    uses.extend(positions(&prefix, &[owner]).map(|i| start + 6 + i));
    for i in positions(w, &[owner]) {
        if i < 2
            || w[i - 1] != "("
            || w.get(i + 1) != Some(&",")
            || i == heading + 2
            || !bare(w[i - 2]).starts_with("libNtve_gf_CreateDialogItem")
        {
            continue;
        }
        let (kind, last, name) = discover::child(p, i - 2)?;
        let handler = shapes::enter(p, i)?;
        if handler == scope
            || !identifier(&name)
            || !matches!(w[i.checked_sub(3)?], "{" | ";" | "}")
        {
            return None;
        }
        private(p, handler, last + 1, &name, kind)?;
        marks.push((
            last + 7,
            format!("UMSW105_Add({owner},{name},\"{kind}\",false);"),
        ));
        rows.push((i, handler, kind));
        uses.insert(i);
    }
    let [(image, a, 'I'), (caption, b, 'L')] = rows.as_slice() else {
        return None;
    };
    if a != b {
        return None;
    }
    let body = p.pairs[*a + 2] + 1;
    let end = p.pairs[body];
    let loop_open = (body..*image)
        .rev()
        .find(|&j| w[j] == "for" && w[j + 1] == "(")
        .map(|j| p.pairs[j + 1] + 1)?;
    if w[loop_open] != "{"
        || loop_open + 3 != *image
        || p.pairs[loop_open] <= *caption
        || w[caption - 3] != "{"
        || w[caption - 4] != ")"
        || w[p.pairs[caption - 4].checked_sub(1)?] != "if"
    {
        return None;
    }
    for j in body..end {
        if w[j] == "DialogControlLastCreated"
            && !rows
                .iter()
                .any(|(i, _, _)| call_end(p, i - 2).is_some_and(|s| j == s + 3))
        {
            return None;
        }
        if w[j + 1] == "("
            && identifier(w[j])
            && !matches!(
                bare(w[j]),
                "for"
                    | "while"
                    | "if"
                    | "StringToText"
                    | "StringExternal"
                    | "Color"
                    | "ColorWithAlpha"
                    | "PlayerGroupSingle"
                    | "PlayerGroupActive"
                    | "PlayerGroupNextPlayer"
                    | "libNtve_gf_CreateDialogItemImage"
                    | "libNtve_gf_CreateDialogItemLabel"
                    | "DialogControlLastCreated"
                    | "libNtve_gf_SetDialogItemRotation"
                    | "libNtve_gf_SetDialogItemText"
            )
        {
            return None;
        }
    }
    if raw {
        uses.insert(single(positions(w, &["int", owner, ";"]))? + 1);
        let init = single(positions(w, &[owner, "=", "c_invalidDialogId", ";"]))?;
        if w[shapes::enter(p, init)? + 1] != "InitGlobals" {
            return None;
        }
        uses.insert(init);
        if positions(w, &[owner]).any(|i| !uses.contains(&i)) {
            return None;
        }
    }
    Some((
        List {
            owner: owner.into(),
            family,
            slot,
            callback: w[a + 1].into(),
        },
        marks,
    ))
}

fn reserved(t: &str) -> bool {
    t.starts_with("UMSW105_") || t.starts_with("UMSF105_")
}

pub(super) fn install(
    map: &mut String,
    frames: &mut String,
    raw: &Program<'_>,
    owners: &BTreeSet<String>,
    sizes: &BTreeMap<String, usize>,
    windows: &mut [Window],
) -> Result<(), String> {
    if windows.is_empty() || owners.is_empty() {
        return Ok(());
    }
    if raw.w.iter().any(|t| reserved(t)) {
        return Ok(());
    }
    let mut candidates = vec![];
    for owner in owners {
        let Some((list, _)) = inspect(raw, owner, true) else {
            continue;
        };
        if sizes.get(&list.family).is_some_and(|&n| list.slot < n)
            && windows.iter().any(|w| w.accepts(&list))
        {
            candidates.push(list);
        }
    }
    if candidates.is_empty() {
        return Ok(());
    }
    let code = format!("{map}\n{frames}");
    let syntax = Syntax::parse(&code)?;
    let w = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let p = Program::parse(&w)?;
    let split = map.chars().count();
    let mut left = vec![];
    let mut right = vec![];
    for list in candidates {
        let Some((proof, marks)) = inspect(&p, &list.owner, false) else {
            continue;
        };
        if list != proof
            || marks[..3]
                .iter()
                .any(|(i, _)| syntax.items[*i].start <= split)
        {
            continue;
        }
        let Some(window) = windows.iter_mut().find(|win| win.accepts(&list)) else {
            continue;
        };
        for (i, s) in marks {
            let at = syntax.items[i].start;
            let text = format!("{s}\n    ");
            if at <= split {
                left.push((at, at, text));
            } else {
                right.push((at - split - 1, at - split - 1, text));
            }
        }
        window.lists.push(list);
    }
    if !right.is_empty() {
        let insert = syntax
            .items
            .windows(3)
            .find(|s| {
                s[0].start > split
                    && s[0].text == "bool"
                    && s[1].text.starts_with("UMSW_Run")
                    && s[2].text == "("
            })
            .ok_or("Missing list worker")?[0]
            .start
            - split
            - 1;
        right.push((insert, insert, format!("{OBSERVE}\n")));
        *frames = patch(frames, right)?;
        *map = format!("{FORWARD}{}", patch(map, left)?);
    }
    Ok(())
}

pub(super) fn verify(w: Words, rows: &[String], windows: &mut [Window]) -> Result<(), String> {
    let entries = rows
        .iter()
        .filter(|l| l.split('\t').next() == Some(TAG))
        .collect::<Vec<_>>();
    if entries.is_empty() {
        return if w.iter().any(|s| reserved(s)) {
            Err("Unclaimed list publisher".into())
        } else {
            Ok(())
        };
    }
    let pairs = delimiters(w)?;
    let mut clean = vec![];
    let mut markers = BTreeMap::new();
    let mut i = 0;
    while i < w.len() {
        if i > 0 && w[i].starts_with("UMSW105_") && w[i - 1] != "void" {
            let end = pairs.get(i + 1).copied().unwrap_or_default() + 2;
            if end <= i + 3
                || w.get(end - 1) != Some(&";")
                || markers.insert(clean.len(), &w[i..end]).is_some()
            {
                return Err("Malformed list observation".into());
            }
            i = end;
        } else {
            clean.push(w[i]);
            i += 1;
        }
    }
    let p = Program::parse(&clean)?;
    let mut expected = 0;
    let mut require = |code: &str| -> Result<(), String> {
        check::once(w, code)?;
        expected += tokens(code)?.iter().filter(|t| reserved(t)).count();
        Ok(())
    };
    for code in [FORWARD, OBSERVE, RUNTIME] {
        require(code)?;
    }
    for line in entries {
        let owner = line.split('\t').nth(2).ok_or("Missing list owner")?;
        let (list, marks) =
            inspect(&p, owner, false).ok_or_else(|| format!("Changed list constructor {owner}"))?;
        if list.note() != *line
            || !rows
                .iter()
                .any(|l| l.starts_with(&format!("Supported\tDialog\t{owner}\tDynamic list.")))
        {
            return Err(format!("Invalid list receipt {owner}"));
        }
        for (at, op) in marks {
            if markers.remove(&at) != Some(tokens(&op)?.as_slice()) {
                return Err(format!("Changed list observation {owner}"));
            }
        }
        let key = binding_key(owner, "Dialog");
        for phase in 0..4 {
            require(&format!("k=\"{key}\";{}", list.call(phase)))?;
        }
        let window = windows
            .iter_mut()
            .find(|win| win.accepts(&list))
            .ok_or("Missing list control array")?;
        window.lists.push(list);
    }
    if !markers.is_empty() || expected != clean.iter().filter(|s| reserved(s)).count() {
        return Err("Unexpected list operation".into());
    }
    Ok(())
}
