//! Projected arrays with literal, independently replaced pages. A worker
//! creates a prefix. A second worker may append a suffix across waits.
use super::super::variants::call_end;
use super::*;
use crate::keys::binding_key;

mod labels;
mod source;
pub use labels::RUNTIME as LABELS;
const OBSERVE: &str = galaxy!("PagePublish106");
pub const RUNTIME: &str = galaxy!("PageSurface106");
const TAG: &str = "Page106";

type Roles = BTreeMap<String, char>;
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    prefix: usize,
    items: Vec<(String, char)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pages {
    pub window: String,
    width: usize,
    rows: BTreeMap<usize, Row>,
    // P = graph-owned button, A = exclusive array, S = shared array
    // partitioned by literal index, F = scalar borrowed by another window.
    roles: Roles,
    alternates: BTreeMap<String, String>,
}

impl Pages {
    fn key(&self) -> String {
        binding_key(&self.window, "Dialog")
    }
    fn page(&self, i: usize) -> String {
        self.window.replace("[i0]", &format!("[{i}]"))
    }
    pub fn note(&self) -> String {
        let mut note = format!(
            "{TAG}\tDialog\t{}\t{}\t{}\t{}",
            self.window,
            self.width,
            serde_json::to_string(&self.roles).unwrap(),
            serde_json::to_string(
                &self
                    .rows
                    .iter()
                    .map(|(i, r)| (*i, r.prefix, &r.items))
                    .collect::<Vec<_>>()
            )
            .unwrap()
        );
        if self.has_labels() {
            note.push('\t');
            note += &serde_json::to_string(&self.alternates).unwrap();
        }
        note
    }
    pub fn manages(&self, path: &str) -> bool {
        matches!(self.roles.get(path), Some('A' | 'F'))
    }
    pub fn foreign(&self, path: &str) -> bool {
        self.roles.get(path) == Some(&'F')
    }
    fn fields(&self, role: char) -> impl Iterator<Item = &str> {
        self.roles
            .iter()
            .filter(move |(_, r)| **r == role)
            .map(|(n, _)| n.as_str())
    }
    fn before(&self) -> String {
        let mut code = format!(
            "void UMSW106_Switch{}(int index,int id) {{\n    UMSW106_Previous(id);\n",
            self.key()
        );
        for (i, row) in &self.rows {
            if row.prefix == row.items.len() {
                continue;
            }
            code += &format!("    if (index=={i}) {{\n");
            for (f, _) in &row.items[row.prefix..] {
                code += &format!("        {f}=UMSW106_Detach(id,{f});\n");
            }
            code += "    }\n";
        }
        code + "}"
    }
    pub fn helper(&self) -> String {
        let mut code=format!("bool UMSF106_Page{}(string key,int index,int id,int phase) {{\n    string shape=UMSF77_Shape(key,id,phase);\n",self.key());
        for (i, row) in &self.rows {
            let recipe = row.items.iter().map(|v| v.1).collect::<String>();
            code+=&format!("    if (index=={i}) {{\n        if (phase!=3 && !UMSF106_Layout(key,id,shape,\"{recipe}\",{},phase)) {{ return false; }}\n",row.prefix);
            for (site, (field, _)) in row.items.iter().enumerate() {
                // The scalar is rebound after both windows have been prepared.
                // UMSF106_Layout still validates its physical page control.
                if self.dual(field) {
                    continue;
                }
                let role = self.roles[&indexed_path(field)];
                let shared = role == 'F';
                if role == 'P' {
                    let k = binding_key(field, "Control");
                    code+=&format!("        if (phase==1 && ((StringLength(shape)>{site} && shape!=\"-\")!=(UMS_LoadInt(\"{k}Raw48\")==c_triggerControlTypeButton+2))) {{ return UMSF75_Error(key,phase,\"page button\"); }}\n");
                }
                let guard = if shared {
                    format!(" && StringLength(shape)>{site} && shape!=\"-\"")
                } else {
                    String::new()
                };
                code +=
                    &format!("        if (phase==3{guard}) {{ {field}=UMSF106_Cell(id,{site});");
                if role == 'P' {
                    let k = binding_key(field, "Control");
                    code += &format!(" UMS_RegisterControl(\"{k}\",{field});");
                }
                if shared {
                    let k = binding_key(field, "Control");
                    code+=&format!(" }} else if (phase==3 && UMS_LoadInt(\"{k}Existing\")==1) {{ {field}=c_invalidDialogControlId;");
                }
                code+=&format!(" }}\n        if ((phase==0 || phase==2) && !UMSF106_Link(key,id,{site},{field},{shared},phase)) {{ return false; }}\n");
            }
            code += "        return true;\n    }\n";
        }
        code+"    if (phase==3) { return id<=0; }\n    return UMSF106_Layout(key,id,shape,\"\",1,phase);\n}"
    }
    pub fn call(&self, phase: u8) -> String {
        let id = &self.window;
        let key = self.key();
        let value = if phase == 1 { "0" } else { id };
        let fail = if matches!(phase, 1 | 2) {
            "return false;"
        } else {
            "return;"
        };
        let mut code=match phase {
            0=>format!("UMS_SaveBool(k+\"Live\",{id}>0); "),
            3=>format!("{id}=UMSF106_Replace(k,{id}); if (DataTableGetString(true,\"UMS.VerifyError\")!=\"\") {{ return; }} "),
            _=>String::new()
        };
        code += &format!("if (!UMSF106_Page{key}(k,i0,{value},{phase})) {{ {fail} }}");
        code
    }
    fn location(&self, path: &str) -> (usize, usize) {
        self.rows
            .iter()
            .find_map(|(i, r)| r.items.iter().position(|(f, _)| f == path).map(|n| (*i, n)))
            .expect("verified page member")
    }
    // A scalar can also hold the last label of another window. Keep its
    // session witness if the second factory could not be proved.
    pub fn outside(&self, path: &str, phase: u8) -> String {
        let (page, site) = self.location(path);
        let parent = self.page(page);
        let key = self.key();
        let current = format!("UMSF106_Cell({parent},{site})");
        let outside = if phase == 0 {
            format!("{current}<=0")
        } else {
            format!("StringLength(UMS_LoadString(\"{key}_{page}shape77\"))<={site}")
        };
        let actual = if phase == 0 {
            path.to_owned()
        } else {
            format!("UMSF106_Outside({path},{current})")
        };
        let fail = if phase == 1 {
            "return false;"
        } else {
            "return;"
        };
        let mut code = format!(
            "if ({outside}) {{ if (!UMSF50_Existing(k,{actual},true,{phase})) {{ {fail} }}"
        );
        if phase != 1 {
            code += &format!(
                " if ({actual}>0) {{ UMSX_Control(k,{path},{}); }}",
                phase == 0
            );
        }
        if phase == 2 {
            code += &format!(" else {{ {path}=c_invalidDialogControlId; }}");
        }
        code + " }"
    }
}

