//! A local dialog can outlive a worker slice. Its continuation stores a
//! portable invocation token. Shared global arrays are routed per element.
use super::super::variants::call_end;
use super::*;
use crate::keys::binding_key;

pub(super) mod discover;
pub mod lists;
mod workers;
pub const RUNTIME: &str = galaxy!("SuspendedWindow97");
const OBSERVE: &str = galaxy!("SuspendedPublish97");
const TAG: &str = "SuspendedWindow97";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Window {
    worker: String,
    local: String,
    shape: String,
    stops: u32,
    // Source order includes anonymous decorations.
    fields: Vec<String>,
    // True only when the whole field is owned by this local.
    families: BTreeMap<String, bool>,
    // Private callbacks borrow a single cell, never an arbitrary raw ID.
    borrowers: BTreeMap<String, (String, usize)>,
    pub lists: Vec<lists::List>,
    pub(super) completed: BTreeSet<String>,
}

impl Window {
    fn key(&self) -> String {
        binding_key(&format!("{}.{}", self.worker, self.local), "Dialog")
    }
    pub fn fields(&self) -> impl Iterator<Item = &str> {
        self.families.keys().map(String::as_str)
    }
    pub fn exclusive(&self, path: &str) -> bool {
        self.families.get(path) == Some(&true) || self.completed.contains(path)
    }
    pub(super) fn cells(&self, path: &str) -> Option<BTreeSet<String>> {
        if self.families.get(path) != Some(&false) || self.completed.contains(path) {
            return None;
        }
        Some(
            self.links()
                .map(|(_, f)| f.to_owned())
                .chain(self.lists.iter().map(|l| l.title()))
                .filter(|f| indexed_path(f) == path)
                .collect(),
        )
    }
    pub fn first(&self) -> &str {
        self.families.iter().find(|(_, all)| **all).unwrap().0
    }
    pub fn note(&self) -> String {
        let data = serde_json::to_string(&(
            &self.worker,
            &self.local,
            &self.shape,
            self.stops,
            &self.fields,
            &self.families,
            &self.borrowers,
        ))
        .unwrap();
        format!("{TAG}\tControl\t{}\t{data}", self.first())
    }
    pub(crate) fn parse(line: &str) -> Option<Self> {
        let (worker, local, shape, stops, fields, families, borrowers) =
            serde_json::from_str(line.splitn(4, '\t').nth(3)?).ok()?;
        let w = Self {
            worker,
            local,
            shape,
            stops,
            fields,
            families,
            borrowers,
            lists: vec![],
            completed: BTreeSet::new(),
        };
        if !w.families.values().any(|a| *a)
            || w.shape.len() != w.fields.len()
            || !(1..=24).contains(&w.fields.len())
            || !w.shape.bytes().all(|c| matches!(c, b'I' | b'L'))
            || w.links().map(|(_, f)| f).collect::<BTreeSet<_>>().len() != w.links().count()
            || !w
                .links()
                .map(|(_, f)| indexed_path(f))
                .collect::<BTreeSet<_>>()
                .iter()
                .eq(w.families.keys())
            || w.note() != line
        {
            return None;
        }
        Some(w)
    }
    fn links(&self) -> impl Iterator<Item = (usize, &str)> {
        self.fields
            .iter()
            .enumerate()
            .filter(|(_, name)| !name.is_empty())
            .map(|(i, f)| (i, f.as_str()))
    }
    fn release(&self) -> String {
        let key = self.key();
        let mut code = format!("void UMSW97_Clear{key}(int umsWindow97) {{\n");
        for (i, f) in self.links() {
            code+=&format!("    if ({f}>0 && {f}==UMSW97_Cell(umsWindow97,{i})) {{ {f}=c_invalidDialogControlId; }}\n");
        }
        code += &format!("    UMSW97_Forget(\"{key}\",umsWindow97);\n}}");
        code
    }
    pub fn helper(&self) -> String {
        let key = self.key();
        let mut code=format!("bool UMSF97_Work{key}(int umsPhase97) {{\n    if (umsPhase97==3) {{\n        if (!UMSF97_Stage(\"{key}\")) {{ return false; }}\n");
        let mut check = String::new();
        for (site, f) in self.links() {
            let family = indexed_path(f);
            let exclusive = self.exclusive(&family);
            let token = format!("UMS_LoadInt(\"{key}ref{site}\")-1");
            code+=&format!("        if ({token}>0) {{ {f}=UMSW97_Cell(UMSW97_Window(\"{key}\",{token}),{site}); }}\n");
            if exclusive {
                code += &format!("        else {{ {f}=c_invalidDialogControlId; }}\n");
            }
            check+=&format!("    if (!UMSF97_CheckLink(\"{key}\",{site},{f},umsPhase97,{exclusive})) {{ return false; }}\n");
        }
        code+=&format!("        return true;\n    }}\n    if (!UMSF97_Surface(\"{key}\",\"{}\",{},umsPhase97)) {{ return false; }}\n{check}    return true;\n}}",self.shape,self.stops);
        code
    }
    pub fn invoke(&self, phase: u8) -> String {
        let fail = if matches!(phase, 1 | 2) {
            "return false;"
        } else {
            "return;"
        };
        let prefix = if self.first().contains('[') {
            "i0==0 && "
        } else {
            ""
        };
        format!(
            "if ({prefix}!UMSF97_Work{}({phase})) {{ {fail} }}",
            self.key()
        )
    }
    // A shared field may hold a different live control. Keep the existing
    // codec for that case, even if a sibling was owned by this invocation.
    pub fn external(&self, path: &str, field: &str, save: bool) -> String {
        let k = self.key();
        self.links()
            .filter(|(_, f)| indexed_path(f) == path)
            .map(|(i, f)| {
                let binding = if save {
                    format!("UMSW97_Borrow(\"{k}\",{field},{i})>0")
                } else {
                    format!("UMS_LoadInt(\"{k}ref{i}\")>1")
                };
                if let Some((_, cell)) = f.split_once('[') {
                    format!("(i0=={} && {binding})", cell.trim_end_matches(']'))
                } else {
                    binding
                }
            })
            .collect::<Vec<_>>()
            .join(" || ")
    }
    pub fn route(&self, path: &str, phase: u8) -> String {
        let current = self.external(path, path, true);
        let owned = if phase == 0 {
            current.clone()
        } else {
            self.external(path, path, false)
        };
        let field = if phase == 0 {
            path.into()
        } else {
            format!("UMSF97_Outside({path},{current})")
        };
        let fail = if phase == 1 {
            "return false;"
        } else {
            "return;"
        };
        let exclude = self.exclusions(path);
        let mut code = format!(
            "if ({exclude}!({owned})) {{ if (!UMSF50_Existing(k,{field},true,{phase})) {{ {fail} }}"
        );
        if phase != 1 {
            code += &format!(
                " if ({field}>0) {{ UMSX_Control(k,{path},{}); }}",
                phase == 0
            );
        }
        code + " }"
    }
}

