//! A single ordered graph for stock allocations. The runtime samples the
//! result of each native call once, including calls inside resumed workers.
//! A template factory, private library or targeted event requires its own codec.
use super::{pipeline::Field, Output, Phase, Row};
use crate::{
    calls::{Call, Syntax},
    frames::registrations::patch,
    packed::{positions, tokens, Words},
};
use std::collections::{BTreeMap, BTreeSet};

pub const FORWARD: &str = r#"int UMSJ_Window(int id);
int UMSJ_Child(int id);
int UMSJ_Standard(int kind,string path);
int UMSJ_Attach(int parent,int kind,string path);
void UMSJ_Drop(int id);
void UMSJ_Remove(int id);
void UMSJ_Clear();
int UMSJ_Park(int id,bool control);
int UMSJ_Resume(int i,bool control);
"#;
pub const JOURNAL: &str = galaxy!("WidgetGraph");
pub const HELPERS: &[&str] = &[
    galaxy!("WindowGraph49"),
    galaxy!("GraphControl49"),
    galaxy!("StockPosition"),
    galaxy!("ForgetControl"),
];

#[derive(Default, Debug)]
pub struct Graph {
    recipes: BTreeSet<(u8, String, String)>,
    pub windows: usize,
    pub children: usize,
    pub resets: usize,
    pub frame_cells: usize,
    pub xml: usize,
}
type Edit = (usize, usize, String);
fn native(s: &str) -> &str {
    s.strip_prefix("UMSX_").unwrap_or(s)
}

fn kind(k: &str) -> bool {
    matches!(
        k.strip_prefix("c_triggerControlType"),
        Some(
            "Image"
                | "Button"
                | "Label"
                | "CheckBox"
                | "Slider"
                | "ListBox"
                | "Pulldown"
                | "ProgressBar"
                | "EditBox"
                | "Portrait"
                | "UnitModel"
                | "UnitStatusDurationBar"
        )
    )
}
fn single<'a>(tree: &Syntax<'a>, call: &Call, index: usize) -> Option<&'a str> {
    let (a, b) = *call.spans.get(index)?;
    let t = &tree.items[tree.items.binary_search_by_key(&a, |t| t.start).ok()?];
    (t.end == b).then_some(t.text)
}

impl Graph {
    /// Resolve subscripts syntactically, ignoring their runtime value. Only a
    /// typed cursor or an alias of the same handle kind can publish an ID.
    pub fn closed(source: &str, fields: &[Field]) -> bool {
        let Ok(tree) = Syntax::parse(source.trim_start_matches('\u{feff}')) else {
            return false;
        };
        let mut roots = BTreeSet::new();
        let mut kinds = BTreeMap::new();
        for field in fields
            .iter()
            .filter(|f| matches!(f.kind.as_str(), "Dialog" | "Control"))
        {
            roots.insert(field.path.split(['[', '.']).next().unwrap());
            kinds.insert(
                super::registry::layout::declaration(&field.path),
                field.kind == "Control",
            );
        }
        let words = tree.items.iter().map(|t| t.text).collect::<Vec<_>>();
        let path = |i: usize| -> Option<(String, usize)> {
            let mut p = words.get(i)?.to_string();
            let mut j = i + 1;
            loop {
                match words.get(j)? {
                    &"[" => {
                        p += "[]";
                        j = tree.closing_token(j)? + 1;
                    }
                    &"." => {
                        p.push('.');
                        p += words.get(j + 1)?;
                        j += 2;
                    }
                    _ => return Some((p, j)),
                }
            }
        };
        let mut producers = BTreeSet::new();
        let mut aliases = vec![];
        for (i, &word) in words.iter().enumerate() {
            if !roots.contains(word) {
                continue;
            }
            let Some((p, j)) = path(i) else { continue };
            let Some(&ctrl) = kinds.get(&p) else { continue };
            if matches!(words[j], "++" | "--" | "+=" | "-=" | "*=" | "/=") {
                return false;
            }
            if words[j] != "=" {
                continue;
            }
            let (last, invalid) = if ctrl {
                ("DialogControlLastCreated", "c_invalidDialogControlId")
            } else {
                ("DialogLastCreated", "c_invalidDialogId")
            };
            if matches!(&words[j+1..],[id,";",..] if *id==invalid||*id=="0") {
                continue;
            }
            if words[j + 1..].starts_with(&[last, "(", ")", ";"]) {
                producers.insert(p);
                continue;
            }
            let Some((from, end)) = path(j + 1) else {
                return false;
            };
            if words[end] != ";" || kinds.get(&from) != Some(&ctrl) {
                return false;
            }
            aliases.push((p, from));
        }
        loop {
            let n = producers.len();
            for (p, from) in &aliases {
                if producers.contains(from) {
                    producers.insert(p.clone());
                }
            }
            if producers.len() == n {
                break;
            }
        }
        !producers.is_empty() && aliases.iter().all(|(_, key)| producers.contains(key))
    }

