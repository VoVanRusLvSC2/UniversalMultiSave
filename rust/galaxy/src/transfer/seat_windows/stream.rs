//! A projected owner already has independent transfers for its named
//! controls. Observe actual runtime allocations, including unbound artwork.
//! Later actions may append items, so a contiguous factory is not required.
use super::{binding_key, ident, positions, tokens, BTreeSet, Words};
use crate::frames::panel_children::linked_once as once;
use crate::packed::paired_delimiters;
use std::collections::BTreeMap;
pub mod cursor;
pub mod episode;
mod factory;
use factory::Shape;
pub mod links;
pub mod pin;
pub mod portrait;

pub const RUNTIME: &str = galaxy!("OrderedStream123");
pub const FORWARD: &str =
    "void UMSO123_Open(int parent);\nvoid UMSO123_Add(int parent,int child,int kind);\nvoid UMSO123_Drop(int parent,int child);\nint UMSO126_Window(int parent);\nint UMSO126_Item(int parent);\n";
const TAG: &str = "OrderedStream123\tDialog\t";
const DETAIL:&str="Observed stock draw order, including anonymous items and late publications. Checked child references, vacancies and mapped seats.";
type Members = BTreeMap<String, (String, usize)>;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    Observed,
    Fixed(usize),
    Child,
    Caption,
}

pub struct Stream {
    cursors: usize,
    writes: BTreeMap<usize, String>,
    pub owner: String,
    width: usize,
    members: Members,
    pub codecs: BTreeMap<String, Codec>,
    pub displaced: BTreeSet<String>,
    evidence: Vec<String>,
    pub map: Vec<(usize, String)>,
    pub frames: Vec<(usize, String)>,
}

struct Sites {
    writes: BTreeMap<usize, String>,
    constructors: BTreeMap<String, usize>,
    edits: Vec<(usize, String)>,
    evidence: Vec<String>,
    roots: usize,
}
fn native(s: &str) -> &str {
    s.strip_prefix("UMSX_").unwrap_or(s)
}
fn receiver(w: Words, at: usize, base: &[&str], array: bool) -> Option<usize> {
    if !w.get(at..)?.starts_with(base) {
        return None;
    }
    let j = at + base.len();
    if !array {
        return Some(j);
    }
    if w.get(j) != Some(&"[") {
        return None;
    }
    if w.get(j + 2) == Some(&"]") && (ident(w[j + 1]) || w[j + 1].parse::<usize>().is_ok()) {
        Some(j + 3)
    } else if w.get(j + 1..j + 5) == Some(&["EventPlayer", "(", ")", "]"][..]) {
        Some(j + 5)
    } else {
        None
    }
}

