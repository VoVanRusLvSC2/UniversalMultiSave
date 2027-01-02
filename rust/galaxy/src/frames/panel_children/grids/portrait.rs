//! A player group loop builds stock decorations around one yielding portrait
//! factory. While the model loads the window is published, but neither the
//! helper's return value nor the trailing caption has reached its field.
use super::super::variants::call_end;
use super::*;
use crate::keys::binding_key;

mod source;
mod worker;
const OBSERVE: &str = galaxy!("PortraitPublish98");
pub const RUNTIME: &str = galaxy!("PortraitSurface98");
const TAG: &str = "PortraitSurface98";
pub type Eligible = BTreeMap<String, (&'static str, usize)>;

#[derive(Clone, Debug)]
pub struct Portrait {
    pub window: String,
    pub face: String,
    pub label: String,
    worker: String,
    width: usize,
    recipe: String,
    scale: [String; 2],
}

impl Portrait {
    pub fn fields(&self) -> [&str; 3] {
        [&self.window, &self.face, &self.label]
    }
    fn key(&self) -> String {
        binding_key(&self.window, "Dialog")
    }
    fn site(&self) -> usize {
        self.recipe.find('P').unwrap()
    }
    pub fn note(&self) -> String {
        let data = serde_json::to_string(&(
            &self.worker,
            self.width,
            &self.recipe,
            &self.face,
            &self.label,
            &self.scale,
        ))
        .unwrap();
        format!("{TAG}\tDialog\t{}\t{data}", self.window)
    }
    fn parse(row: &str) -> Option<Self> {
        let parts = row.split('\t').collect::<Vec<_>>();
        let [_, "Dialog", window, data] = parts.as_slice() else {
            return None;
        };
        let (worker, width, recipe, face, label, scale) = serde_json::from_str(data).ok()?;
        let panel = Self {
            window: (*window).into(),
            worker,
            width,
            recipe,
            face,
            label,
            scale,
        };
        if panel.note() != row
            || panel.width == 0
            || panel.recipe.len() > 24
            || panel.recipe.matches('P').count() != 1
            || !panel.recipe.ends_with('L')
            || !panel
                .recipe
                .bytes()
                .all(|c| matches!(c, b'I' | b'L' | b'P'))
            || !panel.scale.iter().all(|v| source::scale(v))
            || panel.fields().iter().any(|f| !f.ends_with("[i0]"))
        {
            return None;
        }
        Some(panel)
    }
    pub fn capture(&self, phase: u8) -> String {
        let [id, face, label] = if phase == 1 { ["0"; 3] } else { self.fields() };
        let exit = if phase == 0 {
            "return;"
        } else {
            "return false;"
        };
        format!(
            "if (!UMSF98_Surface(k,{id},{face},{label},\"{}\",{},{phase})) {{ {exit} }}",
            self.recipe,
            self.site()
        )
    }
    pub fn restore(&self) -> String {
        let [id, face, label] = self.fields();
        let [a, b] = &self.scale;
        let site = self.site();
        let last = self.recipe.len() - 1;
        format!(
            r#"{id}=UMSF77_Replace(k,{id}); if (DataTableGetString(true,"UMS.VerifyError")!="") {{ return; }}
    if ({id}>0 && UMS_LoadInt(k+"branch98")>1) {{ {face}=UMSW98_Cell({id},{site}); {label}=UMSW98_Cell({id},{last}); }}
    else {{ {face}=c_invalidDialogControlId; {label}=c_invalidDialogControlId; }}
    UMSF98_Visual(k,{id},{site},{a},{b});"#
        )
    }
    fn getter(&self) -> String {
        let key = self.key();
        let expr = self.window.replace("[i0]", "[umsSeat98]");
        format!("int UMSW98_Window{key}(int umsSeat98) {{\n    if (umsSeat98<0 || umsSeat98>={}) {{ return c_invalidDialogId; }}\n    return {expr};\n}}",self.width)
    }
}

pub fn install(
    frames: &mut String,
    source: &str,
    eligible: &Eligible,
    shared: bool,
    grid: bool,
) -> Result<Vec<Portrait>, String> {
    if eligible.is_empty()
        || !frames.contains("uwPortrait47D")
        || !frames.contains("c_triggerControlTypePortrait")
    {
        return Ok(vec![]);
    }
    let words = tokens(source.trim_start_matches('\u{feff}'))?;
    if words
        .iter()
        .any(|s| special(s) || matches!(*s, "DialogDestroyAll" | "DialogControlDestroyAll"))
    {
        return Ok(vec![]);
    }
    let raw = Program::parse(&words)?;
    let candidates = positions(&words, &["c_triggerControlTypePortrait", ")", ";"])
        .filter_map(|at| source::inspect(&raw, at, eligible))
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return Ok(vec![]);
    }
    let syntax = Syntax::parse(frames)?;
    let w = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let generated = Program::parse(&w)?;
    let mut panels = vec![];
    let mut used = BTreeSet::new();
    let mut patch = vec![];
    let mut helpers = OBSERVE.to_string();
    for mut panel in candidates {
        if panel.fields().iter().any(|f| used.contains(*f)) {
            continue;
        }
        let Some(edits) = worker::inspect(&generated, &mut panel, false) else {
            continue;
        };
        used.extend(panel.fields().map(str::to_string));
        helpers.push('\n');
        helpers += &panel.getter();
        patch.extend(edits);
        panels.push(panel);
    }
    if !panels.is_empty() {
        *frames = extend_workers(frames, &syntax, patch, &helpers, shared, grid)?;
    }
    Ok(panels)
}

fn special(s: &str) -> bool {
    s.starts_with("UMSW98_") || s.starts_with("UMSF98_")
}

pub(super) fn verify(w: Words, rows: &[String]) -> Result<bool, String> {
    let panels = rows
        .iter()
        .filter(|l| l.split('\t').next() == Some(TAG))
        .map(|l| Portrait::parse(l).ok_or("Malformed portrait receipt"))
        .collect::<Result<Vec<_>, _>>()?;
    if panels.is_empty() {
        if w.iter().any(|s| special(s)) {
            return Err("Missing portrait receipts".into());
        }
        return Ok(false);
    }
    let p = Program::parse(w)?;
    let mut expected = BTreeMap::<String, usize>::new();
    let mut count = |src: &str| -> Result<(), String> {
        for op in tokens(src)?.into_iter().filter(|s| special(s)) {
            *expected.entry(op.into()).or_default() += 1;
        }
        Ok(())
    };
    for text in [OBSERVE, RUNTIME] {
        check::once(w, text)?;
        count(text)?;
    }
    for mut panel in panels {
        let getter = panel.getter();
        check::once(w, &getter)?;
        count(&getter)?;
        let edits = worker::inspect(&p, &mut panel, true)
            .ok_or_else(|| format!("Changed portrait worker {}", panel.worker))?;
        for (_, _, code) in edits {
            count(&code)?;
        }
        let key = panel.key();
        for code in [
            panel.capture(0),
            panel.capture(1),
            panel.capture(2),
            panel.restore(),
        ] {
            check::once(w, &format!(r#"k="{key}"+"_"+IntToString(i0); {code}"#))?;
            count(&code)?;
        }
    }
    for op in w.iter().copied().filter(|s| special(s)) {
        let n = expected.get_mut(op).ok_or("Unknown portrait operation")?;
        *n = n.checked_sub(1).ok_or("Duplicate portrait operation")?;
    }
    if expected.values().any(|&n| n != 0) {
        return Err("Missing portrait operation".into());
    }
    Ok(true)
}
