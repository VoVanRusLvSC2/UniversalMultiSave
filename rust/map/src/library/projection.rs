//! Project typed provider evidence from the same Recovery tree as the map.
//! Only the complete source pair can establish absence of destructive calls.
use super::{
    fields::{Evidence, Row},
    widgets::{self, Names},
};
use serde_json::Value;
use ums_recovery::{
    analysis::{objects::Clocks, Analysis},
    Failure,
};

fn decode<T: serde_core::de::DeserializeOwned>(v: Value) -> Result<T, Failure> {
    serde_json::from_value(v).map_err(|e| Failure::Query(e.to_string()))
}
fn optional<T: serde_core::de::DeserializeOwned + Default>(
    v: &Value,
    key: &str,
) -> Result<T, Failure> {
    match v.get(key) {
        Some(value) => decode(value.clone()),
        None => Ok(T::default()),
    }
}
fn valid(t: &Value) -> bool {
    t["errors"].as_array().is_some_and(Vec::is_empty)
}
fn calls(t: &Value, names: &[&str]) -> bool {
    t["calls"].as_array().is_none_or(|rows| {
        rows.iter()
            .any(|row| row[3].as_str().is_none_or(|name| names.contains(&name)))
    })
}
fn declarations(rows: &Value) -> Result<Vec<Row>, Failure> {
    type Declaration = (String, String, Vec<String>, Value);
    if rows.is_null() {
        return Ok(vec![]);
    }
    let rows: Vec<Declaration> = decode(rows.clone())?;
    Ok(rows
        .into_iter()
        .map(|(name, kind, dims, _)| (name, kind, dims.len()))
        .collect())
}
fn registration_names(facts: &Value) -> Result<Vec<String>, Failure> {
    let rows: Vec<Value> = optional(facts, "registrations")?;
    rows.into_iter().map(|row| decode(row[0].clone())).collect()
}

fn persistent(input: &mut Evidence, library: &Value, consumer: &Value) -> Result<(), Failure> {
    let ui = &library["widgets"];
    let caller = &consumer["widgets"];
    if !valid(library)
        || !valid(consumer)
        || !ui.is_object()
        || ui["all"] != false
        || ui["late"].as_array().is_none_or(|v| !v.is_empty())
        || caller
            .get("late")
            .is_some_and(|x| x.as_array().is_none_or(|v| !v.is_empty()))
        || calls(
            consumer,
            &[
                "DialogDestroy",
                "DialogControlDestroy",
                "DialogControlDestroyAll",
            ],
        )
        || calls(library, &["DialogControlDestroy"])
    {
        return Ok(());
    }
    let mut invalid: Names = optional(ui, "invalidWrites")?;
    invalid.extend(optional::<Names>(caller, "invalidWrites")?);
    invalid.extend(registration_names(caller)?);
    invalid.extend(optional::<Names>(library, "wholeRecords")?);
    invalid.extend(optional::<Names>(consumer, "wholeRecords")?);
    input.durable = widgets::persistent(
        optional(ui, "widgetOwners")?,
        registration_names(ui)?,
        invalid,
        optional(ui, "destroyed")?,
    );
    Ok(())
}

pub type LayoutRows = std::collections::BTreeMap<String, Vec<(Vec<String>, String, String)>>;

pub fn project(
    ast: &mut Analysis<'_>,
    provider: &super::provider::Provider<'_>,
    header: &str,
    input: &mut Evidence,
    widgets: bool,
    layouts: bool,
) -> Result<LayoutRows, Failure> {
    let mut recipes = LayoutRows::default();
    let script = provider.script;
    let code = provider.code;
    let library = ast.project_tree(script)?;
    input.header_lines = header.matches('\n').count() + 1;
    if valid(&library) {
        let state = &library["state"];
        input.declarations = declarations(&state["globals"])?
            .into_iter()
            .map(|(name, kind, _)| (name, kind))
            .collect();
        let records: Vec<(String, Value)> = optional(state, "records")?;
        for (name, members) in records {
            input.records.insert(name, declarations(&members)?);
        }
        let prefix = format!(
            "lib{}_gv_",
            input.library.strip_prefix("Lib").unwrap_or(&input.library)
        );
        if widgets && input.project {
            let fields = input
                .declarations
                .iter()
                .filter(|(name, ty)| {
                    // Field planning still distinguishes integer counters
                    // from GUI handles. Destructible controls without a proven
                    // constructor must surface as ExternalSkipped, never IDs.
                    name.starts_with(&prefix)
                        && matches!(ty.as_str(), "bool" | "playergroup" | "int")
                })
                .map(|(name, _)| name.clone())
                .collect();
            input
                .names
                .extend(ums_recovery::library_projection::worker_state(
                    &library,
                    script,
                    &input.names,
                    &fields,
                )?);
        }
        let clocks = input
            .names
            .iter()
            .filter(|n| {
                n.starts_with(&prefix) && input.declarations.get(*n).is_some_and(|ty| ty == "timer")
            })
            .cloned()
            .collect::<Vec<_>>();
        if !clocks.is_empty() {
            input.clock_sites =
                decode(ast.clocks(script.into(), code.into(), Clocks::Imported(clocks))?)?;
        }
        if widgets && library["widgets"].is_object() && provider.body.contains("DialogCreate") {
            let ui = &library["widgets"];
            input.retired = widgets::reasons(
                optional(ui, "widgetOwners")?,
                optional(ui, "widgetRetirements")?,
                header,
                provider.body,
                &input.library,
            );
            persistent(input, &library, &ast.project_tree(code)?)?;
        }
    }
    if layouts && provider.body.contains("DialogControlHookupStandard") {
        let combined = ast.project_tree(&format!("{script}\n{code}"))?;
        if valid(&combined) && !calls(&combined, &["DialogControlDestroyAll"]) {
            type Hooks = Vec<(String, Vec<(Vec<String>, String, String)>)>;
            let rows: Hooks = optional(&combined, "stockRecipes")?;
            input.blocked_records = optional(&combined, "wholeRecords")?;
            for (name, hooks) in rows {
                input.hooks.insert(
                    name.clone(),
                    hooks
                        .iter()
                        .map(|(indices, kind, _)| (!indices.is_empty(), kind.clone()))
                        .collect(),
                );
                recipes.insert(name, hooks);
            }
        }
    }
    Ok(recipes)
}