    fn lower(&mut self, code: &str, worker: bool) -> Option<String> {
        let src = code.trim_start_matches('\u{feff}');
        let tree = Syntax::parse(src).ok()?;
        let mut edits = vec![];
        if worker {
            self.frame_cells = frame_edits(&tree, &mut edits)?;
        }
        for c in tree.calls("") {
            let name = native(c.name);
            let args = c.spans.len();
            let at = c.start;
            let rename = |s: &str| (at, tree.items[c.index].end, s.to_string());
            let wrapper = match name {
                "DialogCreate" if args == 6 => {
                    self.windows += 1;
                    "UMSJ_Window"
                }
                "DialogControlHookupStandard" | "DialogControlHookup" => {
                    let root = name == "DialogControlHookupStandard";
                    let base = usize::from(!root);
                    let k = single(&tree, &c, base)?;
                    let path = single(&tree, &c, base + 1)?;
                    if args != base + 2
                        || !path.starts_with('"')
                        || path.len() < 3
                        || (root && k != "c_triggerControlTypePanel")
                        || (!root && k != "c_triggerControlTypeButton")
                    {
                        return None;
                    }
                    self.xml += 1;
                    self.recipes
                        .insert((if root { 3 } else { 4 }, k.into(), path.into()));
                    edits.push(rename(if root { "UMSJ_Standard" } else { "UMSJ_Attach" }));
                    continue;
                }
                "DialogControlCreate" if args == 2 => {
                    let k = single(&tree, &c, 1)?;
                    if !kind(k) {
                        return None;
                    }
                    self.recipes.insert((2, k.into(), "\"\"".into()));
                    self.children += 1;
                    "UMSJ_Child"
                }
                s if s.starts_with("libNtve_gf_CreateDialogItem") => {
                    let suffix = s.strip_prefix("libNtve_gf_CreateDialogItem")?;
                    if !matches!(
                        (suffix, args),
                        ("Label", 10) | ("Image", 12) | ("Button", 9) | ("CheckBox", 8)
                    ) {
                        return None;
                    }
                    self.recipes.insert((
                        2,
                        format!("c_triggerControlType{suffix}"),
                        "\"\"".into(),
                    ));
                    self.children += 1;
                    "UMSJ_Child"
                }
                "DialogControlDestroy" | "DialogDestroy" if args == 1 => {
                    self.resets += 1;
                    edits.push(rename(if name == "DialogDestroy" {
                        "UMSJ_Remove"
                    } else {
                        "UMSJ_Drop"
                    }));
                    continue;
                }
                "DialogDestroyAll" if args == 0 => {
                    self.resets += 1;
                    edits.push(rename("UMSJ_Clear"));
                    continue;
                }
                "TriggerAddEventDialogControl"
                    if single(&tree, &c, 2) != Some("c_invalidDialogControlId") =>
                {
                    return None
                }
                s if s.starts_with("DialogControlCreate")
                    || s.starts_with("DialogCreate")
                    || s.starts_with("DialogControlDestroy")
                    || s.starts_with("DialogDestroy")
                    || s.starts_with("DialogControlHookup")
                    || s.starts_with("UMSJ_") =>
                {
                    return None
                }
                _ => continue,
            };
            // Keep nested expressions intact and do not read LastCreated on
            // failure. The native and observed NativeLib constructors return int.
            edits.push((at, at, format!("{wrapper}(")));
            edits.push((c.end, c.end, ")".into()));
        }
        let mut result = String::from(&code[..code.len() - src.len()]);
        result.push_str(&patch(src, edits).ok()?);
        Some(result)
    }