fn kind<'a>(s: &'a str, args: &[&'a str]) -> Option<&'a str> {
    let k = if native(s) == "DialogControlCreate" {
        let [.., ",", ty] = args else { return None };
        ty.strip_prefix("c_triggerControlType")?
    } else {
        native(s).strip_prefix("libNtve_gf_CreateDialogItem")?
    };
    matches!(
        k,
        "Label" | "Button" | "Image" | "CheckBox" | "ListBox" | "ProgressBar"
    )
    .then_some(k)
}
// A retired image row can be forgotten only if the array has no readers
// except the destruction loop. In particular comparisons, events, aliases
// and subsequent setters all prevent this reduction.
fn retirements(w: Words, path: &str, members: &Members, raw: bool, out: &mut Sites) -> Option<()> {
    let Some((root, panel)) = path.split_once("[i0].") else {
        return Some(());
    };
    let (field, (ty, size)) = members.first_key_value()?;
    let item = field
        .strip_prefix(root)?
        .strip_prefix("[i0].")?
        .strip_suffix("[i1]")?;
    if members.len() != 1
        || ty != "c_triggerControlTypeImage"
        || !ident(item)
        || !ident(root)
        || !ident(panel)
    {
        return None;
    }
    for i in positions(w, &[root]) {
        if w.get(i + 1) != Some(&"[") {
            if raw && !(i > 0 && w[i - 1] == "]" && w.get(i + 1) == Some(&";")) {
                return None;
            }
            continue;
        }
        if w.get(i + 3..i + 5)? != ["]", "."] {
            return None;
        }
        let axis = w[i + 2];
        let owner = format!("{root}[{axis}].{panel}");
        let op = if i >= 2 && w[i - 1] == "(" {
            w[i - 2]
        } else {
            ""
        };
        if w[i + 5] == panel && matches!(op, "DialogDestroy" | "UMSL47_HideDialog") {
            if !ident(axis) || !w[i + 6..].starts_with(&[")", ";"]) {
                return None;
            }
            packed_clear(w, i + 8, root, axis, panel, item, *size, raw, out)?;
            out.evidence.push("release".into());
        } else if w[i + 5] == item {
            if w.get(i + 6) != Some(&"[") || w.get(i + 8) != Some(&"]") {
                return None;
            }
            let tail = w.get(i + 9..)?;
            if matches!(op, "DialogControlDestroy" | "UMSL47_HideDialogControl")
                && tail.starts_with(&[")", ";"])
            {
                if !ident(axis) || !ident(w[i + 7]) {
                    return None;
                }
                let f = w[i..i + 9].concat();
                out.edits.push((
                    i + 10,
                    format!("UMSO123_Drop({owner},{f});{f}=c_invalidDialogControlId;"),
                ));
                out.evidence.push("drop".into());
            } else if raw
                && !tail.starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"])
                && !tail.starts_with(&["=", "c_invalidDialogControlId", ";"])
            {
                return None;
            }
        }
    }
    Some(())
}
fn packed_clear(
    w: Words,
    at: usize,
    root: &str,
    axis: &str,
    panel: &str,
    item: &str,
    n: usize,
    raw: bool,
    out: &mut Sites,
) -> Option<()> {
    let clear = (0..n)
        .map(|k| format!("{root}[{axis}].{item}[{k}]=c_invalidDialogControlId;"))
        .collect::<String>();
    let expected = tokens(&clear).ok()?;
    let seq = w.get(at..)?;
    let after = if !raw && seq.starts_with(&expected) {
        &seq[expected.len()..]
    } else {
        seq
    };
    if !after.starts_with(&[
        root,
        "[",
        axis,
        "]",
        ".",
        panel,
        "=",
        "c_invalidDialogId",
        ";",
    ]) {
        return None;
    }
    out.edits.push((at - 1, clear));
    Some(())
}

// A synchronous helper can receive a window as its first parameter. Keep
// the binding local to its body and require every invocation to agree.
fn factories(inputs: &[Words], path: &str) -> Option<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    if path.contains('[') {
        return Some(found);
    }
    let owner = tokens(path).ok()?;
    for w in inputs {
        let wrappers = factory::collect(w, true)?;
        let pairs = paired_delimiters(w).ok()?;
        for i in 1..w.len().saturating_sub(4) {
            if w[i - 1] != "void"
                || !w[i + 1..].starts_with(&["(", "int"])
                || w.get(pairs[i + 1] + 1) != Some(&"{")
                || w[i].starts_with("UMS")
                || wrappers.contains_key(w[i])
            {
                continue;
            }
            let first = pairs[i + 1] + 1;
            let body = &w[first..pairs[first]];
            let param = w[i + 3];
            if !body.windows(4).any(|s| {
                (native(s[0]).starts_with("libNtve_gf_CreateDialogItem")
                    || native(s[0]) == "DialogControlCreate")
                    && s[1..] == ["(", param, ","]
            }) {
                continue;
            }
            let mut used = false;
            let mut foreign = false;
            for code in inputs {
                for at in positions(code, &[w[i], "("]) {
                    if at > 0 && code[at - 1] == "void" {
                        continue;
                    }
                    let tail = &code[at + 2..];
                    if tail.starts_with(&owner)
                        && matches!(tail.get(owner.len()), Some(&",") | Some(&")"))
                    {
                        used = true;
                    } else {
                        foreign = true;
                    }
                }
            }
            if used {
                if foreign || body.windows(2).any(|s| s == [param, "="]) || body.contains(&"Wait") {
                    return None;
                }
                found.insert(w[i].to_owned());
            }
        }
    }
    Some(found)
}