type Age = (String, String, usize, usize);

/// A timestamp is relative to the provider timer. A second consumer of
/// the raw value makes that conversion unsafe, even if it is read-only.
#[derive(Default)]
pub struct Ages {
    sources: std::collections::BTreeMap<String, String>,
    candidates: std::collections::BTreeMap<String, (String, String, usize, usize)>,
    recipes: std::collections::BTreeMap<String, (String, String, String, usize)>,
}

// ImportedClocks has already checked unique creation, the startup call graph
// and all references. Bind its single start to literal native arguments, and
// require every raw elapsed read to be accounted for by a projected age.
fn interval(
    script: &str,
    name: &str,
    sites: &[(String, usize)],
) -> Option<(String, String, usize)> {
    let mut at = None;
    for (op, line) in sites {
        match op.as_str() {
            "TimerStart" if at.is_none() => at = Some(*line),
            "TimerGetElapsed" => (),
            _ => return None,
        }
    }
    let line = at?;
    let tree = ums_galaxy::calls::Syntax::parse(script).ok()?;
    let mut found = None;
    for call in tree.calls("TimerStart") {
        if call.name != "TimerStart" || call.line != line {
            continue;
        }
        let args = tree.items[call.index + 2..call.after - 1]
            .iter()
            .map(|t| t.text)
            .collect::<Vec<_>>();
        let [target, ",", period, ",", "false", ",", domain @ ("c_timeReal" | "c_timeGame")] =
            args.as_slice()
        else {
            continue;
        };
        if *target != name {
            continue;
        }
        let value = period.parse::<f64>().ok()?;
        if found.is_some()
            || !period.bytes().all(|c| c.is_ascii_digit() || c == b'.')
            || !(value > 0.0 && value <= 524287.0)
            || (value * 16.0).fract() != 0.0
        {
            return None;
        }
        found = Some((period.to_string(), domain.to_string(), sites.len() - 1));
    }
    found
}
impl Ages {
    pub fn observe(
        &mut self,
        ast: &mut Analysis<'_>,
        input: &Evidence,
        script: String,
        code: &str,
    ) -> Result<(), Failure> {
        if !input.clock_sites.is_empty() {
            for (name, sites) in &input.clock_sites {
                if let Some((duration, clock, readers)) = interval(&script, name, sites) {
                    self.recipes.insert(
                        name.clone(),
                        (input.library.clone(), duration, clock, readers),
                    );
                }
            }
            let uses = input
                .clock_sites
                .iter()
                .map(|(key, sites)| {
                    (
                        key.clone(),
                        sites.iter().map(|(function, _)| function.clone()).collect(),
                    )
                })
                .collect();
            let rows: Vec<Age> =
                decode(ast.clocks(script.clone(), code.into(), Clocks::Ages(uses))?)?;
            let prefix = format!(
                "lib{}_gv_",
                input.library.strip_prefix("Lib").unwrap_or(&input.library)
            );
            for (name, timer, reads, writes) in rows {
                if name.starts_with(&prefix) && !input.names.contains(&name) {
                    self.candidates
                        .insert(name, (input.library.clone(), timer, reads, writes));
                }
            }
        }
        self.sources.insert(input.library.clone(), script);
        Ok(())
    }

