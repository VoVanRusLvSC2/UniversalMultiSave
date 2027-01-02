//! Indexed dialogs with multiple constructors, bounded rows and local helpers.
use super::*;
use std::collections::BTreeSet;
pub mod boards;
mod cursor;
pub mod delayed;
mod factory;
mod indexed;
mod layers;
mod menus;
pub mod pages;
pub use layers::history;
pub mod portrait;
mod sections;
pub mod sequence;
mod shapes;
pub mod suspended;
pub use shapes::event_seat;
pub type Cells = BTreeMap<String, (char, usize)>;
mod packed;
pub(super) use packed::verify;
pub const OBSERVE: &str = galaxy!("GridPublish77");
pub const GRID: &str = galaxy!("PanelGrid77");
// With a shared publisher, the grid observer can precede the definition
// of Panel. Galaxy needs its return type at the first key expression.
const FORWARD: &str = concat!(
    "void UMSW77_Open(int id);\n",
    "void UMSW77_Add(int id,int child,string kind);\n",
    "void UMSW77_Close(int id);\n",
    "string UMSW75_Panel(int id);\n",
);
const TAG: &str = "PanelGrid77";

type WorkerEdit = (usize, usize, String);

// A hidden instance remains accessible to delayed setters. A real destroy
// would invalidate the handle and all of the layer's child references.
fn retained(w: Words, owner: &str, raw: bool, packed: bool) -> Option<usize> {
    let destroy = ["DialogDestroy", "(", owner, ")", ";"];
    if raw {
        return Some(positions(w, &destroy).count());
    }
    if positions(w, &destroy).next().is_some() {
        return None;
    }
    let n = positions(w, &["UMSL47_HideDialog", "(", owner, ")", ";"]).count();
    if packed && n > 0 {
        check::once(w, galaxy!("RetainDialog")).ok()?;
    }
    Some(n)
}

