//! One call creates a window and its child. A save slot holds the last pair,
//! while a separately proven journal owns older, still visible generations.
use super::{surface, ui, Analysis, Module, Output};
use std::collections::HashMap;
use ums_galaxy::{
    inventory::domains::root,
    keys::binding_key,
    transfer::{
        art_order, dialogs, pair_history, publications, registry::layout::declaration, Names,
        Phase, Plan, Row,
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
    let tree = ast
        .project_tree(source)
        .map_err(|e| format!("Pair ownership tree: {e:?}"))?;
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

/// Ownership was proved on the source, but workers can now contain the
/// getter. Use the same scalar offsets and declaration as window histories.
fn publish_segments(
    code: &str,
    workers: &str,
    sites: pair_history::Sites,
) -> Result<(String, String), String> {
    let mut edits = publications::Edits::new();
    for (path, (axis, start, end)) in sites {
        if edits
            .insert(start, (end, pair_history::publication(&path, &axis)))
            .is_some()
        {
            return Err("Overlapping paired image writes".into());
        }
    }
    let declarations = publications::Declarations {
        family: true,
        ..Default::default()
    };
    publications::render(code, workers, edits, &declarations)
}

impl Pairs {
    pub fn collect(
        m: &mut Module,
        ast: &mut Analysis<'_>,
        ui: &ui::Routes,
    ) -> Result<Self, String> {
        let mut out = Self::default();
        // Prove ownership before observer wrappers rename setter calls and
        // before suspending callbacks are split across separate worker bodies.
        if !m
            .linking
            .marker_origin
            .contains("libNtve_gf_CreateDialogItemImage")
        {
            return Ok(out);
        }
        let mut original = m.linking.marker_origin.clone();
        for (_, script) in &m.linking.originals {
            original.push('\n');
            original.push_str(script);
        }
        let facts = ast
            .owned_images(&original, template!("RetainDialogControl"))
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
        let joined = format!("{}\n{}", m.output.code, m.output.runtime.frames.script);
        let sites = sites(ast, &joined, &out.members)?;
        out.history = sites.len() == out.members.len();
        if out.history {
            (m.output.code, m.output.runtime.frames.script) = publish_segments(
                &m.output.code,
                &m.output.runtime.frames.script,
                sites.clone(),
            )?;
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
        // Use the ordinary position codec for both capture and readback.
        // A manually inserted capture leaves UMSX_Prepare without a key.
        let c = surface::Control {
            position: Some(surface::Position::default()),
            ..Default::default()
        };
        match row.phase {
            Phase::Prepare => Ok(c.prepare(plan, row)),
            Phase::Save => c.capture(plan, row, &row.key_line),
            _ => Ok(Output::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pair_images_capture_and_verify_the_same_cell() {
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        for (path, axes) in [
            ("image", vec![]),
            ("players[i0].image", vec![("i0".into(), "8".into())]),
        ] {
            let row = plan.row(path, "Control", axes, Phase::Save).unwrap();
            let out = Pairs::default().step(&plan, &row, false).unwrap();
            assert_eq!(out.code.matches("UMSX_StockPosition47(").count(), 1);
            assert!(out.readback.contains(&row.key_line));
            assert!(out
                .readback
                .contains(&format!("    UMSX_CheckStock47(k,{path});")));
            assert_eq!(out.readback.len(), 2 + 2 * row.axes.len());
        }
    }

    #[test]
    fn pair_sites_use_project_syntax_even_with_a_cold_semantic_worker() {
        use ums_recovery::query::{Cache, Policy, Session};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let tools = crate::coverage::frontend(&root).unwrap();
        let mut worker = Session::new(tools.bundle("worker").unwrap(), false);
        let mut ast = Analysis {
            frontend: &tools,
            worker: &mut worker,
            cache: &Cache::default(),
            policy: Policy::Disabled,
        };
        let code = "int win; void Show() { win = DialogLastCreated(); }";
        let pairs = pair_history::Plans::from([("win".into(), ("missing".into(), 1))]);
        assert!(sites(&mut ast, code, &pairs).unwrap().is_empty());
        assert!(!worker.active());
    }

    #[test]
    fn publication_rebases_worker_offsets_without_touching_map_text() {
        let map = "// 🚀";
        let worker = "x=DialogLastCreated();";
        let pos = map.chars().count() + 1 + 2;
        let sites = pair_history::Sites::from([(
            "x".into(),
            (String::new(), pos, pos + "DialogLastCreated()".len()),
        )]);
        let (before, after) = publish_segments(map, worker, sites).unwrap();
        assert!(before.ends_with(map));
        assert_eq!(before.matches("int UMSF50_Publish(").count(), 1);
        assert!(after.starts_with("x=UMSF50_Publish("));
        assert_eq!(after.matches("DialogLastCreated").count(), 1);
        for (start, end) in [(0, pos), (pos, pos + 100)] {
            let sites = pair_history::Sites::from([("x".into(), (String::new(), start, end))]);
            assert!(publish_segments(map, worker, sites).is_err());
        }
    }

    #[test]
    fn publication_preserves_unicode_and_calls_the_getter_once() {
        let code = "// я🚀\nx=DialogLastCreated();";
        let start = code.split('D').next().unwrap().chars().count();
        let sites = pair_history::Sites::from([(
            "x".into(),
            (String::new(), start, start + "DialogLastCreated()".len()),
        )]);
        let (result, worker) = publish_segments(code, "", sites).unwrap();
        assert!(worker.is_empty());
        assert!(result.contains("// я🚀\nx=UMSF50_Publish("));
        assert!(result.ends_with(",x,DialogLastCreated());"));
        assert_eq!(result.matches("DialogLastCreated").count(), 1);
    }
}