fn sites(
    w: Words,
    path: &str,
    members: &Members,
    raw: bool,
    packed: bool,
    helpers: &BTreeSet<String>,
    custom: &factory::Helpers,
) -> Option<Sites> {
    let array = path.contains("[i0]");
    let (parent, member) = path.split_once("[i0]").unwrap_or((path, ""));
    let base = tokens(parent).ok()?;
    let suffix = tokens(member).ok()?;
    let receive = |i| {
        let j = receiver(w, i, &base, array)?;
        w.get(j..)?.starts_with(&suffix).then_some(j + suffix.len())
    };
    let pairs = paired_delimiters(w).ok()?;
    // The fallback constructors used by the normal prepare pass have
    // their own checked recipes. They are never author publications.
    let mut recipes = Vec::new();
    if packed {
        for (i, t) in w.iter().enumerate() {
            if (t.starts_with("UMSX_UIA")
                || t.starts_with("UMSX_ChildA")
                || t.starts_with("UMSF47_SharedA"))
                && w.get(i + 1) == Some(&"(")
                && w.get(pairs[i + 1] + 1) == Some(&"{")
            {
                let first = pairs[i + 1] + 1;
                recipes.push(first..pairs[first]);
            }
        }
    }
    let mut result = Sites {
        writes: BTreeMap::new(),
        constructors: BTreeMap::new(),
        edits: vec![],
        evidence: vec![],
        roots: 0,
    };
    retirements(w, path, members, raw, &mut result)?;
    let mut cursor = None;
    let mut roots = BTreeSet::new();
    for i in positions(w, &base) {
        if recipes.iter().any(|r| r.contains(&i)) {
            continue;
        }
        let Some(end) = receive(i) else {
            continue;
        };
        if !w[end..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"]) {
            continue;
        }
        if i < 2 || w[i - 1] != ";" || w[i - 2] != ")" {
            return None;
        }
        let mut open = pairs[i - 2];
        while open > 0
            && matches!(
                native(w[open - 1]),
                "DialogSetTitle"
                    | "DialogSetImageVisible"
                    | "DialogSetFullscreen"
                    | "DialogSetVisible"
                    | "DialogSetPositionRelative"
                    | "DialogSetSize"
                    | "DialogSetPosition"
            )
        {
            if !w[open + 1..].starts_with(&["DialogLastCreated", "(", ")", ","])
                || open < 3
                || w[open - 2] != ";"
                || w[open - 3] != ")"
            {
                return None;
            }
            open = pairs[open - 3];
        }
        if open == 0
            || (native(w[open - 1]) != "DialogCreate"
                && !(custom.get(w[open - 1]) == Some(&Shape::Window) && pairs[open] == open + 1))
            || w[open + 1..pairs[open]]
                .windows(2)
                .any(|s| s[1] == "(" && ident(s[0]))
        {
            return None;
        }
        roots.insert(i);
        if array && members.keys().all(|f| !f.contains("[i0]")) {
            let slot = w[i + base.len() + 1].parse::<usize>().ok()?;
            let proof = format!("slot={slot}");
            if result.evidence.contains(&proof) {
                return None;
            }
            result.evidence.push(proof);
        }
        result.roots += 1;
        result
            .edits
            .push((end + 4, format!("UMSO123_Open({});", w[i..end].concat())));
    }
    let mut depth = 0usize;
    let mut parameter = None;
    for (i, &word) in w.iter().enumerate() {
        if helpers.contains(word)
            && i > 0
            && w[i - 1] == "void"
            && w.get(pairs[i + 1] + 1) == Some(&"{")
        {
            parameter = Some(w[i + 3]);
        }
        match word {
            "{" => depth += 1,
            "}" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    parameter = None;
                    cursor = None;
                }
            }
            _ => (),
        }
        let name = native(word);
        let wrapper = custom.get(word).copied();
        if name == "DialogCreate" || wrapper == Some(Shape::Window) {
            cursor = None;
        }
        if roots.contains(&i) {
            let j = receive(i)?;
            cursor = Some(w[i..j].concat());
        }
        if w.get(i + 1) != Some(&"(") {
            continue;
        }
        let at = i + if wrapper == Some(Shape::Typed) { 4 } else { 2 };
        let explicit = receive(at);
        if explicit.is_some() && matches!(name, "DialogDestroy" | "DialogControlDestroyAll") && !raw
        {
            return None;
        }
        if name == "DialogSetPositionRelative" && explicit.is_some() {
            let end = explicit?;
            if w.get(end) != Some(&",") || !ident(w.get(end + 3)?) || w.get(end + 4) != Some(&",") {
                return None;
            }
            result.evidence.push(format!("relative={}", w[end + 3]));
        }
        if !name.starts_with("libNtve_gf_CreateDialogItem")
            && !name.starts_with("DialogControlCreate")
            && !matches!(wrapper, Some(Shape::Typed | Shape::Panel))
        {
            continue;
        }
        if recipes.iter().any(|r| r.contains(&i)) {
            continue;
        }
        let owner = if let Some(j) = explicit {
            if w.get(j) != Some(&",") {
                return None;
            }
            w[at..j].concat()
        } else if parameter.is_some()
            && parameter.as_ref() == w.get(at)
            && w.get(at + 1) == Some(&",")
        {
            w[at].to_owned()
        } else if !raw
            && w[at..].starts_with(&[
                "UMSW108_Parent",
                "(",
                "umsCursor108",
                ",",
                path,
                ",",
                "DialogLastCreated",
                "(",
                ")",
                ")",
                ",",
            ])
        {
            path.to_owned()
        } else if w.get(at..at + 4) == Some(&["DialogLastCreated", "(", ")", ","][..]) {
            let Some(v) = &cursor else { continue };
            v.clone()
        } else {
            continue;
        };
        if i == 0
            || !matches!(w[i - 1], ";" | "{" | "}")
            || (packed && !word.starts_with("UMSX_") && wrapper.is_none())
        {
            return None;
        }
        let k = match wrapper {
            Some(Shape::Panel) => "Panel",
            Some(Shape::Typed) if w[i + 3] == "," => kind("DialogControlCreate", &[",", w[i + 2]])?,
            _ => kind(word, &w[at..pairs[i + 1]])?,
        };
        let expr = w[i..=pairs[i + 1]]
            .iter()
            .map(|t| native(t))
            .collect::<Vec<_>>()
            .join(" ");
        *result.constructors.entry(expr).or_default() += 1;
        let end = pairs[i + 1] + 1;
        if w.get(end) != Some(&";") {
            return None;
        }
        let marker =
            format!("UMSO123_Add({owner},DialogControlLastCreated(),c_triggerControlType{k});");
        // Keep a producer adjacent to its checked handoff. The handoff can
        // publish the previous ID, but never allocates a control itself.
        let mut mark = end;
        if w.get(end + 1).is_some_and(|s| ident(s)) {
            let mut j = end + 2;
            while w.get(j) == Some(&"[")
                && w.get(j + 2) == Some(&"]")
                && (ident(w[j + 1]) || w[j + 1].parse::<usize>().is_ok())
            {
                j += 3;
            }
            if w.get(j..j + 5) == Some(&["=", "DialogControlLastCreated", "(", ")", ";"][..]) {
                mark = j + 4;
            } else if w.get(j..j + 3) == Some(&["=", "UMSF48_Handoff", "("][..])
                && w.get(pairs[j + 2] + 1) == Some(&";")
            {
                mark = pairs[j + 2] + 1;
            }
        }
        result.edits.push((mark, marker));
        if raw {
            // Text styling and fades never allocate another item. An
            // unknown call or control-flow edge ends the cursor proof.
            let mut j = end + 1;
            while j < w.len() && ident(w[j]) {
                if w.get(j + 1) == Some(&"(") {
                    if !(w[j].starts_with("libNtve_gf_SetDialogItem")
                        || w[j].starts_with("DialogControlSet")
                        || w[j] == "DialogControlFadeTransparency")
                        || !w[j + 2..].starts_with(&["DialogControlLastCreated", "(", ")", ","])
                        || w.get(pairs[j + 1] + 1) != Some(&";")
                    {
                        break;
                    }
                    j = pairs[j + 1] + 2;
                    continue;
                }
                j += 1;
                while w.get(j) == Some(&".") && w.get(j + 1).is_some_and(|s| ident(s)) {
                    j += 2;
                }
                while w.get(j) == Some(&"[") {
                    j = pairs[j] + 1;
                }
                if w[j..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
                    if k != "Panel" || !factory::temporary(w, &pairs, j, custom) {
                        result.writes.insert(j, k.to_owned());
                    }
                    j += 5;
                    continue;
                }
                break;
            }
        }
        result.evidence.push(k.to_owned());
    }
    if packed
        && result
            .edits
            .iter()
            .any(|(i, s)| !w[i + 1..].starts_with(&tokens(s).unwrap_or_default()))
    {
        return None;
    }
    Some(result)
}