    pub fn plan(code: &mut String, frames: &mut String, fields: &[Field]) -> Option<Self> {
        let mut graph = Self::default();
        let rewritten = graph.lower(code, false)?;
        let workers = graph.lower(frames, true)?;
        if graph.xml == 0 && (graph.windows == 0 || graph.children == 0) {
            return None;
        }
        if graph.windows == 0 && fields.iter().any(|f| f.kind == "Dialog") {
            return None;
        }
        if graph.recipes.iter().any(|(m, _, _)| *m == 4)
            && !graph.recipes.iter().any(|(m, _, _)| *m == 3)
        {
            return None;
        }
        *code = rewritten;
        *frames = workers;
        Some(graph)
    }
    pub fn rule(&self) -> String {
        let mut code = String::from("bool UMSJ_Recipe(int mode,int kind,string path) {\n");
        for (m, k, p) in &self.recipes {
            code.push_str(&format!(
                "    if (mode=={m} && kind=={k} && path=={p}) {{ return true; }}\n"
            ));
        }
        code + "    return false;\n}"
    }
    pub fn receipt(&self) -> String {
        format!(
            "WidgetGraph\t{}\t{}\t{}\t{}\t{}",
            self.windows, self.children, self.xml, self.resets, self.frame_cells
        )
    }
    pub fn step(&self, row: &Row, index: bool) -> Result<Output, String> {
        let mut out = Output::default();
        let field = &row.field;
        let ctrl = row.kind == "Control";
        match row.phase {
            Phase::Refresh => {
                if ctrl {
                    // UMSW_Track handles wait-bound clicks. Do not query
                    // retired IDs or add anonymous art to the mod registry.
                    out.code = format!(
                        "if (UMSJ_Live({field},true)>0) {{ UMS_RegisterControl(k,{field});"
                    );
                    if index {
                        out.code += &format!(" UMSW_Track(k,{field});");
                    }
                    out.code += r#" } else if (DataTableValueExists(true,"UMS.key."+k)) { UMS_RegisterControl(k,0); }"#;
                } else {
                    out.code = format!("UMSJ_RefreshWindow(k,{field});");
                }
            }
            Phase::Save => {
                out.code = format!("if (!UMSJ_SaveRef(k,{field},{ctrl})) {{ return; }}");
                out.checks.extend(row.begin());
                out.checks.extend(row.finish(&format!(
                    "if (!UMSJ_CheckRef(k,{ctrl})) {{ return false; }}"
                ))?);
                out.readback.extend(row.begin());
                out.readback.extend(row.finish(&format!(
                    "if (!UMSJ_VerifyRef(k,{field},{ctrl})) {{ return false; }}"
                ))?);
                out.report.push(format!(
                    "WidgetRef\t{}\t{}\t{}",
                    row.kind, row.path, row.key
                ));
                out.report.push(format!("Supported\t{}\t{}\tOrdered UI allocation, checked owner, shared references and seat payload.",row.kind,row.path));
            }
            Phase::Prepare => out.code = format!("{field}=UMSJ_Resolve(k);"),
            Phase::Restore => (),
        }
        Ok(out)
    }
}
// Worker integer arrays are shared across callback types. Project only
// the stores and loads in the worker which proved the local's domain.
fn frame_edits(tree: &Syntax, edits: &mut Vec<Edit>) -> Option<usize> {
    let ts = &tree.items;
    let w = ts.iter().map(|t| t.text).collect::<Vec<_>>();
    let mut count = 0;
    for run in tree
        .calls("UMSW_Run")
        .filter(|c| w.get(c.after) == Some(&"{"))
    {
        let start = run.after + 1;
        let end = tree.closing_token(run.after)?;
        let mut locals = BTreeMap::new();
        let mut assignments = Vec::new();
        for j in start..end {
            if w[j] != "=" || j < 2 {
                continue;
            }
            let left = if w[j - 1] == "]" {
                tree.closes[j - 1].checked_sub(1)?
            } else {
                j - 1
            };
            if left == 0 || !matches!(w[left - 1], ";" | "{" | "}") {
                continue;
            }
            let root = w[left];
            let rhs = *w.get(j + 1)?;
            let typed = match rhs {
                "DialogControlLastCreated" | "c_invalidDialogControlId" => Some(true),
                "DialogLastCreated" | "c_invalidDialogId" => Some(false),
                _ => None,
            };
            if let Some(ctrl) = typed {
                if locals.insert(root, ctrl).is_some_and(|x| x != ctrl) {
                    return None;
                }
            }
            assignments.push((left, j));
        }
        let mut loads = BTreeMap::new();
        let mut stores = BTreeMap::new();
        let cell = |i: usize| {
            w[i].starts_with("uwDataint") && w.get(i + 1..i + 4) == Some(&["[", "uwSlot", "]"])
        };
        for &(left, j) in &assignments {
            let rhs = j + 1;
            if let Some(&ctrl) = locals.get(w[left]) {
                if cell(rhs) && w.get(rhs + 4) == Some(&";") {
                    let local = w[left..j].join("");
                    if loads.insert(w[rhs], local).is_some() {
                        return None;
                    }
                    edits.push((ts[rhs].start, ts[rhs].start, "UMSJ_Resume(".into()));
                    edits.push((ts[rhs + 3].end, ts[rhs + 3].end, format!(",{ctrl})")));
                } else if !matches!(
                    w[rhs],
                    "DialogLastCreated"
                        | "DialogControlLastCreated"
                        | "c_invalidDialogControlId"
                        | "c_invalidDialogId"
                ) && assignments
                    .iter()
                    .any(|&(a, b)| cell(a) && w[b + 1] == w[left])
                {
                    return None;
                }
            }
            if !cell(left) {
                continue;
            }
            let Some(&ctrl) = locals.get(w[rhs]) else {
                continue;
            };
            let last = if w[rhs + 1] == "[" {
                tree.closing_token(rhs + 1)?
            } else {
                rhs
            };
            if w.get(last + 1) != Some(&";") {
                return None;
            }
            let local = w[rhs..=last].join("");
            if stores
                .insert(w[left], local.clone())
                .is_some_and(|p| p != local)
            {
                return None;
            }
            edits.push((ts[rhs].start, ts[rhs].start, "UMSJ_Park(".into()));
            edits.push((ts[last].end, ts[last].end, format!(",{ctrl})")));
        }
        if stores != loads {
            return None;
        }
        count += loads.len();
    }
    Some(count)
}