// A suspended local and a portrait barrier both extend the same worker
// module. Install the grid publisher only for the first such extension.
fn extend_workers(
    frames: &str,
    syntax: &Syntax<'_>,
    edits: Vec<WorkerEdit>,
    helpers: &str,
    shared: bool,
    grid: bool,
) -> Result<String, String> {
    let insert = syntax
        .items
        .windows(3)
        .find(|s| s[0].text == "bool" && s[1].text.starts_with("UMSW_Run") && s[2].text == "(")
        .ok_or("Missing worker declaration")?[0]
        .start;
    let mut spans = vec![(insert, insert, format!("\n{helpers}\n"))];
    spans.extend(edits.into_iter().map(|(i, j, text)| {
        let start = syntax.items[i].start;
        (
            start,
            if j == i {
                start
            } else {
                syntax.items[j - 1].end
            },
            text,
        )
    }));
    let body = patch(frames, spans)?;
    if grid {
        return Ok(body);
    }
    Ok(format!(
        "{FORWARD}\n{}\n{OBSERVE}\n{body}",
        if shared { "" } else { PUBLISH }
    ))
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Choice {
    pairs: usize,
    first: usize,
    end: usize,
}
#[derive(Clone, Debug)]
pub struct Grid {
    choice: Option<Choice>,
    pub window: String,
    pub cells: Cells,
    shapes: BTreeMap<String, String>,
    listeners: BTreeSet<(String, String, usize)>,
    patterns: Vec<String>,
}
impl Grid {
    pub fn peers(&self) -> impl Iterator<Item = &str> {
        self.patterns.iter().filter_map(|s| s.strip_prefix("peer:"))
    }
    fn menu(&self) -> bool {
        self.patterns
            .first()
            .is_some_and(|s| s.starts_with("menu:"))
    }
    pub fn layered(&self) -> bool {
        !self.window.contains('[')
    }
    pub fn indexed(&self) -> bool {
        self.choice.is_some()
    }
    pub fn note(&self) -> String {
        let cells = self
            .cells
            .iter()
            .map(|(p, (k, n))| format!("{p}:{k}:{n}"))
            .collect::<Vec<_>>()
            .join(",");
        let shapes = if let Some(Choice { pairs, first, end }) = self.choice {
            format!("rows:{pairs}:{first}:{end}")
        } else {
            self.shapes
                .iter()
                .map(|(k, v)| format!("{k}:{v}"))
                .collect::<Vec<_>>()
                .join(",")
        };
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
        if self.menu() {
            code.push_str(
                "    if (shape==\"\" || shape==\"-\") { return \"\"; }\n    return \"+!\";\n}",
            );
            return code;
        }
        if let Some(Choice { pairs, first, end }) = self.choice {
            code.push_str(&format!("    if (shape==\"-\") {{ return \"-\"; }}\n    if (UMSF77_Choice(shape,{pairs},{first},{end})) {{ return \"+\"; }}\n"));
        }
        for (k, v) in &self.shapes {
            if self.cells.is_empty() && !self.layered() && k != "-" {
                code.push_str(&format!(
                    "    if (UMSF77_Artwork(shape,\"{k}\")) {{ return \"+\"; }}\n"
                ));
                continue;
            }
            code.push_str(&format!("    if (shape==\"{k}\") {{ return \"{v}\"; }}\n"));
        }
        code.push_str("    return \"\";\n}");
        code
    }
    fn fields(&self) -> impl Iterator<Item = String> + '_ {
        self.cells.iter().flat_map(move |(name, (_, n))| {
            (0..*n).map(move |i| {
                if self.indexed() {
                    name.replace("[i0].", "[i1].")
                        .replace("[i1][i2]", &format!("[i0][{i}]"))
                } else {
                    name.replace("[i1]", &format!("[{i}]"))
                }
            })
        })
    }
    pub fn capture(&self, phase: u8) -> String {
        if self.layered() {
            let exit = if phase == 0 {
                "return;"
            } else {
                "return false;"
            };
            return format!("if (!UMSF95_Layers({phase})) {{ {exit} }}");
        }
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
                if self.indexed() {
                    code.push_str(&format!(
                        " if (!UMSF77_ChoiceLink(k,{w},{i},{b},{phase})) {{ {exit} }}"
                    ));
                    continue;
                }
                code.push_str(&format!(
                    r#" if (!UMSF77_Link(k,{w},{}({shape}),{i},{b},{phase})) {{ {exit} }}"#,
                    self.name()
                ));
            }
        }
        code
    }
    pub fn restore(&self) -> String {
        if self.layered() {
            return "if (!UMSF95_Layers(3)) { return; }".into();
        }
        let w = &self.window;
        let mut code = format!(
            r#"{w}=UMSF77_Replace(k,{w}); if (DataTableGetString(true,"UMS.VerifyError")!="") {{ return; }}"#
        );
        for (i, b) in self.fields().enumerate() {
            if self.indexed() {
                code.push_str(&format!(" {b}=UMSF77_ChoiceCell({w},{i});"));
                continue;
            }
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
    mut owners: BTreeMap<String, Cells>,
    scalars: &BTreeMap<String, &'static str>,
    slots: &BTreeMap<String, usize>,
    companions: &BTreeMap<String, &'static str>,
    shared: bool,
) -> Result<BTreeMap<String, Grid>, String> {
    let mut result = BTreeMap::new();
    if owners.is_empty() && scalars.is_empty() {
        return Ok(result);
    }
    let raw = tokens(source.trim_start_matches('\u{feff}'))?;
    if raw.iter().any(|t| {
        cursor::reserved(t)
            || t.starts_with("UMSW77_")
            || t.starts_with("UMSW95_")
            || t.starts_with("UMSF95_")
            || t.starts_with("UMSF121_")
            || t.starts_with("UMSW90_")
            || t.starts_with("UMSF77_")
            || matches!(*t, "DialogDestroyAll" | "DialogControlDestroyAll")
    }) {
        return Ok(result);
    }
    let original = Program::parse(&raw)?;
    let mut draws = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for i in crate::packed::positions(&raw, &["=", "DialogLastCreated", "(", ")", ";"])
        .filter(|&i| i > 0)
    {
        let name = raw[i - 1];
        if scalars.get(name) != Some(&"Dialog") || draws.contains_key(name) {
            continue;
        }
        if seen.insert(name) {
            if !matches!(
                raw.get(i + 5).copied(),
                Some(
                    "DialogSetImageVisible"
                        | "DialogSetVisible"
                        | "libNtve_gf_CreateDialogItemLabel"
                )
            ) || raw.get(i + 7) != Some(&"DialogLastCreated")
            {
                continue;
            }
            if let Some(proof) = cursor::analyze(&original, name, true, false) {
                owners.insert(name.into(), Cells::new());
                draws.insert(name, proof);
            }
            continue;
        }
        if let Some((cells, proof)) = layers::analyze(&original, name, true, false)
            .or_else(|| menus::analyze(&original, name, true, false))
        {
            let menu = proof
                .patterns
                .first()
                .is_some_and(|s| s.starts_with("menu:"));
            if proof
                .patterns
                .iter()
                .filter_map(|s| s.strip_prefix("peer:"))
                .all(|s| companions.get(s) == Some(&"Dialog"))
                && cells.iter().all(|(id, (_, n))| {
                    if id.ends_with("[i0]") {
                        slots.get(id) == Some(n)
                    } else {
                        scalars.get(id) == Some(&"Control")
                            || menu && companions.get(id) == Some(&"Control")
                    }
                })
            {
                owners.insert(name.into(), cells);
                draws.insert(name, proof);
            }
        }
    }
    if owners.is_empty() {
        return Ok(result);
    }
    let code = format!("{map}\n{frames}");
    let syntax = Syntax::parse(&code)?;
    let w = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let generated = Program::parse(&w)?;
    let mut left = vec![];
    let mut right = vec![];
    let split = map.chars().count();
    let mut positions = BTreeSet::new();
    let mut cursors = cursor::Frames::default();
    let mut workers = vec![];
    for (window, cells) in &owners {
        let width: usize = cells.values().map(|(_, n)| *n).sum();
        let layered = draws.contains_key(window.as_str());
        let anonymous = cells.is_empty();
        let indexed = window.ends_with("[i0][i1]");
        if !anonymous
            && !layered
            && (width == 0 || width > 48 || cells.values().filter(|(k, _)| *k == 'B').count() != 1)
        {
            continue;
        }
        let analyze = |p: &Program<'_>, raw| {
            if indexed {
                indexed::analyze(p, window, cells, raw, false)
            } else if anonymous {
                sections::analyze(p, window, raw, false)
            } else {
                shapes::analyze(p, window, cells, raw)
            }
        };
        let Some(mut proof) = draws
            .remove(window.as_str())
            .or_else(|| analyze(&original, true))
        else {
            continue;
        };
        let live = if layered && anonymous {
            cursor::analyze(&generated, window, false, false)
        } else if layered {
            let analyze = if proof
                .patterns
                .first()
                .is_some_and(|s| s.starts_with("menu:"))
            {
                menus::analyze
            } else {
                layers::analyze
            };
            analyze(&generated, window, false, false)
                .filter(|(c, e)| c == cells && e.shapes == proof.shapes)
                .map(|(_, e)| e)
        } else {
            analyze(&generated, false)
        };
        let Some(live) = live else {
            continue;
        };
        if proof.patterns != live.patterns
            || proof.choice != live.choice
            || indexed && proof.listeners != live.listeners
            || live.edits.iter().any(|(i, _)| positions.contains(i))
            || live.renames.iter().any(|(i, _)| positions.contains(i))
            || !cursors.record(&generated, &live, window)
        {
            continue;
        }
        if !indexed && !layered {
            proof.shapes.insert("-".into(), "-".repeat(width.max(1)));
        }
        let g = Grid {
            choice: proof.choice,
            window: window.clone(),
            cells: cells.clone(),
            shapes: proof.shapes,
            listeners: proof.listeners,
            patterns: proof.patterns,
        };
        workers.extend(live.worker);
        let insertions = live
            .edits
            .into_iter()
            .map(|(i, text)| (i, syntax.items[i].end, format!("\n        {text}")));
        let replacements = live
            .renames
            .into_iter()
            .map(|(i, f)| (i, syntax.items[i].start, f.into()));
        for (i, start, line) in insertions.chain(replacements) {
            positions.insert(i);
            let at = syntax.items[i].end;
            if at <= split {
                left.push((start, at, line));
            } else {
                right.push((start - split - 1, at - split - 1, line));
            }
        }
        for path in cells
            .keys()
            .filter(|k| !companions.contains_key(*k))
            .map(String::as_str)
            .chain(std::iter::once(window.as_str()))
            .chain(g.peers())
        {
            if result.insert(path.to_string(), g.clone()).is_some() {
                return Err("Overlapping grid owners".into());
            }
        }
    }
    if !result.is_empty() {
        for (i, j, line) in workers.into_iter().chain(cursors.edits(&generated)) {
            let start = syntax.items[i].start;
            let end = if i == j {
                start
            } else {
                syntax.items[j - 1].end
            };
            if start <= split {
                return Err("Cursor outside worker module".into());
            }
            right.push((start - split - 1, end - split - 1, line));
        }
        let cursor = cursors.helper();
        let (declare, observe) = if result
            .values()
            .any(|g| !g.layered() && (g.cells.is_empty() || g.indexed()))
        {
            (sections::FORWARD, sections::OBSERVE)
        } else {
            ("", "")
        };
        let (buttons, bind) = if result.values().any(Grid::indexed) {
            (indexed::FORWARD, indexed::OBSERVE)
        } else {
            ("", "")
        };
        let (push, archive) = if result.values().any(Grid::layered) {
            (layers::FORWARD, layers::OBSERVE)
        } else {
            ("", "")
        };
        *map = format!("{FORWARD}{declare}{buttons}{push}{}", patch(map, left)?);
        *frames = format!(
            "{}\n{OBSERVE}\n{observe}\n{bind}\n{archive}\n{cursor}\n{}",
            if shared { "" } else { PUBLISH },
            patch(frames, right)?
        );
    }
    Ok(result)
}