impl Stream {
    pub fn analyze(
        src: Words,
        map: Words,
        frames: Words,
        path: &str,
        width: usize,
        members: Members,
    ) -> Option<Self> {
        if src.iter().any(|s| s.starts_with("UMSO123_"))
            || members.iter().any(|(f, (t, _))| {
                !matches!(
                    t.as_str(),
                    "c_triggerControlTypeLabel"
                        | "c_triggerControlTypeButton"
                        | "c_triggerControlTypeImage"
                        | "c_triggerControlTypeCheckBox"
                        | "c_triggerControlTypeListBox"
                        | "c_triggerControlTypeProgressBar"
                ) || width > 1 && !f.contains("[i0]")
                    || f.contains("[i1]") && width == 1
            })
        {
            return None;
        }
        let helpers = factories(&[src], path)?;
        if helpers != factories(&[map, frames], path)? {
            return None;
        }
        let source_helpers = factory::collect(src, true)?;
        // Ordinary functions can still carry native calls when workers
        // have already been routed. Enforce routing in the packed proof.
        let linked_helpers = factory::collect(map, true)?;
        let mut original = sites(src, path, &members, true, false, &helpers, &source_helpers)?;
        if original.roots == 0
            || original.roots > 1 && (!members.is_empty() || width == 1)
            || original
                .evidence
                .iter()
                .filter_map(|s| s.strip_prefix("slot="))
                .any(|s| s.parse::<usize>().unwrap_or(width) >= width)
            || original.constructors.is_empty()
        {
            return None;
        }
        let a = sites(map, path, &members, false, false, &helpers, &linked_helpers)?;
        let b = sites(
            frames,
            path,
            &members,
            false,
            false,
            &helpers,
            &linked_helpers,
        )?;
        let mut live = a.evidence;
        live.extend(b.evidence);
        live.sort();
        original.evidence.sort();
        // A lowered asynchronous helper can have a copy per invocation
        // path. Accept extra sites only for identical constructor expressions.
        if live != original.evidence {
            let mut compiled = a.constructors;
            for (expr, n) in b.constructors {
                *compiled.entry(expr).or_default() += n;
            }
            if compiled.len() != original.constructors.len()
                || original
                    .constructors
                    .iter()
                    .any(|(expr, n)| compiled.get(expr).is_none_or(|m| m < n))
                || live
                    .iter()
                    .filter(|s| s.starts_with("relative="))
                    .ne(original
                        .evidence
                        .iter()
                        .filter(|s| s.starts_with("relative=")))
            {
                return None;
            }
        }
        if a.roots + b.roots != original.roots {
            return None;
        }
        Some(Self {
            writes: original.writes,
            cursors: 0,
            owner: path.into(),
            width,
            members,
            codecs: BTreeMap::new(),
            displaced: BTreeSet::new(),
            evidence: live,
            map: a.edits,
            frames: b.edits,
        })
    }

