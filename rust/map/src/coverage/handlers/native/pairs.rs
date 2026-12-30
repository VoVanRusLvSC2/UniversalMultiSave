//! One call creates a window and its child. A save slot holds the last pair,
//! while a separately proven journal owns older, still visible generations.
use super::{surface, ui, Analysis, Module, Output};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    inventory::domains::root,
    keys::binding_key,
    source::ScalarText,
    transfer::{
        art_order, dialogs, pair_history, registry::layout::declaration, Names, Phase, Plan, Row,
    },
};

macro_rules! template {
    ($name:literal) => {
        include_str!(concat!(
            "../../../../../../src/ums_scenario/galaxy/",
            $name,
            ".galaxy"
        ))
    };
}

#[derive(Default)]
pub(super) struct Pairs {
    pub members: pair_history::Plans,
    children: Names,
    pub history: bool,
    modules: Vec<String>,
    notes: Vec<String>,
    checks: Vec<String>,
}

fn sites(
    ast: &mut Analysis<'_>,
    source: &str,
    members: &pair_history::Plans,
) -> Result<pair_history::Sites, String> {
    if source.contains("UMSF50_Publish") || members.values().map(|(_, n)| *n).sum::<usize>() > 64 {
        return Ok(Default::default());
    }
    let raw = ast
        .worker
        .tree(ast.cache, ast.policy, source.to_owned())
        .map_err(|e| format!("{e:?}"))?;
    let tree: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    if tree["errors"].as_array().is_none_or(|v| !v.is_empty()) {
        return Ok(Default::default());
    }
    let getters = tree["widgets"]["unprovenGetters"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            Some((
                row[0].as_str()?.into(),
                row[1].as_str()?.into(),
                usize::try_from(row[2].as_u64()?).ok()?,
            ))
        })
        .collect();
    let calls = tree["calls"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r[3] == "DialogLastCreated" && r[4] == 0)
        .filter_map(|r| Some((r[0].as_u64()? as usize, r[1].as_u64()? as usize)))
        .collect();
    pair_history::sites(
        source,
        members
            .iter()
            .map(|(p, (c, _))| (p.clone(), c.clone()))
            .collect(),
        getters,
        calls,
        Default::default(),
    )
}

// Recovery offsets are Unicode scalar indices. Apply all edits to the exact
// source that was queried, before linking introduced helpers and wrappers.
fn publish(source: &str, sites: &pair_history::Sites) -> Result<String, String> {
    let mut edits: BTreeMap<usize, _> = BTreeMap::new();
    for (path, (axis, start, end)) in sites {
        if edits
            .insert(*start, (*end, pair_history::publication(path, axis)))
            .is_some()
        {
            return Err("Overlapping paired image writes".into());
        }
    }
    let text = ScalarText::new(source);
    let mut result = String::new();
    let mut cursor = 0;
    for (start, (end, prefix)) in edits {
        if start < cursor || start >= end {
            return Err("Invalid image publication range".into());
        }
        result.push_str(text.slice(cursor, start));
        result.push_str(&prefix);
        result.push_str(text.slice(start, end));
        result.push(')');
        cursor = end;
    }
    result.push_str(text.slice(cursor, source.chars().count()));
    Ok(result)
}

