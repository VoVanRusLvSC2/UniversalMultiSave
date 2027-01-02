//! Inline publication of anonymous children in a waiting dialog builder.
//! A cursor proof already identifies the unique root, the indexed owner and
//! the delayed retirement. Derive a separate, ordered recipe for its surface.
use crate::{
    calls::Syntax,
    clicks::indexed_path,
    frames::registrations::patch,
    packed::{delimiters, positions, tokens, Words},
    transfer::{pipeline::Field, Names},
};
use std::collections::BTreeMap;

mod check;
pub mod grids;
#[cfg(test)]
mod tests;
pub mod variants;
pub(crate) use check::once as linked_once;
pub use check::verify;

pub const PUBLISH: &str = galaxy!("PanelPublish75");
pub const RESTORE: &str = galaxy!("PanelChildren75");
pub const TAG: &str = "PanelChildren75";

#[derive(Clone, Debug)]
pub struct Panel {
    pub window: String,
    pub button: String,
    pub recipe: String,
    pub required: u32,
    pub worker: String,
    pub factory: String,
    pub callback: String,
    pub trigger: String,
}

impl Panel {
    pub fn note(&self) -> String {
        format!(
            "{TAG}\tDialog\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.window,
            self.button,
            self.recipe,
            self.required,
            self.worker,
            self.factory,
            self.trigger,
            self.callback
        )
    }
    pub fn args(&self) -> String {
        format!("\"{}\",{}", self.recipe, self.required)
    }
}

fn single(mut sites: impl Iterator<Item = usize>) -> Option<usize> {
    let first = sites.next()?;
    sites.next().is_none().then_some(first)
}
fn bare(s: &str) -> &str {
    s.strip_prefix("UMSX_").unwrap_or(s)
}

struct Program<'a> {
    w: Words<'a>,
    pairs: Vec<usize>,
}
impl<'a> Program<'a> {
    fn parse(w: Words<'a>) -> Result<Self, String> {
        Ok(Self {
            w,
            pairs: crate::packed::paired_delimiters(w)?,
        })
    }
    fn body(&self, name: &str) -> Option<(usize, usize)> {
        let at = single(self.w.windows(3).enumerate().filter_map(|(i, p)| {
            (matches!(p[0], "bool" | "void")
                && p[1] == name
                && p[2] == "("
                && self.w.get(self.pairs[i + 2] + 1) == Some(&"{"))
            .then_some(i + 2)
        }))?;
        Some((at, self.pairs[at] + 1))
    }