    fn key(&self) -> String {
        binding_key(&self.owner, "Dialog")
    }
    pub fn relative(&self) -> impl Iterator<Item = &str> {
        self.evidence
            .iter()
            .filter_map(|s| s.strip_prefix("relative="))
    }
    pub fn private_only(&self) -> bool {
        self.members.is_empty()
    }
    // A surviving-only handle has no raw codec. Keep its ownership
    // checks, but provide its missing constructor and payload by ordinal.
    pub fn observe(&mut self, src: Words, path: &str, width: usize) -> Option<String> {
        if self.width != 1 || self.members.contains_key(path) || !(1..=1024).contains(&width) {
            return None;
        }
        let stem = path.strip_suffix("[i0]").unwrap_or(path);
        if stem.contains('[') {
            return None;
        }
        let base = tokens(stem).ok()?;
        let pairs = paired_delimiters(src).ok()?;
        let mut kinds = BTreeSet::new();
        for i in positions(src, &base) {
            let mut j = i + base.len();
            if src.get(j) == Some(&"[") {
                j = pairs[j] + 1;
            }
            if src.get(j) != Some(&"=")
                || src.get(j + 1) == Some(&"=")
                || src[j..].starts_with(&["=", "c_invalidDialogControlId", ";"])
            {
                continue;
            }
            kinds.insert(self.writes.get(&j)?);
        }
        let ty = kinds.first()?;
        if kinds.len() != 1
            || !matches!(
                ty.as_str(),
                "Image" | "Button" | "Label" | "CheckBox" | "Panel"
            )
        {
            return None;
        }
        self.members
            .insert(path.into(), (format!("c_triggerControlType{ty}"), width));
        self.codecs.insert(path.into(), Codec::Observed);
        Some(observed_verdict(path))
    }
    pub fn fixed_cells(&mut self, cells: &[(String, String, usize, usize)]) -> bool {
        if self.width < 2 || !self.members.is_empty() || cells.is_empty() {
            return false;
        }
        for (f, t, slot, n) in cells {
            if *slot >= self.width
                || !(1..=1024).contains(n)
                || f.contains('[') && !f.ends_with("[i0]")
                || !self.evidence.contains(&format!("slot={slot}"))
                || self.members.insert(f.clone(), (t.clone(), *n)).is_some()
            {
                return false;
            }
            self.codecs.insert(f.clone(), Codec::Fixed(*slot));
        }
        true
    }
    pub fn simple_art(&self) -> bool {
        self.width == 1
            && self.members.is_empty()
            && self.writes.is_empty()
            && self
                .evidence
                .iter()
                .all(|s| matches!(s.as_str(), "Image" | "Label" | "Panel"))
    }
    pub fn name(&self) -> String {
        format!("UMSO123_Apply{}", self.key())
    }
    pub fn verdict(&self) -> String {
        format!("Supported\tDialog\t{}\t{DETAIL}", self.owner)
    }
    pub fn receipt(&self) -> String {
        let mut s = format!(
            "{TAG}{}\t{}\t{}\t{}",
            self.owner,
            self.width,
            self.cursors,
            self.evidence.join(",")
        );
        for (f, (t, n)) in &self.members {
            let mode = match self.codecs.get(f) {
                Some(Codec::Observed) => 100,
                Some(Codec::Fixed(slot)) => 4 + *slot as u8,
                Some(Codec::Child) => 2,
                Some(Codec::Caption) => 3,
                None => u8::from(self.displaced.contains(f)),
            };
            s += &format!("\t{t}:{n}:{mode}:{f}");
        }
        s
    }
    pub fn code(&self) -> String {
        let key = self.key();
        let owner = self.owner.replace("[i0]", "[umsOuter]");
        let suffix = if self.owner.contains("[i0]") {
            r#"+"_"+IntToString(umsOuter)"#
        } else {
            ""
        };
        let mut bind = String::new();
        let mut assign = String::new();
        for (f, (ty, n)) in &self.members {
            let codec = self.codecs.get(f);
            let array = if self.width > 1 && !matches!(codec, Some(Codec::Fixed(_))) {
                "[i1]"
            } else {
                "[i0]"
            };
            let shared = codec == Some(&Codec::Caption);
            let inner = !shared && f.contains(array);
            let name = f.replace(array, "[umsInner]").replace("[i0]", "[umsOuter]");
            let tail = if inner {
                r#"+"_"+IntToString(umsInner)"#
            } else {
                ""
            };
            let prefix = if matches!(codec, Some(Codec::Fixed(_))) {
                ""
            } else {
                suffix
            };
            let slot = format!("\"{}\"{prefix}{tail}", binding_key(f, "Control"));
            let mode = match codec {
                Some(Codec::Observed) => 3,
                Some(Codec::Child) => 1,
                Some(Codec::Caption) => 2,
                Some(Codec::Fixed(_)) => 0,
                None => 0,
            };
            let value = if shared { "umsShared" } else { &name };
            let mut bind_one=format!("if (!UMSO123_Bind(umsParent,{owner},umsSize,{slot},{value},{ty},umsPhase,{mode})) {{ return false; }}");
            let mut assign_one = format!("{name}=UMSO123_Value({slot},umsFresh);");
            if shared {
                // Populate a single seed. The ordinary shared-caption
                // prepare pass reconstructs the remapped audience mask.
                bind_one=format!("umsShared=0; if (umsPhase==0 || umsPhase==3) {{ umsInner=0; while (umsInner<{n}) {{ if ({name}>0) {{ if (umsShared>0 && umsShared!={name}) {{ return false; }} umsShared={name}; }} umsInner+=1; }} }} {bind_one}");
                assign_one=format!("umsShared=UMSO123_Value({slot},umsFresh); umsInner=0; while (umsInner<{n}) {{ {name}=umsShared; umsShared=c_invalidDialogControlId; umsInner+=1; }}");
            }
            if self.displaced.contains(f) {
                bind_one+=&format!(" if (!UMSO123_Old(umsParent,{owner},umsSize,{slot},{ty},umsPhase,false)) {{ return false; }}");
                assign_one+=&format!(" if (!UMSO123_Old(umsParent,umsFresh,umsSize,{slot},{ty},umsPhase,true)) {{ return false; }}");
            }
            for (list, stmt) in [(&mut bind, bind_one), (&mut assign, assign_one)] {
                let body = if inner {
                    format!("umsInner=0; while (umsInner<{n}) {{ {stmt} umsInner+=1; }}")
                } else {
                    stmt
                };
                if let Some(Codec::Fixed(i)) = codec {
                    *list += &format!("if (umsOuter=={i}) {{ {body} }}\n");
                } else {
                    *list += &format!("{body}\n");
                }
            }
        }
        let width = self.width;
        let method = self.name();
        format!(
            r#"bool {method}(int umsPhase) {{
    int umsOuter=0;
    int umsInner;
    int umsShared;
    int umsFresh;
    int umsSize;
    string umsParent;
    while (umsOuter<{width}) {{
        umsParent="{key}"{suffix};
        umsSize=UMSO123_Count(umsParent,{owner},umsPhase);
        if (umsSize<0) {{ return false; }}
        {bind}
        umsFresh={owner};
        if (umsPhase==2) {{
            umsFresh=c_invalidDialogId;
            if (UMS_LoadBool(umsParent+"Live")) {{
                umsFresh=UMSF49_ResolveWindow(umsParent,0);
                if (umsFresh<=0) {{ return false; }}
            }}
        }}
        if (!UMSO123_Draw(umsParent,umsFresh,umsSize,umsPhase)) {{
            if (umsPhase==2) {{ UMSO123_Retire(umsFresh); UMS_RegisterDialog(umsParent,{owner}); }}
            return false;
        }}
        if (umsPhase==2) {{
            UMSO123_Retire({owner});
            {owner}=umsFresh;
            UMS_RegisterDialog(umsParent,umsFresh);
            {assign}
        }}
        umsOuter+=1;
    }}
    return true;
}}"#
        )
    }
}

