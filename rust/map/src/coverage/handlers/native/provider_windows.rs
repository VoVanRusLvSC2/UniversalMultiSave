//! Adopt only field publications verified in the installed library closure.
//! The caller's source is unchanged in the original editor map.
use super::{ui, Module};
use std::collections::{BTreeMap, HashSet};
use ums_galaxy::{
    frames::registrations::patch,
    keys::binding_key,
    tokens,
    transfer::{
        pipeline::{Pipeline, Program, Schedule},
        router::Router,
        Output, Phase,
    },
};
use ums_recovery::analysis::Analysis;

pub(crate) use ums_recovery::analysis::imports::ProviderWindow as Recipe;

pub(crate) fn resolve(
    ast: &mut Analysis<'_>,
    code: &str,
    scripts: Vec<(String, String)>,
    windows: Vec<String>,
) -> Result<Vec<Recipe>, String> {
    let source = std::iter::once(code.to_string())
        .chain(scripts.into_iter().map(|(_, s)| s))
        .collect::<Vec<_>>()
        .join("\n");
    if source.contains("UMSP51") || source.contains("umsp51") {
        return Ok(vec![]);
    }
    let rows = ast
        .provider_windows(&source, code, &windows)
        .map_err(|e| format!("{e:?}"))?;
    let mut seen = HashSet::new();
    if rows
        .iter()
        .any(|(path, ..)| !windows.contains(path) || !seen.insert(path))
    {
        return Err("Invalid external dialog proof".into());
    }
    Ok(rows)
}

#[derive(Default)]
pub(super) struct Linked {
    pub signatures: Vec<String>,
    pub readback: Vec<String>,
    windows: BTreeMap<String, String>,
}

fn symbol(path: &str) -> String {
    format!("UMSP51{}", binding_key(path, "Dialog"))
}

fn helper(recipe: &Recipe) -> String {
    let (field, entry, args, image) = recipe;
    include_str!("../../../../../../src/ums_scenario/galaxy/ProviderWindow51.galaxy")
        .replace("@field", field)
        .replace("@entry", entry)
        .replace("@args", &args.join(","))
        .replace("@key", &binding_key(field, "Dialog"))
        .replace("@width", &args[0])
        .replace("@height", &args[1])
        .replace("@anchor", &args[2])
        .replace("@dx", &args[3])
        .replace("@dy", &args[4])
        .replace("@modal", &args[5])
        .replace("@image", image)
}

impl Linked {
    pub(super) fn bind(
        m: &mut Module,
        schedule: &Schedule,
        ui: &ui::Routes,
    ) -> Result<Self, String> {
        let mut out = Self::default();
        if m.linking.provider_windows.is_empty() {
            return Ok(out);
        }
        let script = &m.output.runtime.frames.script;
        let items = tokens(script)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut edits = vec![];
        let mut prelude = String::new();
        for row in &m.linking.provider_windows {
            let (field, entry, ..) = row;
            if m.empty_ui["external"].get(field).and_then(|v| v.as_str()) != Some("Dialog")
                || ui.codec(m, field) != "external"
                || schedule.live.contains(field)
                || schedule.images.contains(field)
                || !schedule
                    .fields
                    .iter()
                    .any(|f| f.kind == "Dialog" && f.path == *field && f.axes.is_empty())
                || m.linking
                    .provider_windows
                    .iter()
                    .filter(|r| r.1 == *entry)
                    .count()
                    != 1
                || m.output.code.contains(entry)
            {
                continue;
            }
            let mut candidates = items.windows(4).filter(|x| {
                x[0].text == entry.as_str()
                    && x[1].text == "("
                    && x[2].text == ")"
                    && x[3].text == ";"
            });
            let Some(site) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some()
                || items.iter().filter(|t| t.text == entry.as_str()).count() != 1
                || !items
                    .iter()
                    .any(|t| t.text == "UMSX_DialogDestroyAll" && t.start < site[0].start)
            {
                continue;
            }
            let name = symbol(field);
            edits.push((site[0].start, site[0].end, format!("{name}Publish")));
            prelude.push_str(&helper(row));
            prelude.push('\n');
            out.signatures.push(format!("{row:?}"));
            out.readback
                .push(format!("    if (!{name}Window(3)) {{ return false; }}"));
            out.windows.insert(field.clone(), name);
        }
        if !edits.is_empty() {
            m.output.runtime.frames.script = prelude + &patch(script, edits)?;
        }
        Ok(out)
    }

    pub(super) fn configure(&self, router: &mut Router) {
        router.widgets.provider_windows.extend(self.windows.clone());
    }

    pub(super) fn verify(
        &self,
        pipeline: &Pipeline<'_>,
        body: &Program,
    ) -> Result<Vec<String>, String> {
        let mut report = vec![];
        for (field, symbol) in &self.windows {
            for (phase, id) in [(Phase::Save, 0), (Phase::Prepare, 2)] {
                let row = pipeline.plan.row(field, "Dialog", vec![], phase)?;
                let expected = Output {
                    code: format!("if (!{symbol}Window({id})) {{ return; }}"),
                    ..Default::default()
                };
                if !body.confirms(pipeline, &row, &expected)? {
                    return Err(format!("Missing {phase:?} provider dialog {field}"));
                }
            }
            if !body
                .checks
                .contains(&format!("    if (!{symbol}Window(1)) {{ return false; }}"))
                || !self
                    .readback
                    .contains(&format!("    if (!{symbol}Window(3)) {{ return false; }}"))
            {
                return Err(format!("Missing external dialog validation {field}"));
            }
            // Keep Partial until cross-stage rendering order and the actual
            // linked provider closure are independently confirmed.
            report.push(format!("Partial\tDialog\t{field}\tEpoch-bound provider window. Presence, recipe and seat visibility verified. Layer order pending."));
        }
        Ok(report)
    }
}