    // Only native stock controls with journalled setters are replayable by
    // kind. A nested panel, XML hook or extra allocation needs another codec.
    fn stock(&self, name: &str) -> Option<()> {
        let (args, start) = self.body(name)?;
        let params = self.w.get(args + 1..args + 6)?;
        let body = &self.w[start + 1..self.pairs[start]];
        if params[0] != "int"
            || params[2] != ","
            || params[3] != "int"
            || bare(body.first()?) != "DialogControlCreate"
            || body.get(1..7)? != ["(", params[4], ",", params[1], ")", ";"]
        {
            return None;
        }
        for p in body[7..].windows(2) {
            if p[1] == "("
                && identifier(p[0])
                && !matches!(
                    bare(p[0]),
                    "DialogControlLastCreated"
                        | "DialogControlSetPosition"
                        | "DialogControlSetSize"
                        | "PlayerGroupAll"
                        | "FixedToInt"
                        | "if"
                        | "libNtve_gf_SetDialogItemImageType2"
                )
            {
                return None;
            }
        }
        Some(())
    }
    fn listener(&self, trigger: &str, callback: &str) -> Option<()> {
        let quoted = format!("\"{callback}\"");
        single(positions(
            self.w,
            &[trigger, "=", "TriggerCreate", "(", &quoted, ")", ";"],
        ))?;
        let i = single(self.w.windows(3).enumerate().filter_map(|(i, p)| {
            (bare(p[0]) == "TriggerAddEventDialogControl" && p[1] == "(" && p[2] == trigger)
                .then_some(i)
        }))?;
        (self.w.get(i + 2..i + 10)?
            == [
                trigger,
                ",",
                "c_playerAny",
                ",",
                "c_invalidDialogControlId",
                ",",
                "c_triggerControlEventTypeClick",
                ")",
            ])
        .then_some(())
    }
    // The slot must own the complete dialog. A second writer, an escaped
    // reference, or a separately attached child needs a different lifetime.
    fn window(&self, path: &str) -> Option<()> {
        let prefix = tokens(path.split('[').next()?).ok()?;
        let mut published = 0;
        let mut delayed = 0;
        for i in positions(self.w, &prefix) {
            let mut j = i + prefix.len();
            while self.w.get(j) == Some(&"[") {
                j = self.pairs[j] + 1;
            }
            if indexed_path(&self.w[i..j].concat()) != path {
                return None;
            }
            let tail = &self.w[j..];
            if tail.starts_with(&["=", "c_invalidDialogId", ";"]) {
                continue;
            }
            if tail.starts_with(&["=", "DialogLastCreated", "(", ")", ";"]) {
                published += 1;
                continue;
            }
            if tail.starts_with(&["==", "DialogLastCreated", "(", ")"]) {
                delayed += 1;
                continue;
            }
            if i >= 2
                && self.w[i - 1] == "("
                && matches!(self.w[i - 2], "DialogDestroy" | "UMSL47_HideDialog")
                && tail.starts_with(&[")", ";"])
            {
                continue;
            }
            return None;
        }
        (published == 1 && delayed == 1).then_some(())
    }
    fn click(&self, button: &str) -> Option<(String, String)> {
        let (_, point) = button.split_once('[')?;
        if point.is_empty() {
            return None;
        }
        let key = tokens(button.split('[').next()?).ok()?;
        let mut reader = None;
        let mut writes = 0;
        for i in positions(self.w, &key) {
            let mut j = i + key.len();
            while self.w.get(j) == Some(&"[") {
                j = self.pairs[j] + 1;
            }
            if indexed_path(&self.w[i..j].concat()) != button {
                return None;
            }
            if self.w.get(j..j + 3) == Some(&["=", "c_invalidDialogControlId", ";"][..]) {
                continue;
            }
            if self.w.get(j..j + 5) == Some(&["=", "DialogControlLastCreated", "(", ")", ";"][..]) {
                writes += 1;
                continue;
            }
            if self.w.get(i.checked_sub(4)?..i)? != ["EventDialogControl", "(", ")", "=="]
                || reader.replace(i).is_some()
            {
                return None;
            }
        }
        let pos = reader?;
        if writes != 1 {
            return None;
        }
        let sig = single(self.w.windows(3).enumerate().filter_map(|(i, p)| {
            if p[0] != "bool" || p[2] != "(" {
                return None;
            }
            let b = self.pairs[i + 2] + 1;
            (self.w.get(b) == Some(&"{") && b < pos && self.pairs[b] > pos).then_some(i)
        }))?;
        let callback = self.w[sig + 1];
        let q = format!("\"{callback}\"");
        let at = single(positions(
            self.w,
            &["=", "TriggerCreate", "(", &q, ")", ";"],
        ))?;
        let trigger = self.w[at.checked_sub(1)?];
        self.listener(trigger, callback)?;
        Some((trigger.into(), callback.into()))
    }
}

fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c == '_' || c.is_alphabetic())
}
fn publication(site: usize) -> String {
    format!("UMSW75_Publish(DialogLastCreated(),DialogControlLastCreated(),{site});")
}
const START: &str = "UMSW75_Start(DialogLastCreated());";

struct Builder {
    panel: Panel,
    // Absolute statement terminator in the worker token stream.
    after: Vec<(usize, String)>,
}