fn release(windows: &[Window]) -> String {
    let mut code = String::new();
    let mut route = String::new();
    for w in windows {
        let key = w.key();
        code += &w.release();
        code.push('\n');
        route += &format!("    if (key==\"{key}\") {{ UMSW97_Clear{key}(id); }}\n");
    }
    code + &format!("void UMSW97_Clear(string key,int id) {{\n{route}}}")
}

pub fn install(
    map: &mut String,
    frames: &mut String,
    source: &str,
    pending: &BTreeSet<String>,
    available: &BTreeMap<String, usize>,
    shared: bool,
    grid: bool,
) -> Result<Vec<Window>, String> {
    if available.is_empty() || !frames.contains("uwDataint") || !frames.contains("DialogDestroy(") {
        return Ok(vec![]);
    }
    let words = tokens(source.trim_start_matches('\u{feff}'))?;
    if words.iter().any(|s| {
        s.starts_with("UMSW97_")
            || s.starts_with("UMSF97_")
            || matches!(*s, "DialogDestroyAll" | "DialogControlDestroyAll")
    }) {
        return Ok(vec![]);
    }
    let raw = Program::parse(&words)?;
    let syntax = Syntax::parse(frames)?;
    let w = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let generated = Program::parse(&w)?;
    let mut windows = vec![];
    let mut used = BTreeSet::new();
    let mut patches = vec![];
    for candidate in discover::find(&raw, available, &generated) {
        if candidate.fields().any(|s| used.contains(s)) {
            continue;
        }
        let Some(changes) = workers::edits(&generated, &candidate, false) else {
            continue;
        };
        if changes
            .iter()
            .any(|(i, _, _)| patches.iter().any(|(p, _, _)| p == i))
        {
            continue;
        }
        used.extend(candidate.fields().map(str::to_string));
        patches.extend(changes);
        windows.push(candidate);
    }
    if windows.is_empty() {
        return Ok(windows);
    }
    let helpers = format!("{OBSERVE}\n{}", release(&windows));
    *frames = extend_workers(frames, &syntax, patches, &helpers, shared, grid)?;
    lists::install(map, frames, &raw, pending, available, &mut windows)?;
    Ok(windows)
}

