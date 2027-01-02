//! Slot-local dialog factories with synchronous, caller-owned extensions.
//! A branch is a sequence of *sites*, not a list of current dialog IDs.
//! The base and each extension have disjoint bits so replacement buttons
//! keep their actual z-order without executing the original trigger again.
use super::*;
use std::collections::BTreeSet;

pub const TAG: &str = "PanelVariants76";
pub const HELPERS: &str = galaxy!("PanelVariants76");
pub(super) const FORWARD: &str =
    "void UMSW75_Start(int id);\nvoid UMSW75_Publish(int id,int child,int site);\n";

#[derive(Clone, Debug)]
pub struct Family {
    pub window: String,
    pub buttons: BTreeMap<String, u32>,
    factory: String,
    recipe: String,
    required: u32,
    paths: String,
    listeners: BTreeSet<(String, String, String)>,
}

impl Family {
    pub fn args(&self) -> String {
        format!(r#""{}",{}"#, self.recipe, self.required)
    }
    pub fn signature(&self) -> String {
        format!(r#"{},"{}""#, self.args(), self.paths)
    }
    pub fn note(&self) -> String {
        let buttons = self
            .buttons
            .iter()
            .map(|(b, m)| format!("{b}:{m}"))
            .collect::<Vec<_>>()
            .join(",");
        let events = self
            .listeners
            .iter()
            .map(|(b, t, c)| format!("{b}:{t}:{c}"))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{TAG}\tDialog\t{}\t{}\t{}\t{buttons}\t{events}",
            self.window,
            self.factory,
            self.signature()
        )
    }
    pub fn capture(&self, phase: u8) -> String {
        let w = &self.window;
        let mut statements = vec![];
        if phase == 0 {
            statements.push(format!(r#"UMS_SaveBool(k+"Live",{w}>0);"#));
        }
        let exit = if phase == 0 {
            "return;"
        } else {
            "return false;"
        };
        let slot = if phase == 1 { "0" } else { w };
        statements.push(format!(
            "if (!UMSF76_Children(k,{slot},{},{phase})) {{ {exit} }}",
            self.signature()
        ));
        if phase != 1 {
            for (b, m) in &self.buttons {
                statements.push(format!(
                    "if (!UMSF76_Binding(k,{w},{m},{b},{phase})) {{ {exit} }}"
                ));
            }
        }
        statements.join(" ")
    }
    pub fn restore(&self) -> String {
        let w = &self.window;
        let mut statements = vec![format!(
            r#"{w}=UMSF75_Replace(k,{w},{}); if (DataTableGetString(true,"UMS.VerifyError")!="") {{ return; }}"#,
            self.args()
        )];
        for (b, m) in &self.buttons {
            statements.push(format!("{b}=UMSF76_Button({w},{m});"));
        }
        statements.join(" ")
    }
}

#[derive(Clone, Debug)]
struct Site {
    after: usize,
    parent: String,
    symbol: char,
    button: Option<String>,
}
type Edits = Vec<(usize, String)>;
type Shape = Vec<(char, Option<String>)>;
fn shape(sites: &[Site]) -> Shape {
    sites.iter().map(|s| (s.symbol, s.button.clone())).collect()
}
pub(super) fn slot<'a>(p: &Program<'a>, start: usize, base: &str) -> Option<(&'a str, usize)> {
    let w = p.w;
    if w.get(start..start + 2)? != [base, "["] {
        return None;
    }
    let close = *p.pairs.get(start + 1)?;
    if w.get(close + 1) != Some(&".") {
        return None;
    }
    Some((*w.get(close + 2)?, close + 3))
}
fn field(base: &str, name: &str) -> String {
    format!("{base}[i0].{name}")
}
pub(super) fn call_end(p: &Program<'_>, i: usize) -> Option<usize> {
    if p.w.get(i + 1) != Some(&"(") {
        return None;
    }
    let j = p.pairs[i + 1] + 1;
    (p.w.get(j) == Some(&";")).then_some(j)
}

fn sites(
    p: &Program<'_>,
    mut i: usize,
    base: &str,
    member: &str,
    axis: Option<&str>,
) -> Option<(Vec<Site>, usize)> {
    let w = p.w;
    let mut list = vec![];
    let mut axis = axis;
    if matches!(
        *w.get(i)?,
        "DialogControlDestroy" | "UMSL47_HideDialogControl"
    ) {
        let (_, end) = slot(p, i + 2, base)?;
        if end != i + 8 || w.get(end..end + 2)? != [")", ";"] {
            return None;
        }
        axis = Some(w[i + 4]);
        i = end + 2;
    }
    loop {
        let name = bare(w.get(i)?);
        if name == "libNtve_gf_SetDialogItemStyle" && !list.is_empty() {
            if w.get(i + 2..i + 5)? != ["DialogControlLastCreated", "(", ")"] {
                return None;
            }
            i = call_end(p, i)? + 1;
            continue;
        }
        let symbol = match name {
            "libNtve_gf_CreateDialogItemLabel" => 'L',
            "libNtve_gf_CreateDialogItemImage" => 'I',
            "libNtve_gf_CreateDialogItemButton" => 'B',
            n if n.starts_with("libNtve_gf_CreateDialogItem")
                || n.starts_with("DialogControlCreate") =>
            {
                return None
            }
            _ => break,
        };
        let end = call_end(p, i)?;
        if symbol == 'L' && !w[i..end].windows(3).any(|s| s == [",", "false", ","]) {
            return None;
        }
        if w[i + 2..end].iter().any(|n| {
            bare(n).starts_with("libNtve_gf_Create") || matches!(*n, "Wait" | "DialogCreate")
        }) {
            return None;
        }
        let parent = if w.get(i + 2..i + 6)? == ["DialogLastCreated", "(", ")", ","] {
            axis?;
            "DialogLastCreated()".into()
        } else {
            let (m, j) = slot(p, i + 2, base)?;
            if m != member || j != i + 8 || w[j] != "," || axis.is_some_and(|a| a != w[i + 4]) {
                return None;
            }
            axis = Some(w[i + 4]);
            w[i + 2..j].concat()
        };
        i = end + 1;
        let button = if symbol == 'B' {
            if bare(w.get(i)?) == "libNtve_gf_SetDialogItemStyle" {
                if !matches!(
                    w.get(i + 1..i + 13)?,
                    [
                        "(",
                        "DialogControlLastCreated",
                        "(",
                        ")",
                        ",",
                        _,
                        ",",
                        "PlayerGroupAll",
                        "(",
                        ")",
                        ")",
                        ";"
                    ]
                ) {
                    return None;
                }
                i += 13;
            }
            let (b, j) = slot(p, i, base)?;
            if j != i + 6
                || Some(w[i + 2]) != axis
                || w.get(j..j + 5)? != ["=", "DialogControlLastCreated", "(", ")", ";"]
            {
                return None;
            }
            i = j + 5;
            Some(field(base, b))
        } else {
            None
        };
        list.push(Site {
            after: end,
            parent,
            symbol,
            button,
        });
    }
    Some((list, i))
}

fn listeners(p: &Program<'_>, button: &str) -> Option<BTreeSet<(String, String, String)>> {
    let (base, b) = button.split_once("[i0].")?;
    let mut events = BTreeSet::new();
    for i in 0..p.w.len() {
        let Some((name, end)) = slot(p, i, base) else {
            continue;
        };
        if name != b {
            continue;
        }
        let w = p.w;
        let tail = &w[end..];
        if tail.starts_with(&["=", "c_invalidDialogControlId", ";"])
            || tail.starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"])
        {
            continue;
        }
        if i >= 2
            && w[i - 1] == "("
            && matches!(w[i - 2], "DialogControlSetEnabled" | "DialogControlDestroy")
        {
            continue;
        }
        if w.get(i.checked_sub(4)?..i)? != ["EventDialogControl", "(", ")", "=="]
            || w.get(i + 2..end - 3)? != ["EventPlayer", "(", ")"]
        {
            return None;
        }
        let at = (0..i).rev().find(|&j| {
            w[j] == "bool"
                && w[j + 2] == "("
                && w.get(p.pairs[j + 2] + 1) == Some(&"{")
                && p.pairs[p.pairs[j + 2] + 1] > i
        })?;
        let callback = w[at + 1];
        let q = format!("\"{callback}\"");
        let s = single(positions(w, &["=", "TriggerCreate", "(", &q, ")", ";"]))?;
        let t = w[s.checked_sub(1)?];
        p.listener(t, callback)?;
        events.insert((button.into(), t.into(), callback.into()));
    }
    (!events.is_empty()).then_some(events)
}

fn factory<'a>(
    p: &Program<'a>,
    i: usize,
    j: usize,
    independent: bool,
    original: bool,
) -> Option<(Option<&'a str>, usize)> {
    let w = p.w;
    if j != i + 6
        || i < 3
        || w[i - 1] != ";"
        || w[i - 2] != ")"
        || !(1..i - 2)
            .rev()
            .any(|k| w[k] == "(" && p.pairs[k] == i - 2 && bare(w[k - 1]) == "DialogCreate")
    {
        return None;
    }
    let owner = (0..i).rev().find(|&k| {
        matches!(w[k], "void" | "bool")
            && w[k + 2] == "("
            && w.get(p.pairs[k + 2] + 1) == Some(&"{")
            && p.pairs[p.pairs[k + 2] + 1] > i
    })?;
    let factory = w[owner + 1];
    let axis = w[i + 2];
    let brace = p.pairs[owner + 2] + 1;
    let end = p.pairs[brace];
    // Lowering a yielding helper also copies its suffix into its caller's
    // state machine. That copy must match a complete declared shape.
    if independent
        && !original
        && w[owner] == "bool"
        && factory.starts_with("UMSW_Run")
        && axis.starts_with("uwFrame")
    {
        let open = (brace + 1..i)
            .rev()
            .find(|&k| w[k] == "{" && p.pairs[k] > j)?;
        return Some((None, p.pairs[open]));
    }
    if w[owner] != "void"
        || w.get(owner + 3..owner + 5)? != ["int", axis]
        || !independent
            && w[brace..end]
                .iter()
                .any(|t| matches!(*t, "while" | "for" | "Wait"))
    {
        return None;
    }
    Some((Some(factory), end))
}

// Independently constructed variants have no shared base. Each branch
// owns one complete, non-yielding draw and a final publication to its seat.
fn replacement(
    p: &Program<'_>,
    base: &str,
    member: &str,
    i: usize,
    j: usize,
    end: usize,
) -> Option<(Vec<Site>, usize)> {
    let w = p.w;
    let axis = w[i + 2];
    let mut start = j + 5;
    while matches!(
        bare(w.get(start)?),
        "UnitGroupSelect" | "UnitSelect" | "UISetButtonHighlighted"
    ) {
        start = call_end(p, start)? + 1;
    }
    let (items, show) = sites(p, start, base, member, Some(axis))?;
    if !items.iter().any(|s| s.button.is_some())
        || bare(w.get(show)?) != "DialogSetVisible"
        || w.get(show + 1) != Some(&"(")
        || w.get(show + 2..show + 8)? != &w[i..j]
        || w.get(show + 8..end)?
            != [
                ",",
                "PlayerGroupSingle",
                "(",
                axis,
                ")",
                ",",
                "true",
                ")",
                ";",
            ]
    {
        return None;
    }
    stock_calls(&w[j + 5..show])?;
    Some((items, show))
}

fn stock_calls(body: Words) -> Option<()> {
    for pair in body.windows(2) {
        if pair[1] == "("
            && identifier(pair[0])
            && !matches!(
                bare(pair[0]),
                "UnitGroupSelect"
                    | "UnitSelect"
                    | "UISetButtonHighlighted"
                    | "UnitGroupSelected"
                    | "UnitFromId"
                    | "AbilityCommand"
                    | "PlayerGroupSingle"
                    | "PlayerGroupAll"
                    | "StringExternal"
                    | "StringToText"
                    | "Color"
                    | "ColorWithAlpha"
                    | "IntToText"
                    | "DialogLastCreated"
                    | "DialogControlLastCreated"
                    | "libNtve_gf_CreateDialogItemLabel"
                    | "libNtve_gf_CreateDialogItemImage"
                    | "libNtve_gf_CreateDialogItemButton"
                    | "libNtve_gf_SetDialogItemStyle"
            )
        {
            return None;
        }
    }
    Some(())
}

// A guarded factory can be its own complete layout. The author may
// remember a unit parameter after showing it. Replaying that write (or
// invoking the caller's wait loop again) would change gameplay state.
fn guarded(p: &Program<'_>, name: &str, i: usize, j: usize, show: usize) -> Option<()> {
    let w = p.w;
    let (a, b) = p.body(name)?;
    let axis = w[i + 2];
    let owner = w[i..j].concat();
    let guard = format!("if(({owner}==c_invalidDialogId)){{");
    let head = tokens(&guard).ok()?;
    let create = b + 1 + head.len();
    if w.get(b + 1..create)? != head
        || p.pairs[create - 1] + 1 != p.pairs[b]
        || bare(w.get(create)?) != "DialogCreate"
        || call_end(p, create)? + 1 != i
        || w[create + 2..i].contains(&"(")
    {
        return None;
    }
    stock_calls(w.get(j + 5..show)?)?;
    let visible = format!("(DialogLastCreated(),PlayerGroupSingle({axis}),true);");
    let after = call_end(p, show)? + 1;
    if bare(w[show]) != "DialogSetVisible" || w[show + 1..after] != tokens(&visible).ok()? {
        return None;
    }
    match w.get(after..p.pairs[create - 1])? {
        [] => (),
        [root, "[", idx, "]", ".", field, "=", arg, ";"]
            if *root == w[i]
                && *idx == axis
                && *field != w[j - 1]
                && w[a + 1..b - 1].windows(2).any(|s| s == ["unit", *arg]) =>
        {
            ()
        }
        _ => return None,
    }
    Some(())
}

fn waiting_caller(p: &Program<'_>, call: usize, base: &str, member: &str) -> Option<()> {
    let w = p.w;
    let next = call_end(p, call)? + 1;
    if w.get(next..next + 2)? != ["while", "("] {
        return None;
    }
    let block = p.pairs[next + 1] + 1;
    if w.get(block..block + 2)? != ["{", "Wait"] || call_end(p, block + 1)? + 1 != p.pairs[block] {
        return None;
    }
    let test = p.pairs[block] + 1;
    if w.get(test..test + 2)? != ["if", "("] {
        return None;
    }
    let open = p.pairs[test + 1] + 1;
    if w.get(open..open + 3)? != ["{", "DialogDestroy", "("] {
        return None;
    }
    let (target, end) = slot(p, open + 3, base)?;
    if target != member || end != open + 9 || w.get(end..end + 2)? != [")", ";"] {
        return None;
    }
    let seat = w[open + 5];
    if w.get(call + 2..call + 4)? != [seat, ","] {
        if w.get(call + 2..call + 6)? != ["EventPlayer", "(", ")", ","] {
            return None;
        }
        let body = (0..call).rev().find(|&k| {
            w[k] == "bool"
                && w[k + 2] == "("
                && w.get(p.pairs[k + 2] + 1) == Some(&"{")
                && p.pairs[p.pairs[k + 2] + 1] > call
        })?;
        let prefix = &w[body..call];
        let assignment = single(positions(prefix, &[seat, "="]))?;
        if prefix.get(assignment + 2..assignment + 6)? != ["EventPlayer", "(", ")", ";"] {
            return None;
        }
    }
    let owner = w[open + 3..end].concat();
    let sentinel = format!("{owner}==c_invalidDialogId");
    single(positions(&w[next..block], &tokens(&sentinel).ok()?))?;
    let live = format!("if(({owner}!=c_invalidDialogId)){{");
    let clear = format!("{owner}=c_invalidDialogId;");
    let close = p.pairs[open];
    if w.get(test..=open)? != tokens(&live).ok()?
        || !w.get(end + 2..close)?.starts_with(&tokens(&clear).ok()?)
        || w[next..close].iter().any(|s| {
            matches!(
                *s,
                "DialogLastCreated"
                    | "DialogControlLastCreated"
                    | "DialogCreate"
                    | "TriggerExecute"
            )
        })
    {
        return None;
    }
    Some(())
}

pub(super) fn derive(p: &Program<'_>, window: &str, original: bool) -> Option<(Family, Edits)> {
    let (base, m) = window.split_once("[i0].")?;
    let w = p.w;
    let mut assignments = vec![];
    let mut visible = BTreeSet::new();
    if w.len() < 3 {
        return None;
    }
    let mut creations = BTreeSet::new();
    for i in 0..w.len() {
        let Some((name, j)) = slot(p, i, base) else {
            continue;
        };
        if name != m {
            continue;
        }
        let tail = &w[j..];
        if tail.starts_with(&["=", "DialogLastCreated", "(", ")", ";"]) {
            assignments.push((i, j));
        } else if original
            && !(tail.starts_with(&["=", "c_invalidDialogId", ";"])
                || matches!(tail, ["==" | "!=", "c_invalidDialogId", ..])
                || (i >= 2
                    && w[i - 1] == "("
                    && matches!(w[i - 2], "DialogDestroy" | "UMSL47_HideDialog")))
        {
            if i >= 2
                && w[i - 1] == "("
                && bare(w[i - 2]).starts_with("libNtve_gf_CreateDialogItem")
            {
                creations.insert(call_end(p, i - 2)?);
            } else if i >= 2 && w[i - 2..i] == ["DialogSetVisible", "("] {
                visible.insert(i - 2);
            } else {
                return None;
            }
        }
    }
    let mut branches = vec![];
    let mut edits = vec![];
    let mut names = BTreeSet::new();
    let mut copies = BTreeSet::new();
    let mut declared = BTreeSet::new();
    let mut base_sites = vec![];
    let mut isolated = false;
    let mut callers = Vec::new();
    let independent = assignments.len() > 1;
    for (i, j) in assignments {
        let (name, end) = factory(p, i, j, independent, original)?;
        edits.push((j + 4, START.into()));
        if independent {
            let (seq, show) = replacement(p, base, m, i, j, end)?;
            if original && !visible.remove(&show) {
                return None;
            }
            if name.is_none() {
                copies.insert(shape(&seq));
                branches.push(seq);
                continue;
            }
            declared.insert(shape(&seq));
            branches.push(seq);
        } else {
            let (items, show) = sites(p, j + 5, base, m, Some(w[i + 2]))?;
            isolated = guarded(p, name?, i, j, show).is_some();
            base_sites = items;
            if base_sites.len() > 24 || !base_sites.iter().any(|s| s.button.is_some()) {
                return None;
            }
        }
        let factory = name?;
        if !names.insert(factory) {
            return None;
        }
    }
    // Scan callers once for the whole family, even when many helpers
    // draw the same layout. Lowered copies already belong to a worker.
    if !independent || original {
        for k in 1..w.len() {
            if w.get(k + 1) != Some(&"(") || w[k - 1] == "void" || !names.contains(w[k]) {
                continue;
            }
            let next = call_end(p, k)? + 1;
            if independent {
                // A caller which keeps using a creation cursor could add
                // children that do not belong to the factory recipe.
                if !matches!(w.get(next)?, &"}" | &"return") {
                    return None;
                }
            } else {
                callers.push(k);
                let (extension, _) = sites(p, next, base, m, None)?;
                if !extension.is_empty() {
                    branches.push(extension)
                }
            }
        }
    }
    if !visible.is_empty() || !copies.is_subset(&declared) || independent && names.len() < 2 {
        return None;
    }
    let factory = names.into_iter().collect::<Vec<_>>().join(",");
    if branches.is_empty() {
        if !isolated || callers.is_empty() || w.contains(&format!("\"{factory}\"").as_str()) {
            return None;
        }
        if original {
            for call in callers {
                waiting_caller(p, call, base, m)?;
            }
        }
    }
    branches.sort_by_cached_key(|s| shape(s));
    let mut recipe = String::new();
    let mut buttons = BTreeMap::new();
    let mut signatures = BTreeMap::<Shape, usize>::new();
    let required = (1u32 << base_sites.len()) - 1;
    let mut masks = BTreeSet::from([0, required]);
    let mut writes = BTreeMap::<String, usize>::new();
    for (number, seq) in std::iter::once(&base_sites).chain(&branches).enumerate() {
        let offset = if number == 0 {
            0
        } else {
            *signatures.entry(shape(seq)).or_insert(recipe.len())
        };
        let append = offset == recipe.len();
        if offset + seq.len() > 24 {
            return None;
        }
        for (n, s) in seq.iter().enumerate() {
            let index = n + offset;
            if append {
                recipe.push(s.symbol);
            }
            if let Some(b) = &s.button {
                *buttons.entry(b.clone()).or_default() |= 1u32 << index;
                *writes.entry(b.clone()).or_default() += 1;
            }
            creations.remove(&s.after);
            edits.push((
                s.after,
                format!(
                    "UMSW75_Publish({},DialogControlLastCreated(),{index});",
                    s.parent
                ),
            ));
        }
        masks.insert(required | (((1u32 << seq.len()) - 1) << offset));
    }
    if !creations.is_empty() {
        return None;
    }
    let mut events = BTreeSet::new();
    if original {
        for (b, n) in writes {
            let member = b.split_once("[i0].")?.1;
            let actual = (0..w.len())
                .filter(|&i| {
                    slot(p, i, base).is_some_and(|(s, j)| {
                        s == member
                            && w.get(j..j + 5)
                                == Some(&["=", "DialogControlLastCreated", "(", ")", ";"][..])
                    })
                })
                .count();
            if n != actual {
                return None;
            }
            events.extend(listeners(p, &b)?);
        }
    }
    let paths = format!(
        "/{}/",
        masks
            .into_iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("/")
    );
    Some((
        Family {
            window: window.into(),
            buttons,
            factory,
            recipe,
            required,
            paths,
            listeners: events,
        },
        edits,
    ))
}

pub fn install(
    map: &mut String,
    frames: &mut String,
    original: &str,
    candidates: &BTreeMap<String, Names>,
    shared: bool,
) -> Result<BTreeMap<String, Family>, String> {
    let mut out = BTreeMap::new();
    if candidates.is_empty() {
        return Ok(out);
    }
    let raw = tokens(original.trim_start_matches('\u{feff}'))?;
    if raw.iter().any(|w| {
        matches!(*w, "DialogDestroyAll" | "DialogControlDestroyAll")
            || w.starts_with("UMSW75_")
            || w.starts_with("UMSF76_")
    }) {
        return Ok(out);
    }
    let source = Program::parse(&raw)?;
    let full = format!("{map}\n{frames}");
    let syntax = Syntax::parse(&full)?;
    let words = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let generated = Program::parse(&words)?;
    let mut left = vec![];
    let mut right = vec![];
    let split = map.chars().count();
    for (window, buttons) in candidates {
        let Some((f, _)) = derive(&source, window, true) else {
            continue;
        };
        // The eligibility set is unordered, even though the receipt is sorted.
        if f.buttons.len() != buttons.len() || !f.buttons.keys().all(|b| buttons.contains(b)) {
            continue;
        }
        let Some((mut live, edits)) = derive(&generated, window, false) else {
            continue;
        };
        live.listeners.clone_from(&f.listeners);
        if live.note() != f.note() {
            continue;
        }
        for (idx, text) in edits {
            let pos = syntax.items[idx].end;
            let addition = format!("\n        {text}");
            if pos <= split {
                left.push((pos, pos, addition));
            } else {
                let pos = pos - split - 1;
                right.push((pos, pos, addition));
            }
        }
        for path in buttons.iter().chain(std::iter::once(window)) {
            if out.insert(path.clone(), f.clone()).is_some() {
                return Err("Overlapping panel families".into());
            }
        }
    }
    if !out.is_empty() {
        *map = format!("{FORWARD}{}", patch(map, left)?);
        *frames = format!(
            "{}\n{}",
            if shared { "" } else { PUBLISH },
            patch(frames, right)?
        );
    }
    Ok(out)
}

// Strip only the observer statements, retain a token map and rederive the
// source sites. Every insertion must immediately follow its own creator.
pub(super) fn verify(w: Words, rows: &[String]) -> Result<(usize, usize, usize), String> {
    let entries = rows
        .iter()
        .filter(|s| s.split('\t').next() == Some(TAG))
        .collect::<Vec<_>>();
    if entries.is_empty() {
        if w.iter().any(|t| t.starts_with("UMSF76_")) {
            return Err("Missing variant receipts".into());
        }
        return Ok((0, 0, 0));
    }
    check::once(w, FORWARD)?;
    check::once(w, HELPERS)?;
    let full = Program::parse(w)?;
    let mut at = vec![];
    let mut cleaned = vec![];
    let mut i = 0;
    while i < w.len() {
        if i > 0 && w[i - 1] == ";" && matches!(w[i], "UMSW75_Start" | "UMSW75_Publish") {
            if let Some(end) = call_end(&full, i) {
                i = end + 1;
                continue;
            }
        }
        at.push(i);
        cleaned.push(w[i]);
        i += 1;
    }
    let p = Program::parse(&cleaned)?;
    let mut count = 0;
    let mut starts = 0;
    for row in &entries {
        let mut cols = row.split('\t');
        let window = cols.nth(2).ok_or("Missing variant owner")?;
        let (mut f, edits) =
            derive(&p, window, false).ok_or_else(|| format!("Changed variant builder {window}"))?;
        for spec in cols.nth(3).ok_or("Missing variant events")?.split(',') {
            let parts = spec.split(':').collect::<Vec<_>>();
            let [button, trigger, callback] = parts.as_slice() else {
                return Err("Invalid panel listener".into());
            };
            let (_, brace) = p.body(callback).ok_or("Missing panel listener")?;
            p.listener(trigger, callback)
                .ok_or("Changed panel listener")?;
            let reference = button.replace("[i0]", "[EventPlayer()]");
            check::once(
                &cleaned[brace..p.pairs[brace]],
                &format!("EventDialogControl()=={reference}"),
            )?;
            f.listeners.insert((
                button.to_string(),
                trigger.to_string(),
                callback.to_string(),
            ));
        }
        if f.buttons
            .keys()
            .any(|b| !f.listeners.iter().any(|(s, _, _)| s == b))
            || f.note() != **row
        {
            return Err(format!("Mismatched panel variants {window}"));
        }
        let opened = edits.iter().filter(|(_, text)| text == START).count();
        starts += opened;
        count += edits.len() - opened;
        for (index, text) in edits {
            if !w[at[index] + 1..].starts_with(&tokens(&text)?) {
                return Err(format!("Missing variant publication {window}"));
            }
        }
        let key = crate::keys::binding_key(window, "Dialog");
        for text in [f.capture(0), f.capture(1), f.capture(2), f.restore()] {
            check::once(w, &format!(r#"k="{key}"+"_"+IntToString(i0); {text}"#))?;
        }
    }
    Ok((entries.len(), starts, count))
}