fn inspect(
    worker: &Program<'_>,
    source: &Program<'_>,
    route: &str,
    window: &str,
    buttons: &Names,
    linked: Option<(&str, &str)>,
) -> Option<Builder> {
    let function = format!("UMSW_Run{route}");
    let (_, brace) = worker.body(&function)?;
    let start = brace + 1;
    let w = &worker.w[start..worker.pairs[brace]];
    let at = single(positions(w, &["=", "DialogLastCreated", "(", ")", ";"]))?;
    let anchor = tokens(window).ok()?;
    let lhs = w.get(at.checked_sub(anchor.len())?..at)?;
    if indexed_path(&lhs.concat()) != window {
        return None;
    }
    let indices = lhs.iter().position(|v| *v == "[")?;
    let pin = single(positions(
        w,
        &[
            "UMSW70_Pin",
            "(",
            "uwSlot",
            ",",
            "DialogLastCreated",
            "(",
            ")",
            ")",
        ],
    ))?;
    let park = single(positions(w, &["UMSW_Park", "("]))?;
    if pin <= park || park <= at + 5 {
        return None;
    }
    let end = single(
        positions(w, &["=", "DialogControlLastCreated", "(", ")", ";"])
            .filter(|&j| j > at && j < park && w[j - 1] == "]"),
    )?;
    let mut left = end;
    while left > 0 && !matches!(w[left - 1], ";" | "{" | "}") {
        left -= 1;
    }
    let button = indexed_path(&w[left..end].concat());
    if !buttons.contains(&button) || !w[left..end].ends_with(&lhs[indices..]) {
        return None;
    }
    let (trigger, callback) = if let Some((id, f)) = linked {
        check::click(source, &button, id, f)?;
        (id.to_string(), f.to_string())
    } else {
        source.click(&button)?
    };
    let mut after = vec![(start + at + 4, START.into())];
    let mut recipe = String::new();
    let mut required = 0;
    let mut factory = None;
    let mut depth = 1i32;
    for i in at + 5..park {
        if w[i] == "{" {
            depth += 1;
        }
        if w[i] == "}" {
            depth -= 1;
        }
        if w[i + 1] != "(" || !identifier(w[i]) {
            continue;
        }
        let f = bare(w[i]);
        if linked.is_some() && matches!(f, "UMSW75_Start" | "UMSW75_Publish") {
            continue;
        }
        let stop = worker.pairs[start + i + 1] - start;
        let args = w.get(i + 2..stop)?;
        let symbol = if f == "libNtve_gf_CreateDialogItemImage"
            && args.starts_with(&["DialogLastCreated", "(", ")", ","])
        {
            'I'
        } else if args.get(1..6) == Some(&[",", "DialogLastCreated", "(", ")", ","][..]) {
            if factory.is_none() {
                source.stock(f)?;
                factory = Some(f);
            }
            if factory != Some(f) {
                return None;
            }
            match args[0] {
                "c_triggerControlTypeImage" => 'I',
                "c_triggerControlTypeLabel" => 'L',
                "c_triggerControlTypeButton" => 'B',
                _ => return None,
            }
        } else {
            if !matches!(
                f,
                "if" | "DialogLastCreated"
                    | "DialogControlLastCreated"
                    | "PlayerGroupAll"
                    | "StringExternal"
                    | "StringToText"
                    | "TextWithColor"
                    | "Color"
                    | "CatalogFieldValueGet"
                    | "Fade"
                    | "DialogControlFadeTransparency"
                    | "libNtve_gf_SetDialogItemImage"
                    | "libNtve_gf_SetDialogItemImage2"
                    | "libNtve_gf_SetDialogItemColor"
                    | "libNtve_gf_SetDialogItemTooltip"
                    | "libNtve_gf_SetDialogItemText"
                    | "libNtve_gf_SetDialogItemImageType"
                    | "UMSW_Park"
            ) {
                return None;
            }
            continue;
        };
        if !matches!(w[i - 1], ";" | "{" | "}")
            || w.get(stop + 1) != Some(&";")
            || depth < 1
            || recipe.len() >= 24
            || i >= left
        {
            return None;
        }
        if depth == 1 {
            required |= 1 << recipe.len();
        }
        after.push((start + stop + 1, publication(recipe.len())));
        recipe.push(symbol);
    }
    if !recipe.ends_with('B')
        || recipe.matches('B').count() != 1
        || required & 1 == 0
        || required & (1 << (recipe.len() - 1)) == 0
    {
        return None;
    }
    Some(Builder {
        panel: Panel {
            window: window.into(),
            button,
            worker: function,
            recipe,
            required,
            factory: factory?.into(),
            trigger,
            callback,
        },
        after,
    })
}

pub fn install(
    frames: &mut String,
    original: &str,
    cursors: &[String],
    fields: &[Field],
    eligible: &Names,
    excluded: &Names,
) -> Result<BTreeMap<String, Panel>, String> {
    let mut panels = BTreeMap::new();
    if cursors.is_empty() || eligible.is_empty() {
        return Ok(panels);
    }
    let syntax = Syntax::parse(frames)?;
    let words = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let worker = Program::parse(&words)?;
    let raw = tokens(original.trim_start_matches('\u{feff}'))?;
    let source = Program::parse(&raw)?;
    if raw.iter().any(|w| {
        matches!(*w, "DialogDestroyAll" | "DialogControlDestroyAll") || w.starts_with("UMSW75_")
    }) {
        return Ok(panels);
    }
    let mut edits = vec![];
    for route in cursors {
        let mut parts = route.split_whitespace();
        let (Some(owner), Some(window)) = (parts.next(), parts.next()) else {
            continue;
        };
        if !eligible.contains(window) {
            continue;
        }
        let Some(f) = fields.iter().find(|f| f.path == window) else {
            continue;
        };
        let buttons = fields
            .iter()
            .filter(|b| eligible.contains(&b.path) && b.axes == f.axes && b.path != window)
            .map(|b| b.path.clone())
            .collect();
        if source.window(window).is_none() {
            continue;
        }
        let Some(builder) = inspect(&worker, &source, owner, window, &buttons, None) else {
            continue;
        };
        let p = builder.panel;
        if [&p.window, &p.button].iter().any(|s| {
            excluded.contains(s.split(['.', '[']).next().unwrap()) || panels.contains_key(*s)
        }) {
            continue;
        }
        for (i, text) in builder.after {
            let at = syntax.items[i].end;
            edits.push((at, at, format!("\n        {text}")));
        }
        panels.insert(p.window.clone(), p.clone());
        panels.insert(p.button.clone(), p);
    }
    if !panels.is_empty() {
        *frames = format!("{PUBLISH}\n{}", patch(frames, edits)?);
    }
    Ok(panels)
}
