//! Plan the editable source and lifted workers as one unit. No mutations are
//! visible to the caller until ownership, source offsets and helpers agree.
use super::{sites, Analysis, Failure};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use ums_galaxy::vision::{
    anchors,
    hooks::{self, Site},
    proofs::Proof,
    Context, Mixed, Program, Registry,
};

pub struct Input {
    pub source: String,
    pub runtime: String,
    pub other: String,
    pub declarations: Option<String>,
    pub mixed: Mixed,
    pub named: HashMap<String, usize>,
    pub placed: Vec<Proof>,
}

pub struct Binding {
    pub source: String,
    pub runtime: String,
    pub program: Program,
}

impl Analysis<'_> {
    pub fn instrument_vision(
        &mut self,
        source: &str,
        playable: &HashSet<usize>,
        timed: Vec<Site>,
    ) -> Result<Option<String>, Failure> {
        if timed.is_empty() && !hooks::HOOKS.iter().any(|name| source.contains(name)) {
            return Ok(Some(source.into()));
        }
        let symbols = hooks::HOOKS.map(String::from);
        let Some(calls) = sites(self.calls(source.into(), symbols.to_vec(), false)?)? else {
            return Ok(None);
        };
        Ok(hooks::observe(source, calls, playable, timed))
    }

    pub fn bind_vision(
        &mut self,
        registry: &Registry,
        args: Input,
    ) -> Result<Option<Binding>, Failure> {
        let Input {
            source,
            runtime,
            other,
            declarations,
            mixed,
            named,
            placed,
        } = args;
        if other.contains("VisRevealer") {
            return Ok(None);
        }
        let table =
            source.contains("DataTableSetRevealer") || runtime.contains("DataTableSetRevealer");
        if table {
            let writes = sites(self.calls(
                format!("{source}\n{runtime}"),
                vec!["DataTableSetRevealer".into()],
                true,
            )?)?;
            if writes.is_none_or(|rows| rows.is_empty()) {
                return Ok(None);
            }
        }
        let ids = json!(registry.ids);
        let source_times = sites(self.vision(source.clone(), ids.clone(), false)?)?;
        let worker_times = sites(self.vision(runtime.clone(), ids.clone(), false)?)?;
        let (source_times, worker_times) = match (source_times, worker_times) {
            (Some(a), Some(b)) => (a, b),
            _ => (vec![], vec![]),
        };
        let timed = !source_times.is_empty() || !worker_times.is_empty();
        let mut map = HashSet::new();
        let mut workers = HashSet::new();
        if registry.fields.is_empty() && !table {
            let mut found = false;
            for (file, offsets) in [(&source, &mut map), (&runtime, &mut workers)] {
                let Some(rows) = sites(self.vision(file.clone(), ids.clone(), true)?)? else {
                    return Ok(None);
                };
                found |= !rows.is_empty();
                offsets.extend(
                    rows.into_iter()
                        .filter_map(|(pos, _, name)| (name == "RegionPlayableMap").then_some(pos)),
                );
            }
            if !found && !timed {
                return Ok(None);
            }
        }
        let playable = !map.is_empty() || !workers.is_empty();
        let Some(mut edited) = self.instrument_vision(&source, &map, source_times)? else {
            return Ok(None);
        };
        let Some(worker) = self.instrument_vision(&runtime, &workers, worker_times)? else {
            return Ok(None);
        };
        if !timed
            && !playable
            && ![&edited, &worker]
                .iter()
                .any(|s| s.contains("UMSR47_VisRevealerCreate"))
        {
            return Ok(None);
        }
        let namespace = format!(
            "{}{source}\n{runtime}",
            declarations.as_deref().unwrap_or_default()
        );
        let ctx = Context {
            namespace: &namespace,
            other: &other,
            table,
            timed,
            playable,
        };
        let Some(program) = registry
            .generate(&ctx, &named, &placed, &mixed)
            .map_err(Failure::Query)?
        else {
            return Ok(None);
        };
        let mut result = String::new();
        if declarations.is_some() {
            result.push_str(&program.header);
            result.push('\n');
        } else {
            let Some(pos) = anchors::include_end(&edited, false) else {
                return Ok(None);
            };
            edited.insert_str(pos, &format!("\n{}\n", program.header));
        }
        result.push_str(&program.state);
        result.push_str(&worker);
        Ok(Some(Binding {
            source: edited,
            runtime: result,
            program,
        }))
    }
}