    pub fn finish(
        self,
        decls: &mut ums_galaxy::inventory::project::Declarations,
        notes: &mut Vec<String>,
        clocks: &mut ums_galaxy::transfer::ProviderClocks,
    ) -> Result<widgets::ByName, Failure> {
        use ums_galaxy::declarations::{declarations, Detail};
        let timers: Names = decls
            .variables
            .iter()
            .filter(|(kind, _, _)| kind == "timer")
            .map(|(_, name, _)| name.clone())
            .collect();
        let mut result = widgets::ByName::new();
        let mut covered = std::collections::BTreeMap::<String, usize>::new();
        for (name, (lib, timer, reads, writes)) in self.candidates {
            if !timers.contains(&timer)
                || self
                    .sources
                    .iter()
                    .any(|(other, body)| *other != lib && body.contains(&name))
            {
                continue;
            }
            let source = &self.sources[&lib];
            let entries = declarations(source).map_err(Failure::InvalidPlan)?;
            let indices:Vec<_>=entries.iter().enumerate()
                .filter(|(_,decl)| decl.name==name)
                .filter(|(_,decl)| {
                    matches!(&decl.detail,Detail::Variable{kind:"fixed", dimensions} if dimensions.len()==1)
                })
                .map(|(index,_)| index).collect();
            if indices.len() != 1 {
                continue;
            }
            decls
                .append_selected(source, entries, &indices)
                .map_err(Failure::InvalidPlan)?;
            let path = format!("{name}[i0]");
            notes.push(format!(
                "ExternalClockAge50\tfixed\t{path}\t{timer}\t{reads}\t{writes}"
            ));
            *covered.entry(timer.clone()).or_default() += reads + writes;
            result.insert(path, timer);
        }
        for (timer, (owner, duration, domain, sites)) in self.recipes {
            if !timers.contains(&timer)
                || covered.get(&timer) != Some(&sites)
                || self.sources.iter().any(|(lib, text)| {
                    *lib != owner && (text.contains(&timer) || text.contains("TimerLastStarted"))
                })
            {
                continue;
            }
            clocks.insert(timer, (duration, domain));
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unmatched_raw_reads_and_foreign_consumers_keep_the_timer_unproven() {
        let project = |count, foreign: &str| {
            let mut ages = Ages::default();
            ages.sources.insert("Lib".into(), "fixed[2] stamps;".into());
            ages.sources.insert("Other".into(), foreign.into());
            ages.recipes.insert(
                "tick".into(),
                ("Lib".into(), "60.0".into(), "c_timeReal".into(), count),
            );
            ages.candidates
                .insert("stamps".into(), ("Lib".into(), "tick".into(), 1, 1));
            let mut decl = ums_galaxy::inventory::project::Declarations::default();
            decl.variables.push(("timer".into(), "tick".into(), vec![]));
            let mut clocks = Default::default();
            ages.finish(&mut decl, &mut vec![], &mut clocks).unwrap();
            clocks
        };
        assert!(project(2, "").contains_key("tick"));
        assert!(project(3, "").is_empty());
        assert!(project(2, "Use(tick);").is_empty());
        assert!(project(2, "Use(stamps);").is_empty());
    }

    #[test]
    fn provider_clock_needs_one_literal_start_and_only_epoch_consumers() {
        let sites = vec![("TimerStart".into(), 2), ("TimerGetElapsed".into(), 3)];
        let source = "// start\nTimerStart(t, 123.0, false, c_timeReal);\nx[i]=TimerGetElapsed(t);";
        assert_eq!(
            interval(source, "t", &sites),
            Some(("123.0".into(), "c_timeReal".into(), 1))
        );
        for bad in [
            source.replace("false", "true"),
            source.replace("123.0", "get()"),
            source.replace("c_timeReal", "mode"),
            source.replace("(t,", "(other,"),
        ] {
            assert!(interval(&bad, "t", &sites).is_none());
        }
        for name in [
            "TimerStart",
            "TimerRestart",
            "TimerPause",
            "TimerGetRemaining",
        ] {
            let mut bad = sites.clone();
            bad.push((name.into(), 4));
            assert!(interval(source, "t", &bad).is_none());
        }
    }

    #[test]
    fn ambiguous_parent_or_consumer_write_retires_dependent_widgets() {
        let library = json!({"errors":[],"calls":[],"widgets":{
            "all":false,"late":[],"registrations":[["panel"],["item"]],
            "widgetOwners":[["panel","Dialog","#1"],["item","Control","panel"]],
            "destroyed":[],"invalidWrites":[]
        }});
        let caller = json!({"errors":[],"calls":[]});
        let mut input = Evidence::default();
        persistent(&mut input, &library, &caller).unwrap();
        assert_eq!(input.durable["item"], "Control");
        for bad in [
            json!({"errors":[],"calls":[],"widgets":{"invalidWrites":["panel"]}}),
            json!({"errors":[],"calls":[[0,0,0,"DialogControlDestroy",[]]]}),
            json!({"errors":[],"calls":[],"widgets":{"late":[20]}}),
            json!({"errors":["parse failed"],"calls":[]}),
        ] {
            let mut input = Evidence::default();
            persistent(&mut input, &library, &bad).unwrap();
            assert!(input.durable.is_empty());
        }
    }

    #[test]
    fn recovery_declarations_preserve_dimensions_and_reject_invalid_shapes() {
        let rows = json!([
            ["lv_score", "int", ["4", "n"], 1],
            ["lv_elapsed", "fixed", [], 2]
        ]);
        assert_eq!(
            declarations(&rows).unwrap(),
            [
                ("lv_score".into(), "int".into(), 2),
                ("lv_elapsed".into(), "fixed".into(), 0)
            ]
        );
        assert!(declarations(&json!([["lv_score", "int", false, 2]])).is_err());
    }
}