fn complete(pages: &Pages, windows: &mut [suspended::Window]) -> Result<(), String> {
    for f in pages.fields('S') {
        let w = windows
            .iter_mut()
            .find(|win| win.cells(f).is_some())
            .ok_or("Missing page column")?;
        w.completed.insert(f.to_owned());
    }
    Ok(())
}

fn edges(rows: &[String], path: &str) -> BTreeMap<String, String> {
    rows.iter()
        .filter_map(|s| {
            let mut cols = s.strip_prefix("WindowEdge49\tControl\t")?.split('\t');
            let child = cols.next()?;
            if cols.next()? != path {
                return None;
            }
            Some((child.into(), cols.next()?.into()))
        })
        .collect()
}

fn special(s: &str) -> bool {
    s.starts_with("UMSW106_")
        || s.starts_with("UMSF106_")
        || s.starts_with("UMSW107_")
        || s.starts_with("UMSF107_")
}

pub fn install(
    frames: &mut String,
    source: &str,
    owners: &BTreeMap<String, usize>,
    builders: &BTreeSet<String>,
    notes: &[String],
    sizes: &BTreeMap<String, usize>,
    windows: &mut [suspended::Window],
) -> Result<Vec<Pages>, String> {
    if owners.is_empty() || windows.is_empty() {
        return Ok(vec![]);
    }
    let raw = tokens(source.trim_start_matches('\u{feff}'))?;
    if raw.iter().any(|t| special(t)) {
        return Ok(vec![]);
    }
    let original = Program::parse(&raw)?;
    let mut candidates = vec![];
    for (name, &width) in owners {
        let buttons = edges(notes, name);
        if buttons.is_empty() {
            continue;
        }
        if let Some((mut pages, mut marks)) =
            source::inspect(&original, name, width, true, windows, &buttons, Some(sizes))
        {
            pages.labels(&original, builders, false, &mut marks);
            candidates.push((pages, buttons));
        }
    }
    if candidates.is_empty() {
        return Ok(vec![]);
    }
    let syntax = Syntax::parse(frames)?;
    let w = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let p = Program::parse(&w)?;
    let mut edits = vec![];
    let mut helpers = OBSERVE.to_owned();
    let mut used = BTreeSet::new();
    let mut result = vec![];
    for (pages, buttons) in candidates {
        let Some((mut proof, mut marks)) = source::inspect(
            &p,
            &pages.window,
            pages.width,
            false,
            windows,
            &buttons,
            Some(sizes),
        ) else {
            continue;
        };
        proof.labels(&p, builders, false, &mut marks);
        if pages != proof || pages.roles.keys().any(|path| used.contains(path)) {
            continue;
        }
        complete(&pages, windows)?;
        used.extend(pages.roles.keys().cloned());
        helpers += "\n";
        helpers += &pages.before();
        edits.extend(
            marks
                .into_iter()
                .map(|(i, code)| (i, i, format!("\n        {code}\n        "))),
        );
        result.push(pages);
    }
    if !result.is_empty() {
        if result.iter().any(Pages::has_labels) {
            helpers.push('\n');
            helpers += labels::FORWARD;
        }
        *frames = extend_workers(frames, &syntax, edits, &helpers, true, true)?;
    }
    Ok(result)
}