pub fn verify(words: Words, rows: &[String]) -> Result<(), String> {
    let Some(header) = rows.iter().find(|r| r.starts_with("WidgetGraph\t")) else {
        return Ok(());
    };
    let bad = || "Incomplete widget graph".to_string();
    let counts = header
        .split('\t')
        .skip(1)
        .map(|s| s.parse::<usize>().map_err(|_| bad()))
        .collect::<Result<Vec<_>, _>>()?;
    let [windows, children, xml, resets, cells] = counts[..] else {
        return Err(bad());
    };
    let once = |code: &str| -> Result<(), String> {
        if positions(words, &tokens(code)?).count() != 1 {
            return Err(format!(
                "Missing or duplicate UI proof {}",
                code.chars().take(80).collect::<String>()
            ));
        }
        Ok(())
    };
    let wrapped = crate::presentation::rewrite(JOURNAL, crate::presentation::Pass::Table)?;
    if wrapped != JOURNAL && positions(words, &tokens(&wrapped)?).count() > 0 {
        once(&wrapped)?;
    } else {
        once(JOURNAL)?;
    }
    for s in [
        "if (!UMSJ_Capture()) { return false; }",
        "if (!UMSJ_Check()) { return false; }",
        "UMSX_Bind(17,TriggerCreate(\"UMSJ_Rebuild\"));",
        "UMSJ_Apply();",
        "if (!UMSJ_Verify()) { return false; }",
    ] {
        once(s)?;
    }
    let count = |name: &str| {
        words
            .windows(2)
            .filter(|s| s[0] == name && s[1] == "(")
            .count()
    };
    // Subtract definitions, forward declarations and internal replay calls.
    for (items, total) in [
        (&["UMSJ_Window"][..], windows),
        (&["UMSJ_Child"][..], children),
        (&["UMSJ_Standard", "UMSJ_Attach"][..], xml),
        (&["UMSJ_Remove", "UMSJ_Clear", "UMSJ_Drop"][..], resets),
        (&["UMSJ_Resume"][..], cells),
    ] {
        let expected = items
            .iter()
            .map(|name| {
                tokens(JOURNAL)
                    .unwrap()
                    .windows(2)
                    .filter(|s| s[0] == *name && s[1] == "(")
                    .count()
                    + 1
            })
            .sum::<usize>();
        if items.iter().map(|name| count(name)).sum::<usize>() != expected + total {
            return Err(format!("Incorrect widget observer count for {}", items[0]));
        }
    }
    let mut seen = BTreeSet::new();
    for row in rows.iter().filter_map(|s| s.strip_prefix("WidgetRef\t")) {
        let [kind, path, key] = row.split('\t').collect::<Vec<_>>()[..] else {
            return Err(bad());
        };
        let ctrl = kind == "Control";
        if (!ctrl && kind != "Dialog")
            || !seen.insert(path)
            || crate::keys::binding_key(path, kind) != key
            || !words.contains(&format!("\"{key}\"").as_str())
        {
            return Err(bad());
        }
        once(&format!("UMSJ_SaveRef(k,{path},{ctrl})"))?;
        once(&format!("{path}=UMSJ_Resolve(k);"))?;
        once(&format!("UMSJ_VerifyRef(k,{path},{ctrl})"))?;
    }
    if seen.is_empty() || count("UMSJ_CheckRef") != seen.len() + 1 {
        return Err(bad());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::Plan;

    const SRC: &str = r#"void Make(){
        DialogCreate(W(),60,1,1,0,true);
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
        TriggerAddEventDialogControl(cb,1,c_invalidDialogControlId,1);
    }"#;
    const WORKER: &str = r#"bool UMSW_Run27(){
        int[2] localIds;
        localIds[0]=uwDataint6[uwSlot];
        localIds[1]=uwDataint7[uwSlot];
        localIds[init_i]=c_invalidDialogControlId;
        localIds[0]=DialogControlLastCreated();
        uwDataint6[uwSlot]=localIds[0];
        uwDataint7[uwSlot]=localIds[1];
        return true;
    }
    bool UMSW_Run28(){ int number; number=uwDataint6[uwSlot]; uwDataint6[uwSlot]=number; return true; }"#;
    #[test]
    fn only_observed_workers_rebind_shared_frame_integer_cells() {
        let mut code = SRC.to_owned();
        let mut frames = WORKER.to_owned();
        let g = Graph::plan(&mut code, &mut frames, &[]).unwrap();
        assert_eq!(g.frame_cells, 2);
        assert!(frames.contains("UMSJ_Resume(uwDataint6[uwSlot],true)"));
        assert!(frames.contains("UMSJ_Park(localIds[1],true)"));
        assert!(frames.contains("number=uwDataint6[uwSlot]; uwDataint6[uwSlot]=number;"));
        assert!(code.contains("UMSJ_Window(DialogCreate(W(),60,1,1,0,true))"));
        assert_eq!(code.matches("W()").count(), 1);
    }
    #[test]
    fn ambiguous_bindings_keep_the_original_code() {
        for (mut code, mut frames) in [
            (
                SRC.replace("c_invalidDialogControlId", "widget"),
                String::new(),
            ),
            (
                SRC.replace("c_triggerControlTypeButton", "variable"),
                String::new(),
            ),
            (
                SRC.replace("DialogControlCreate", "DialogControlCreateInPanel"),
                String::new(),
            ),
            (
                SRC.to_string(),
                WORKER.replace(
                    "localIds[0]=DialogControlLastCreated();",
                    "localIds[0]=ReadNumber();",
                ),
            ),
            (
                SRC.to_string(),
                WORKER.replace(
                    "uwDataint7[uwSlot]=localIds[1]",
                    "uwDataint7[uwSlot]=localIds[0]",
                ),
            ),
            (
                SRC.replace(
                    "DialogCreate(",
                    "DialogControlHookupStandard(c_triggerControlTypePanel,path);DialogCreate(",
                ),
                String::new(),
            ),
        ] {
            let original = (code.clone(), frames.clone());
            assert!(Graph::plan(&mut code, &mut frames, &[]).is_none());
            assert_eq!(original, (code, frames));
        }
    }
    #[test]
    fn linked_graph_requires_exact_aliases_and_all_phases() {
        let mut source = SRC.to_string();
        let mut frames = WORKER.to_string();
        let graph = Graph::plan(&mut source, &mut frames, &[]).unwrap();
        let mut report = vec![graph.receipt()];
        let mut code = format!(
            r#"{FORWARD} {source} {frames} {} {JOURNAL}
        void Test(){{
        if (!UMSJ_Capture()) {{ return false; }}
        if (!UMSJ_Check()) {{ return false; }}
        UMSX_Bind(17,TriggerCreate("UMSJ_Rebuild"));
        UMSJ_Apply();
        if (!UMSJ_Verify()) {{ return false; }}
        "#,
            graph.rule()
        );
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        for phase in [Phase::Save, Phase::Prepare, Phase::Refresh] {
            let row = plan
                .row(
                    "records[i0].items[i1]",
                    "Control",
                    vec![("i0".into(), "2".into()), ("i1".into(), "3".into())],
                    phase,
                )
                .unwrap();
            let out = graph.step(&row, true).unwrap();
            code += &out.code;
            code += &out.checks.join("\n");
            code += &out.readback.join("\n");
            report.extend(out.report);
        }
        code += "}";
        let check = |s: &str| verify(&tokens(s).unwrap(), &report);
        check(&code).unwrap();
        for bad in [
            code.replace("UMSJ_Apply();", ""),
            code.replace("=UMSJ_Resolve(k)", "=3"),
            code.replace(
                "UMSJ_Child(DialogControlCreate",
                "Other(DialogControlCreate",
            ),
            code.replace("UMSJ_SaveRef(k,records", "UMSJ_SaveRef(k,other"),
            code.replace("UMSJ_Resume(uwDataint6", "Other(uwDataint6"),
        ] {
            assert!(check(&bad).is_err());
        }
    }
}
