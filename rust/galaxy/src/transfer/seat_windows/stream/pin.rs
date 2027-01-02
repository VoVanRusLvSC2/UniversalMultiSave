//! Stable startup controls can occupy sparse or heterogeneous cells.
//! Capture each slot's native publication; never replay the setup action.
use super::{
    binding_key, ident, native, once, paired_delimiters, positions, tokens, BTreeMap, BTreeSet,
    Words,
};
use crate::{calls::Syntax, frames::registrations::patch};
pub const RUNTIME: &str = galaxy!("PinnedCells128");
mod rows;
const FWD: &str = "void UMSO128_Observe(string key,int id,int kind);\nvoid UMSO130_Publish(string root,int seat,int id);\n";
const TAG: &str = "PinnedCells128\tControl\t";
// selector, owner expression, native type, dynamic owner key, publication
type Site = (String, String, String, String, String);
pub struct Pin {
    pub field: String,
    sites: Vec<Site>,
    row: Option<rows::Row>,
}
impl Pin {
    pub fn mixed(&self) -> bool {
        self.sites.iter().any(|s| !s.3.is_empty())
    }
    pub fn note(&self) -> String {
        format!(
            "{TAG}{}\t{}",
            self.field,
            serde_json::to_string(&(&self.sites, self.row.as_ref().map(rows::Row::signature)))
                .unwrap()
        )
    }
    pub fn verdict(&self) -> String {
        if self.row.is_some() {
            return format!("Supported\tControl\t{}\tReplaceable rows in a retained window. Birth order, occupancy, aliases and mapped seat properties checked.",self.field);
        }
        format!("Supported\tControl\t{}\tStartup cell identity. Verified ownership, type, occupancy and mapped seat properties.",self.field)
    }
    fn name(&self) -> String {
        format!("UMSO128_Cells{}", binding_key(&self.field, "Control"))
    }
    pub fn call(&self, phase: u8) -> String {
        let on_failure = if matches!(phase, 0 | 2) {
            "return;"
        } else {
            "return false;"
        };
        let j = if self.field.contains("[i1]") {
            "i1"
        } else {
            "0"
        };
        format!(
            "if (!{}(k,i0,{j},{phase})) {{ UMSO128_Error(k,{phase}); {on_failure} }}",
            self.name()
        )
    }
    pub fn code(&self) -> String {
        if let Some(row) = &self.row {
            return row.code(self);
        }
        let name = self.name();
        let f = &self.field;
        let mut code = format!(
            "bool {name}(string key,int i0,int i1,int phase) {{\n    int value;\n    int route;\n"
        );
        for (when, parent, t, draw, _) in &self.sites {
            code += &format!("    if ({when}) {{\n");
            if draw.is_empty() {
                code += &format!("        return UMSO128_Visit(key,{f},{parent},{t},phase);\n");
            } else {
                code += &format!(
                    r#"        if (phase==0) {{
            route=0;
            if ({f}>0) {{ route=1; }}
        }}
        else {{ route=UMS_LoadInt(key+"Route125")-1; }}
        if (route<0 || route>1) {{ return false; }}
        value=UMSO125_Resolve(key,phase,{f},route,{draw},{parent},false);
        if (value<0) {{ return false; }}
        if (phase==2) {{
            if (value>0) {{ {f}=value; }}
            else {{ {f}=c_invalidDialogControlId; }}
        }}
        return true;
"#
                );
            }
            code += "    }\n";
        }
        code += &format!("    return UMSO128_Visit(key,{f},0,-1,phase);\n}}");
        code
    }
}
fn parent(w: Words, eq: usize, pairs: &[usize]) -> Option<(String, String, Option<usize>)> {
    let mut i = eq.checked_sub(1)?;
    let mut slot = None;
    if w[i] == "]" {
        let a = pairs[i];
        if i != a + 2 {
            return None;
        }
        slot = Some(w[a + 1].parse().ok()?);
        i = a.checked_sub(1)?;
    }
    let end = i;
    while i >= 2 && w[i - 1] == "." {
        i -= 2;
    }
    if !ident(w[i]) || i == 0 || !matches!(w[i - 1], ";" | "{" | "}") {
        return None;
    }
    let mut field = w[i..=end].concat();
    if slot.is_some() {
        field += "[i0]";
    }
    Some((field, w[i..eq].concat(), slot))
}
fn birth(
    w: Words,
    pairs: &[usize],
    at: usize,
    custom: &BTreeSet<String>,
) -> Option<(usize, String)> {
    for i in (0..at).rev() {
        if w[i + 1] != "(" {
            continue;
        }
        let f = native(w[i]);
        if matches!(
            f,
            "DialogCreate" | "Wait" | "UMSW_Park" | "TriggerExecute" | "UMSW_Claim"
        ) {
            return None;
        }
        if let Some(k) = f.strip_prefix("libNtve_gf_CreateDialogItem") {
            if !w[i].starts_with("UMSX_")
                || !w[i + 2..].starts_with(&["DialogLastCreated", "(", ")", ","])
            {
                return None;
            }
            return matches!(k, "Image" | "Button" | "Label")
                .then(|| (i, format!("c_triggerControlType{k}")));
        }
        if f == "DialogControlCreate" {
            if !w[i].starts_with("UMSX_")
                || !w[i + 2..].starts_with(&["DialogLastCreated", "(", ")", ","])
                || pairs[i + 1] != i + 7
            {
                return None;
            }
            return matches!(
                w[i + 6],
                "c_triggerControlTypeProgressBar"
                    | "c_triggerControlTypeImage"
                    | "c_triggerControlTypeLabel"
            )
            .then(|| (i, w[i + 6].into()));
        }
        if custom.contains(w[i])
            && w[i + 2..].starts_with(&[
                "c_triggerControlTypeUnitModel",
                ",",
                "DialogLastCreated",
                "(",
                ")",
                ",",
            ])
        {
            return Some((i, w[i + 2].into()));
        }
    }
    None
}
fn custom_controls(w: Words) -> Option<BTreeSet<String>> {
    let pairs = paired_delimiters(w).ok()?;
    let mut set = BTreeSet::new();
    for at in positions(w, &["void"]) {
        if !w.get(at + 2..)?.starts_with(&["(", "int"]) || w.get(at + 5..at + 7)? != [",", "int"] {
            continue;
        }
        let body = pairs[at + 2] + 1;
        if w[body] == "{"
            && native(w[body + 1]) == "DialogControlCreate"
            && w[body + 2..].starts_with(&["(", w[at + 7], ",", w[at + 4], ")", ";"])
            && !w[body + 8..pairs[body]].iter().any(|t| {
                native(t).starts_with("DialogControlCreate")
                    || native(t).contains("CreateDialogItem")
                    || *t == "Wait"
            })
        {
            set.insert(w[at + 1].into());
        }
    }
    Some(set)
}
type Edits = Vec<(usize, usize, String)>;
fn discover(
    path: &str,
    stable: &BTreeSet<String>,
    dynamic: &BTreeSet<String>,
    custom: &BTreeSet<String>,
    scripts: &[(Words, &[usize])],
) -> Option<(Pin, [Edits; 2])> {
    let root = path.split('[').next()?;
    let rank = path.matches('[').count();
    if !matches!(rank, 1 | 2) || !path.ends_with(if rank == 1 { "[i0]" } else { "[i0][i1]" }) {
        return None;
    }
    let base = tokens(root).ok()?;
    let mut edits = [vec![], vec![]];
    let mut sites = vec![];
    let mut selectors = BTreeSet::new();
    let mut has_fixed = false;
    for (part, (w, pairs)) in scripts.iter().enumerate() {
        for i in positions(w, &base) {
            let mut j = i + base.len();
            if w.get(j) != Some(&"[") {
                continue;
            }
            let mut axes = vec![];
            for _ in 0..rank {
                if w[j] != "[" {
                    return None;
                }
                axes.push(w[j + 1..pairs[j]].concat());
                j = pairs[j] + 1;
            }
            if w[j] != "=" || w[j + 1] == "=" {
                if i >= 2
                    && matches!(
                        native(w[i - 2]),
                        "DialogControlDestroy" | "UMSL47_HideDialogControl"
                    )
                {
                    return None;
                }
                continue;
            }
            if w[j..].starts_with(&["=", "c_invalidDialogControlId", ";"]) {
                continue;
            }
            if !w[j..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
                return None;
            }
            let (ctor, ty) = birth(w, pairs, i, custom)?;
            let eq = (1..ctor).rev().find(|&p| {
                w[p..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"])
                    || matches!(w[p], "UMSW_Claim" | "DialogCreate" | "Wait")
            })?;
            if w[eq] != "=" {
                return None;
            }
            let (owner, expr, slot) = parent(w, eq, pairs)?;
            let when = if rank == 1 && axes[0].parse::<usize>().is_ok() {
                format!("i0=={}", axes[0])
            } else if axes
                .iter()
                .all(|a| ident(a) || a == "IntLoopCurrentDeprecated()")
            {
                "true".to_owned()
            } else {
                return None;
            };
            if !selectors.insert(when.clone()) || selectors.contains("true") && selectors.len() > 1
            {
                return None;
            }
            let mut draw = String::new();
            let mut marker = String::new();
            if stable.contains(&owner) {
                has_fixed = true;
                if w[eq..ctor].contains(&"UMSW_Park") {
                    let from = ctor + 2;
                    if !w[from..].starts_with(&["DialogLastCreated", "(", ")", ","])
                        || w[eq..ctor].contains(&"TriggerExecute")
                    {
                        return None;
                    }
                    edits[part].push((from, from + 2, expr.clone()));
                }
                let mut key = format!("\"{}\"", binding_key(path, "Control"));
                for a in axes {
                    key += &format!("+\"_\"+IntToString({a})");
                }
                marker = format!("UMSO128_Observe({key},DialogControlLastCreated(),{ty});");
                edits[part].push((j + 4, j + 4, marker.clone()));
            } else if dynamic.contains(&owner) && rank == 1 && when != "true" {
                draw = format!("\"{}_{}\"", binding_key(&owner, "Dialog"), slot?);
            } else {
                return None;
            }
            sites.push((when, expr, ty, draw, marker));
        }
    }
    if !has_fixed {
        return None;
    }
    Some((
        Pin {
            field: path.into(),
            sites,
            row: None,
        },
        edits,
    ))
}

pub fn install(
    map: &mut String,
    frames: &mut String,
    candidates: &BTreeSet<String>,
    stable: &BTreeSet<String>,
    dynamic: &BTreeSet<String>,
    sizes: &BTreeMap<String, (usize, usize)>,
) -> Result<BTreeMap<String, Pin>, String> {
    let mut result = BTreeMap::new();
    if candidates.is_empty() || stable.is_empty() {
        return Ok(result);
    }
    let normal = Syntax::parse(map)?;
    let tasks = Syntax::parse(frames)?;
    let [a, b] = [&normal, &tasks].map(|s| s.items.iter().map(|t| t.text).collect::<Vec<_>>());
    let custom = custom_controls(&a).unwrap_or_default();
    let pa = paired_delimiters(&a)?;
    let pb = paired_delimiters(&b)?;
    let mut changes = [vec![], vec![]];
    for f in candidates {
        if let Some((row, at)) = sizes
            .get(f)
            .and_then(|&size| rows::discover(f, stable, &a, &pa, size, false))
        {
            let Some(root) = f.strip_suffix("[i0][i1]") else {
                continue;
            };
            if positions(&b, &tokens(root)?).next().is_some() {
                continue;
            }
            let pos = normal.items[at].end;
            changes[0].push((pos, pos, row.marker(f)));
            result.insert(
                f.clone(),
                Pin {
                    field: f.clone(),
                    sites: vec![],
                    row: Some(row),
                },
            );
            continue;
        }
        let Some((pin, edits)) = discover(f, stable, dynamic, &custom, &[(&a, &pa), (&b, &pb)])
        else {
            continue;
        };
        for (i, ops) in edits.into_iter().enumerate() {
            let syntax = [&normal, &tasks][i];
            for (j, last, code) in ops {
                let end = syntax.items[last].end;
                changes[i].push((
                    if j == last {
                        end
                    } else {
                        syntax.items[j].start
                    },
                    end,
                    code,
                ));
            }
        }
        result.insert(f.clone(), pin);
    }
    if !result.is_empty() {
        let [m, t] = changes;
        *map = patch(map, m)?;
        map.insert_str(0, FWD);
        *frames = patch(frames, t)?;
    }
    Ok(result)
}
pub(super) fn verify(w: Words, rows: &[String]) -> Result<(), String> {
    let mut fields = BTreeSet::new();
    let mut count = 0;
    for row in rows.iter().filter_map(|s| s.strip_prefix(TAG)) {
        let (f, encoded) = row.split_once('\t').ok_or("Malformed startup slot")?;
        let (sites, signature): (Vec<Site>, Option<(usize, usize, String)>) =
            serde_json::from_str(encoded).map_err(|e| e.to_string())?;
        let row = if let Some((n, m, parent)) = signature {
            let name = format!("UMSO128_Cells{}", binding_key(f, "Control"));
            let body = &w[..w
                .iter()
                .position(|t| *t == name)
                .ok_or("Missing row code")?];
            let pairs = paired_delimiters(&body[..body.len() - 1])?;
            let (row, at) = rows::discover(
                f,
                &[parent].into_iter().collect(),
                &body[..body.len() - 1],
                &pairs,
                (n, m),
                true,
            )
            .ok_or("Changed row generation")?;
            if !body[at + 1..].starts_with(&tokens(&row.marker(f))?) {
                return Err("Lost row publication".into());
            }
            Some(row)
        } else {
            None
        };
        let pin = Pin {
            field: f.into(),
            sites,
            row,
        };
        if !fields.insert(f)
            || pin.sites.is_empty() != pin.row.is_some()
            || !rows.contains(&pin.verdict())
        {
            return Err("Invalid startup cell verdict".into());
        }
        if let Some(group) = &pin.row {
            if !rows.iter().any(|r| {
                ["StartupPresence50", "FixedWindow49"]
                    .iter()
                    .any(|tag| r.starts_with(&format!("{tag}\tDialog\t{}\t", group.owner())))
            }) {
                return Err("Lost row parent".into());
            }
            once(w, &group.marker(f))?;
        }
        for (_, parent, _, draw, marker) in &pin.sites {
            let root = parent
                .split_once('[')
                .map(|(p, _)| format!("{p}[i0]"))
                .unwrap_or_else(|| parent.clone());
            let expected = if draw.is_empty() {
                &["StartupPresence50", "FixedWindow49"][..]
            } else {
                &["OrderedStream123"][..]
            };
            if !rows.iter().any(|r| {
                expected.iter().any(|tag| {
                    r.starts_with(&format!("{tag}\tDialog\t{root}\t"))
                        || r == &format!("{tag}\tDialog\t{root}")
                })
            }) {
                return Err(format!("Missing startup parent {parent}"));
            }
            if draw.is_empty() {
                once(w, marker)?;
                count += 1;
            }
        }
        once(w, &pin.code())?;
        for phase in 0..4 {
            once(w, &pin.call(phase))?;
        }
    }
    if !fields.is_empty() {
        once(w, RUNTIME)?;
        once(w, FWD)?;
        count += 2;
    }
    if w.iter().filter(|&&s| s == "UMSO128_Observe").count() != count {
        return Err("Unexpected startup markers".into());
    }
    Ok(())
}