impl Pairs {
    pub fn collect(
        m: &mut Module,
        ast: &mut Analysis<'_>,
        ui: &ui::Routes,
    ) -> Result<Self, String> {
        let mut out = Self::default();
        if !m.output.code.contains("libNtve_gf_CreateDialogItemImage") {
            return Ok(out);
        }
        let facts = ast
            .owned_images(&m.output.code, template!("RetainDialogControl"))
            .map_err(|e| format!("{e:?}"))?;
        let Some(owned) = facts["owned"].as_object() else {
            return Ok(out);
        };
        let occupied = |p: &str| {
            m.direct_widget(p)
                || ui.kind(p).is_some()
                || ui.registered.owns(p)
                || m.linking.imports.contains(root(p))
                || m.empty_ui["external"].get(declaration(p)).is_some()
                || m.empty_ui["steps"]
                    .as_array()
                    .is_some_and(|s| s.iter().any(|r| r[0] == p))
        };
        let field = |p: &str, k: &str| {
            m.inventory.domains.fields.iter().find(|f| {
                f.path == p
                    && f.kind == "int"
                    && m.inventory
                        .handles
                        .hints
                        .get(&declaration(p))
                        .is_some_and(|t| *t == k)
            })
        };
        let mut digests = HashMap::new();
        for (path, child) in owned {
            let child = child.as_str().ok_or("Malformed pair image reference")?;
            if occupied(path) || occupied(child) {
                continue;
            }
            let (Some(panel), Some(image)) = (field(path, "Dialog"), field(child, "Control"))
            else {
                continue;
            };
            if panel.axes != image.axes || panel.axes.len() > 1 {
                continue;
            }
            let indexed = !panel.axes.is_empty();
            if path.contains("[i0]") != indexed || child.contains("[i0]") != indexed {
                continue;
            }
            let n = if indexed {
                let Ok(n) = panel.axes[0].1.parse::<usize>() else {
                    continue;
                };
                if n == 0 {
                    continue;
                }
                n
            } else {
                1
            };
            let recipe = facts["builders"][path]
                .as_str()
                .ok_or("Unbound pair constructor")?;
            let key = binding_key(path, "Dialog");
            let body = ast
                .guarded_dialog(recipe.into(), &key, true)
                .map_err(|e| format!("{e:?}"))?;
            let tokens = ums_galaxy::tokens(&body)
                .map(|t| t.map(|v| v.text).map_err(|e| e.to_string()))
                .collect::<Result<Vec<_>, _>>()?;
            digests.insert(path.to_owned(), art_order::fingerprint(&tokens));
            out.modules
                .push(dialogs::constructor(path, None, &body, &key).0);
            if !out.children.insert(child.into()) {
                return Err(format!("Ambiguous image owner for {child}"));
            }
            out.members.insert(path.clone(), (child.to_owned(), n));
        }
        if out.members.is_empty() {
            return Ok(out);
        }
        let sites = sites(ast, &m.output.code, &out.members)?;
        out.history = sites.len() == out.members.len();
        if out.history {
            m.output.code = publish(&m.output.code, &sites)?;
            out.modules.push(template!("FixedWindow49").into());
            out.modules
                .extend(pair_history::render(out.members.clone())?);
            out.checks
                .push("    if (!UMSF50_FamilyHistory(1)) { return false; }".into());
        }
        for (path, (child, n)) in &out.members {
            out.notes.push(format!("ImagePair\t{path}\t{child}\tExclusive factory, parent and child checked before retirement"));
            let (status, description) = if out.history {
                let axis = &sites[path].0;
                let axis = if axis.is_empty() { "-" } else { axis };
                out.notes.push(format!(
                    "PairHistory50\t{path}\t{child}\t{n}\t{axis}\t{}",
                    digests[path]
                ));
                ("Supported","Paired image history. Ordered generations, vacancy, identity, layout and seat properties checked. Fade interpolation approximate.")
            } else {
                ("Partial","Paired image. Vacancy, layout and mapped seat properties checked. Displaced instances unverified.")
            };
            for (kind, name) in [("Dialog", path), ("Control", child)] {
                out.notes
                    .push(format!("{status}\t{kind}\t{name}\t{description}"));
            }
            let indexed = path.contains("[i0]");
            let axis = if indexed {
                r#"+"_"+IntToString(i0)"#
            } else {
                ""
            };
            if indexed {
                out.checks.push(format!("    i0=0; while (i0<{n}) {{"));
            }
            out.checks
                .push(format!("    k=\"{}\"{axis};", binding_key(path, "Dialog")));
            out.checks
                .push(template!("ImagePairCheck").trim_end().into());
            out.checks.push(format!(
                "    if (!UMSF50_PairSurface(k,\"{}\"{axis},0,0,true)) {{ return false; }}",
                binding_key(child, "Control")
            ));
            if indexed {
                out.checks.push("    i0+=1; }".into());
            }
        }
        Ok(out)
    }

    pub fn kind(&self, path: &str) -> Option<&'static str> {
        if self.members.contains_key(path) {
            Some("Dialog")
        } else if self.children.contains(path) {
            Some("Control")
        } else {
            None
        }
    }

    pub fn install(
        &self,
        lines: &mut Vec<String>,
        checks: &mut Vec<String>,
        report: &mut Vec<String>,
    ) {
        if self.members.is_empty() {
            return;
        }
        for text in [
            template!("WindowGraph49"),
            template!("GraphControl49"),
            template!("BuilderSurface50"),
            template!("ImagePairSurface50"),
            template!("StockPosition"),
        ]
        .into_iter()
        .chain(self.modules.iter().map(String::as_str))
        {
            if !lines.iter().any(|l| l.trim() == text.trim()) {
                lines.push(text.to_owned());
            }
        }
        checks.extend_from_slice(&self.checks);
        report.extend_from_slice(&self.notes);
    }

    pub fn step(&self, plan: &Plan, row: &Row, index: bool) -> Result<Output, String> {
        if row.phase == Phase::Refresh {
            return Ok(Output {
                code: surface::refresh(row, index),
                ..Default::default()
            });
        }
        if let Some((child, _)) = self.members.get(&row.path) {
            return surface::Dialog {
                paired: Some(child.clone()),
                ..Default::default()
            }
            .emit(plan, row);
        }
        let c = surface::Control::default();
        match row.phase {
            Phase::Prepare => Ok(c.prepare(plan, row)),
            Phase::Save => {
                let mut out = c.capture(plan, row, &row.key_line)?;
                let v = &row.field;
                out.code
                    .insert_str(0, &format!("if ({v}>0) {{ UMSX_StockPosition47({v}); }} "));
                Ok(out)
            }
            _ => Ok(Output::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn publication_preserves_unicode_and_calls_the_getter_once() {
        let code = "// я🚀\nx=DialogLastCreated();";
        let start = code.split('D').next().unwrap().chars().count();
        let sites = pair_history::Sites::from([(
            "x".into(),
            (String::new(), start, start + "DialogLastCreated()".len()),
        )]);
        let result = publish(code, &sites).unwrap();
        assert!(result.starts_with("// я🚀\nx=UMSF50_Publish("));
        assert!(result.ends_with(",x,DialogLastCreated());"));
        assert_eq!(result.matches("DialogLastCreated").count(), 1);
    }
}