fn observed_verdict(path: &str) -> String {
    format!("Supported\tControl\t{path}\tObserved allocation. Checked owner, type, ordinal and seat journal with the original handle guard.")
}
pub(super) fn verify(w: Words, rows: &[String]) -> Result<(), String> {
    links::verify(w, rows)?;
    pin::verify(w, rows)?;
    portrait::verify(w, rows)?;
    let mut seen = BTreeSet::new();
    let mut edits = 0;
    for r in rows.iter().filter_map(|s| s.strip_prefix(TAG)) {
        let mut parts = r.split('\t');
        let owner = parts.next().ok_or("Missing draw owner")?;
        let width = parts
            .next()
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|n| (1..=64).contains(n))
            .ok_or("Bad draw width")?;
        let cursors = parts
            .next()
            .and_then(|n| n.parse::<usize>().ok())
            .ok_or("Missing draw cursors")?;
        let evidence = parts
            .next()
            .ok_or("Missing item shapes")?
            .split(',')
            .map(String::from)
            .collect::<Vec<_>>();
        let mut members = Members::new();
        let mut codecs = BTreeMap::new();
        let mut displaced = BTreeSet::new();
        for child in parts {
            let [t, n, old, f] = child.split(':').collect::<Vec<_>>()[..] else {
                return Err("Invalid projected binding".into());
            };
            let history = rows
                .iter()
                .any(|r| r.starts_with(&format!("Displaced48\tControl\t{f}\t{owner}\t")));
            let child = rows.iter().any(|r| {
                r.starts_with(&format!(
                    "BuilderControl49\tControl\t{f}\t{owner}\t{t}\tChild\t"
                ))
            });
            let shared = rows.contains(&format!("SharedSeatCaption50\tControl\t{f}\t{owner}"));
            if old == "100" {
                if width != 1
                    || child
                    || shared
                    || history
                    || !rows.contains(&observed_verdict(f))
                    || !rows.contains(&format!("LiveOwnerCheck\tControl\t{f}\t{owner}"))
                {
                    return Err("Lost observed control proof".into());
                }
                codecs.insert(f.into(), Codec::Observed);
            } else if let Some(i) = old.parse::<usize>().ok().and_then(|n| n.checked_sub(4)) {
                let physical = owner.replace("[i0]", &format!("[{i}]"));
                if i >= width
                    || width == 1
                    || child
                    || shared
                    || history
                    || f.contains('[') && (!f.ends_with("[i0]") || f.matches('[').count() != 1)
                    || !f.contains('[') && n != "1"
                    || !rows.contains(&format!("WindowEdge49\tControl\t{f}\t{owner}\t{physical}"))
                    || !evidence.contains(&format!("slot={i}"))
                {
                    return Err("Lost fixed child slot".into());
                }
                codecs.insert(f.into(), Codec::Fixed(i));
            } else if old
                != if history {
                    "1"
                } else if child {
                    "2"
                } else if shared {
                    "3"
                } else {
                    "0"
                }
            {
                return Err("Changed draw history".into());
            }
            if child {
                codecs.insert(f.into(), Codec::Child);
            }
            if shared {
                codecs.insert(f.into(), Codec::Caption);
            }
            if history {
                displaced.insert(f.to_owned());
            }
            let size = n
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=1024).contains(n))
                .ok_or("Bad draw member width")?;
            let claimed = rows
                .iter()
                .any(|r| r.starts_with(&format!("Supported\tControl\t{f}\t")));
            let route = child
                || old == "100"
                || shared && t == "c_triggerControlTypeLabel"
                || t == "c_triggerControlTypeImage"
                    && rows.iter().any(|r| {
                        r.starts_with(&format!("DelayedImages108\tControl\t{f}\t{owner}\t"))
                    })
                || t == "c_triggerControlTypeLabel"
                    && rows.iter().any(|r| {
                        r.starts_with(&format!("ChoiceLabel109\tControl\t{f}\t{owner}\t"))
                    })
                || rows.iter().any(|r| {
                    r.starts_with(&format!(
                        "BuilderControl49\tControl\t{f}\t{owner}\t{t}\tRaw48\t"
                    )) || r.starts_with(&format!(
                        "Decoration49\tControl\t{f}\t{owner}\t{}\t",
                        t.trim_start_matches("c_triggerControlType")
                    )) || r.starts_with(&format!(
                        "Supported\tControl\t{f}\tProjected stock control with window factory."
                    ))
                });
            if !claimed || !route || members.insert(f.into(), (t.into(), size)).is_some() {
                return Err("Lost projected field".into());
            }
        }
        let helpers = factories(&[w], owner).ok_or("Lost draw helper")?;
        let fixed = members
            .keys()
            .all(|f| matches!(codecs.get(f), Some(Codec::Fixed(_))));
        let empty = Members::new();
        let mut proof = sites(
            w,
            owner,
            if fixed { &empty } else { &members },
            false,
            true,
            &helpers,
            &factory::collect(w, false).ok_or("Invalid draw wrappers")?,
        )
        .ok_or_else(|| format!("Missing draw marker for {owner}"))?;
        proof.evidence.sort();
        if !seen.insert(owner)
            || proof.roots == 0
            || proof.roots > 1 && (!fixed || width == 1)
            || proof.evidence != evidence
        {
            return Err("Changed draw sequence".into());
        }
        edits += proof
            .edits
            .iter()
            .filter(|(_, s)| s.starts_with("UMSO123_"))
            .count();
        let family = Stream {
            cursors,
            writes: BTreeMap::new(),
            owner: owner.into(),
            width,
            members,
            displaced,
            evidence,
            codecs,
            map: vec![],
            frames: vec![],
        };
        cursor::verify(w, &family)?;
        if family.relative().any(|p| {
            !rows.iter().any(|r| {
                r.strip_prefix(&format!("RelativeRoot71\tDialog\t{p}\t"))
                    .is_some_and(|children| children.split(',').any(|s| s == owner))
            })
        }) {
            return Err("Lost draw anchor".into());
        }
        if !rows.contains(&family.verdict()) {
            return Err("Invalid draw verdict".into());
        }
        once(w, &family.code())?;
        for phase in 0..4 {
            let f = family.name();
            once(
                w,
                &format!("if(!{f}({phase})){{return UMSF54_OrderIssue({phase},\"{f}\");}}"),
            )?;
        }
    }
    let workers = episode::verify(w, rows)?;
    if workers {
        edits += tokens(episode::RUNTIME)?
            .iter()
            .filter(|&&s| matches!(s, "UMSO123_Add" | "UMSO123_Open" | "UMSO123_Drop"))
            .count();
    }
    if !seen.is_empty() || workers {
        once(w, RUNTIME)?;
        once(w, FORWARD)?;
        once(w, galaxy!("OrderedWindow50"))?;
        for template in [RUNTIME, FORWARD] {
            edits += tokens(template)?
                .iter()
                .filter(|&&s| matches!(s, "UMSO123_Add" | "UMSO123_Open" | "UMSO123_Drop"))
                .count();
        }
    }
    if w.iter()
        .filter(|&&s| matches!(s, "UMSO123_Add" | "UMSO123_Open" | "UMSO123_Drop"))
        .count()
        != edits
    {
        return Err("Unexpected draw publication".into());
    }
    Ok(())
}