pub(super) fn verify(
    w: Words,
    rows: &[String],
    windows: &mut [suspended::Window],
) -> Result<(), String> {
    let entries = rows
        .iter()
        .filter(|l| l.split('\t').next() == Some(TAG))
        .collect::<Vec<_>>();
    if entries.is_empty() {
        return if w.iter().any(|s| special(s)) {
            Err("Missing projected page receipt".into())
        } else {
            Ok(())
        };
    }
    if windows.is_empty() {
        return Err("Missing suspended owner for projected pages".into());
    }
    let pairs = delimiters(w)?;
    let mut clean = vec![];
    let mut markers = BTreeMap::new();
    let mut i = 0;
    while i < w.len() {
        if i > 0
            && w[i - 1] != "void"
            && (w[i] == "UMSW106_Add"
                || w[i].starts_with("UMSW106_Switch")
                || w[i] == "UMSW107_Publish" && w.get(i + 2).is_some_and(|s| s.starts_with('"')))
        {
            let end = pairs.get(i + 1).copied().unwrap_or_default() + 2;
            if end <= i + 3
                || w.get(end - 1) != Some(&";")
                || markers.insert(clean.len(), &w[i..end]).is_some()
            {
                return Err("Malformed page observation".into());
            }
            i = end;
        } else {
            clean.push(w[i]);
            i += 1;
        }
    }
    let p = Program::parse(&clean)?;
    let mut total = 0;
    let mut require = |code: &str| -> Result<(), String> {
        check::once(w, code)?;
        total += tokens(code)?.iter().filter(|s| special(s)).count();
        Ok(())
    };
    for code in [OBSERVE, RUNTIME] {
        require(code)?;
    }
    let mut labels_required = false;
    let mut used = BTreeSet::new();
    for entry in entries {
        let mut parts = entry.split('\t');
        let path = parts.nth(2).ok_or("Missing page array")?;
        let width = parts
            .next()
            .and_then(|n| n.parse().ok())
            .ok_or("Missing page bound")?;
        let (mut pages, mut marks) =
            source::inspect(&p, path, width, false, windows, &edges(rows, path), None)
                .ok_or_else(|| format!("Changed page publications {path}"))?;
        // The optional column declares which labels require a second
        // factory. Check both publications, the matching constructor and
        // keyed transfer operations before comparing the whole receipt.
        if let Some(data) = parts.nth(2) {
            let links: BTreeMap<String, String> =
                serde_json::from_str(data).map_err(|_| "Malformed alternate label bindings")?;
            let builders = links.into_values().collect();
            pages.labels(&p, &builders, true, &mut marks);
        }
        if pages.has_labels() && !labels_required {
            require(labels::FORWARD)?;
            require(LABELS)?;
            labels_required = true;
        }
        if pages.note() != *entry
            || pages.roles.keys().any(|n| used.contains(n))
            || !rows.contains(&format!("WindowSlots50\tDialog\t{path}\t{width}"))
            || !rows
                .iter()
                .any(|r| r.starts_with(&format!("Supported\tDialog\t{path}\tIndexed pages.")))
        {
            return Err(format!("Conflicting page layout {path}"));
        }
        used.extend(pages.roles.keys().cloned());
        complete(&pages, windows)?;
        for (at, op) in marks {
            if markers.remove(&at) != Some(tokens(&op)?.as_slice()) {
                return Err(format!("Changed page observation {path}"));
            }
        }
        require(&pages.before())?;
        require(&pages.helper())?;
        let key = pages.key();
        for phase in 0..4 {
            require(&format!(
                r#"k="{key}"+"_"+IntToString(i0);{}"#,
                pages.call(phase)
            ))?;
        }
        for f in pages.fields('F') {
            let k = binding_key(f, "Control");
            if pages.dual(f) {
                if !rows
                    .iter()
                    .any(|s| s.starts_with(&format!("Supported\tControl\t{f}\tShared label.")))
                {
                    return Err(format!("Missing shared label {f}"));
                }
                for phase in 0..4 {
                    require(&format!(r#"k="{k}";{}"#, pages.label_call(f, phase)))?;
                }
                continue;
            }
            for phase in 0..3 {
                require(&format!(r#"k="{k}";{}"#, pages.outside(f, phase)))?;
            }
        }
    }
    if !markers.is_empty() || total != clean.iter().filter(|s| special(s)).count() {
        return Err("Unexpected page operation".into());
    }
    Ok(())
}