pub(super) fn verify(w: Words, rows: &[String]) -> Result<bool, String> {
    let mut windows = rows
        .iter()
        .filter(|s| s.split('\t').next() == Some(TAG))
        .map(|l| Window::parse(l).ok_or("Malformed suspended window"))
        .collect::<Result<Vec<_>, _>>()?;
    lists::verify(w, rows, &mut windows)?;
    super::pages::verify(w, rows, &mut windows)?;
    let special = |s: &&str| s.starts_with("UMSW97_") || s.starts_with("UMSF97_");
    if windows.is_empty() {
        if w.iter().copied().any(|s| special(&s)) {
            return Err("Missing suspended window evidence".into());
        }
        return Ok(false);
    }
    let p = Program::parse(w)?;
    let mut expected = BTreeMap::<String, usize>::new();
    let mut count = |text: &str| -> Result<(), String> {
        for op in tokens(text)?.into_iter().filter(special) {
            *expected.entry(op.into()).or_default() += 1;
        }
        Ok(())
    };
    for text in [OBSERVE, RUNTIME, &release(&windows)] {
        check::once(w, text)?;
        count(text)?;
    }
    let keyed = |field: &str, code: &str| {
        let key = binding_key(field, "Control");
        let suffix = if field.ends_with("[i0]") {
            r#"+"_"+IntToString(i0)"#
        } else {
            ""
        };
        check::once(w, &format!(r#"k="{key}"{suffix};{code}"#))
    };
    let mut fields = BTreeSet::new();
    for window in &windows {
        for field in window.fields() {
            if crate::transfer::seat_windows::stream::links::routed(rows, field) {
                if window.exclusive(field) || !fields.insert(field) {
                    return Err("Overlapping suspended draw reference".into());
                }
                count(&window.external(field, field, true))?;
                continue;
            }
            let status = if window.exclusive(field) {
                "Supported"
            } else {
                "Partial"
            };
            let prefix = format!("{status}\tControl\t{field}\tSuspended local dialog.");
            if !fields.insert(field) || rows.iter().filter(|s| s.starts_with(&prefix)).count() != 1
            {
                return Err(format!("Inconsistent suspended control {field}"));
            }
        }
        let helper = window.helper();
        check::once(w, &helper)?;
        count(&helper)?;
        let edits = workers::edits(&p, window, true)
            .ok_or_else(|| format!("Changed suspended worker {}", window.worker))?;
        for (_, _, text) in edits {
            count(&text)?;
        }
        for phase in 0..4 {
            let code = window.invoke(phase);
            keyed(window.first(), &code)?;
            count(&code)?;
        }
        for f in window.fields().filter(|f| !window.exclusive(f)) {
            if crate::transfer::seat_windows::stream::links::routed(rows, f) {
                continue;
            }
            for code in [window.route(f, 0), window.route(f, 1), window.route(f, 2)] {
                keyed(f, &code)?;
                count(&code)?;
            }
        }
    }
    for op in w.iter().copied().filter(special) {
        let n = expected
            .get_mut(op)
            .ok_or("Unrecognized suspended window operation")?;
        *n = n
            .checked_sub(1)
            .ok_or("Duplicate suspended window operation")?;
    }
    if expected.values().any(|&v| v != 0) {
        return Err("Missing suspended window operation".into());
    }
    Ok(true)
}
