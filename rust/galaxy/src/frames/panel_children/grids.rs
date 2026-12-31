//! Indexed dialogs with multiple constructors, bounded rows and local helpers.
use super::*;
use std::collections::BTreeSet;
mod shapes;
pub type Cells = BTreeMap<String, (char, usize)>;
mod packed;
pub(super) use packed::verify;
pub const OBSERVE: &str = galaxy!("GridPublish77");
pub const GRID: &str = galaxy!("PanelGrid77");
const FORWARD:&str="void UMSW77_Open(int id);\nvoid UMSW77_Add(int id,int child,string kind);\nvoid UMSW77_Close(int id);\n";
const TAG: &str = "PanelGrid77";
#[derive(Clone, Debug)]
pub struct Grid {
    pub window: String,
    pub cells: Cells,
    shapes: BTreeMap<String, String>,
    listeners: BTreeSet<(String, String, usize)>,
    patterns: Vec<String>,
}
impl Grid {
    pub fn note(&self) -> String {
        let cells = self
            .cells
            .iter()
            .map(|(p, (k, n))| format!("{p}:{k}:{n}"))
            .collect::<Vec<_>>()
            .join(",");
        let shapes = self
            .shapes
            .iter()
            .map(|(k, v)| format!("{k}:{v}"))
            .collect::<Vec<_>>()
            .join(",");
        let clicks = self
            .listeners
            .iter()
            .map(|(t, c, i)| format!("{t}:{c}:{i}"))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{TAG}\tDialog\t{}\t{cells}\t{shapes}\t{clicks}\t{}",
            self.window,
            self.patterns.join(";")
        )
    }
    fn name(&self) -> String {
        format!(
            "UMSF77_Layout{}",
            crate::keys::binding_key(&self.window, "Dialog")
        )
    }
    pub fn table(&self) -> String {
        let mut code = format!("string {}(string shape) {{\n", self.name());
        for (k, v) in &self.shapes {
            code.push_str(&format!("    if (shape==\"{k}\") {{ return \"{v}\"; }}\n"));
        }
        code.push_str("    return \"\";\n}");
        code
    }
    fn fields(&self) -> impl Iterator<Item = String> + '_ {
        self.cells.iter().flat_map(|(name, (_, n))| {
            (0..*n).map(move |i| name.replace("[i1]", &format!("[{i}]")))
        })
    }
    pub fn capture(&self, phase: u8) -> String {
        let w = if phase == 1 {
            "0"
        } else {
            self.window.as_str()
        };
        let exit = if phase == 0 {
            "return;"
        } else {
            "return false;"
        };
        let shape = format!("UMSF77_Shape(k,{w},{phase})");
        let mut code = format!(
            "if (!UMSF77_Grid(k,{w},{shape},{}({shape}),{phase})) {{ {exit} }}",
            self.name()
        );
        if phase != 1 {
            for (i, b) in self.fields().enumerate() {
                code.push_str(&format!(
                    r#" if (!UMSF77_Link(k,{w},{}({shape}),{i},{b},{phase})) {{ {exit} }}"#,
                    self.name()
                ));
            }
        }
        code
    }
    pub fn restore(&self) -> String {
        let w = &self.window;
        let mut code = format!(
            r#"{w}=UMSF77_Replace(k,{w}); if (DataTableGetString(true,"UMS.VerifyError")!="") {{ return; }}"#
        );
        for (i, b) in self.fields().enumerate() {
            code.push_str(&format!(
                r#" {b}=UMSF77_Cell({w},UMS_LoadString(k+"cells77"),{i});"#
            ));
        }
        code
    }
}

// Stage all edits together. Helpers shared with another screen only record
// a control while the parent is inside its own Open/Close interval.
pub fn install(
    map: &mut String,
    frames: &mut String,
    source: &str,
    owners: &BTreeMap<String, Cells>,
    shared: bool,
) -> Result<BTreeMap<String, Grid>, String> {
    let mut result = BTreeMap::new();
    if owners.is_empty() {
        return Ok(result);
    }
    let raw = tokens(source.trim_start_matches('\u{feff}'))?;
    if raw.iter().any(|t| {
        t.starts_with("UMSW77_")
            || t.starts_with("UMSF77_")
            || matches!(*t, "DialogDestroyAll" | "DialogControlDestroyAll")
    }) {
        return Ok(result);
    }
    let original = Program::parse(&raw)?;
    let code = format!("{map}\n{frames}");
    let syntax = Syntax::parse(&code)?;
    let w = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let generated = Program::parse(&w)?;
    let mut left = vec![];
    let mut right = vec![];
    let split = map.chars().count();
    let mut positions = BTreeSet::new();
    for (window, cells) in owners {
        let width: usize = cells.values().map(|(_, n)| *n).sum();
        if width == 0 || width > 48 || cells.values().filter(|(k, _)| *k == 'B').count() != 1 {
            continue;
        }
        let Some(mut proof) = shapes::analyze(&original, window, cells, true) else {
            continue;
        };
        let Some(live) = shapes::analyze(&generated, window, cells, false) else {
            continue;
        };
        if proof.patterns != live.patterns || live.edits.iter().any(|(i, _)| positions.contains(i))
        {
            continue;
        }
        proof.shapes.insert("-".into(), "-".repeat(width));
        let g = Grid {
            window: window.clone(),
            cells: cells.clone(),
            shapes: proof.shapes,
            listeners: proof.listeners,
            patterns: proof.patterns,
        };
        for (i, text) in live.edits {
            positions.insert(i);
            let at = syntax.items[i].end;
            let line = format!("\n        {text}");
            if at <= split {
                left.push((at, at, line));
            } else {
                let pos = at - split - 1;
                right.push((pos, pos, line));
            }
        }
        for path in cells.keys().chain(std::iter::once(window)) {
            if result.insert(path.clone(), g.clone()).is_some() {
                return Err("Overlapping grid owners".into());
            }
        }
    }
    if !result.is_empty() {
        *map = format!("{FORWARD}{}", patch(map, left)?);
        *frames = format!(
            "{}\n{OBSERVE}\n{}",
            if shared { "" } else { PUBLISH },
            patch(frames, right)?
        );
    }
    Ok(result)
}
