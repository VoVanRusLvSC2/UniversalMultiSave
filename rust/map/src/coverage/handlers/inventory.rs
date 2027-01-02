//! Resolve handle lifetimes and startup event ownership against the same
//! declaration set as the wait compiler. These are inputs to field selection,
//! not verdicts about which properties have a working round trip.
use super::{Analysis, Failure, Manifest};
use crate::gui::storage::State;
use serde_json::{json, Value};
use ums_galaxy::{
    events::rewind::Listener,
    handles::{Evidence, Lifetime},
    inventory::{
        domains::{Domains, Members},
        policy::{Declarations, Field},
    },
    storage,
    transfer::{Names, Routes},
};
use ums_recovery::analysis::{objects::Objects, triggers::Startup};

pub struct Inventory {
    pub dialogs: Value,
    pub empty: Routes,
    pub reset: Routes,
    pub stock: Names,
    pub(super) layouts: super::layouts::Facts,
    pub dormant: ums_galaxy::inventory::widget_sites::lifetime::Handles,
    pub domains: Domains,
    pub handles: Evidence,
    pub lifetime: Lifetime,
    pub checked_boards: Names,
    pub member_goals: Value,
    pub dispatch: std::collections::HashMap<String, Vec<String>>,
    pub tables: Value,
    pub user_data: Value,
    pub factories: Value,
    pub startup: Value,
    pub windows: ums_recovery::analysis::windows::Windows,
    pub timer_bindings: super::timers::Bound,
}

fn sorted<T: Ord>(values: impl Iterator<Item = T>) -> Vec<T> {
    let mut result = values.collect::<Vec<_>>();
    result.sort();
    result
}

impl Inventory {
    /// Decide whether an integer can be a portable value before any pass
    /// attempts to lower it as a control, trigger dependency or scalar.
    pub fn declarations(&self, pins: &Routes) -> Declarations {
        Declarations {
            expanded: true,
            exports: self.domains.exports.clone(),
            pins: pins.clone(),
            unused: self.domains.unused.clone(),
            stock: self.stock.clone(),
            hints: self
                .handles
                .hints
                .iter()
                .map(|(k, v)| (k.clone(), v.to_string()))
                .collect(),
            ..Default::default()
        }
    }

    pub fn artifact(&self) -> Value {
        let d = &self.domains;
        let life = &self.lifetime;
        json!({
            "hints":self.handles.hints,"stock":sorted(self.stock.iter()),
            "sentinels":{"dormant":self.dormant.dormant,"vacant":self.dormant.vacant,
                "readers":self.dormant.readers,"unused":sorted(self.dormant.unused.iter())},
            "boards":sorted(self.handles.boards.iter()),
            "dialogBuilders":self.dialogs,
            "checkedBoards":sorted(self.checked_boards.iter()),
            "unitFields":sorted(d.units.iter()),
            "timerFields":sorted(d.timers.iter()),
            "timerWindows":{
                "recipes":self.windows.recipes,"origins":self.windows.origins,
                "records":self.windows.records,"direct":self.windows.direct,
                "privateTimers":sorted(self.windows.timers.iter()),
                "retired":sorted(self.windows.retired.iter()),"checked":self.windows.checked,
                "idle":self.windows.idle,"clocks":self.timer_bindings.clocks,
                "layouts":self.timer_bindings.layouts,
            },
            "clockReads":self.timer_bindings.reads,
            "rejectedTimerListeners":self.timer_bindings.rejected,
            "unusedMembers":sorted(d.unused.iter()),
            "destroyed":sorted(life.destroyed.iter()),
            "destroyedAll":sorted(life.destroyed_all.iter()),
            "retiredTriggers":sorted(life.retired_triggers.iter()),
            "singleUse":sorted(life.single_use.iter()),
            "objectives":sorted(life.objectives.iter()),
            "memberObjectives":self.member_goals,
            "userData":self.user_data,"tables":self.tables,"factories":self.factories,"startup":self.startup,
        })
    }
}

pub(super) struct Inputs<'a> {
    pub labels: &'a ums_galaxy::frames::scroll::Claims,
    pub dormant: ums_galaxy::inventory::widget_sites::lifetime::Handles,
    pub original: &'a str,
    pub folder: &'a std::path::Path,
    pub layouts: Names,
    pub fields: &'a [storage::Field],
    pub state: &'a State,
    pub actions: &'a Names,
    pub included: &'a Names,
    pub excluded: Names,
    pub refs: &'a Manifest,
    pub placed: &'a [Listener],
    pub clocks: Vec<String>,
    pub screens: Vec<String>,
    pub interval: &'a mut Option<ums_galaxy::events::countdown::Countdown>,
}

fn names(value: Value) -> Result<Names, Failure> {
    serde_json::from_value(value).map_err(|e| Failure::Query(e.to_string()))
}

impl Inputs<'_> {
    pub fn collect(self, ast: &mut Analysis) -> Result<Inventory, Failure> {
        let mut handles = Evidence::default();
        let storage = &self.state.plan.storage;
        let mut lifetime = handles
            .collect_map(self.original, &storage.roots)
            .map_err(Failure::InvalidPlan)?;
        handles.hints.extend(self.state.hints.clone());
        let mut checked_boards = Names::new();
        if !handles.boards.is_empty() || handles.creates_board {
            checked_boards = names(ast.objects(self.original.into(), Objects::PrivateBoards)?)?;
            checked_boards
                .retain(|name| handles.boards.contains(name) && !self.excluded.contains(name));
        }
        let families = if handles.boards.iter().any(|name| name.contains("[]")) {
            names(ast.objects(
                self.original.into(),
                Objects::BoardFamilies(sorted(self.excluded.into_iter())),
            )?)?
        } else {
            Names::new()
        };
        lifetime.objectives.extend(names(
            ast.objects(self.original.into(), Objects::OwnedObjectives)?,
        )?);
        let member_goals = ast.objects(
            self.original.into(),
            Objects::ObjectiveMembers(sorted(self.included.iter().cloned())),
        )?;
        for entry in member_goals
            .as_array()
            .ok_or_else(|| Failure::Query("Missing objective members".into()))?
        {
            let key = entry[0]
                .as_str()
                .ok_or_else(|| Failure::Query("Invalid member objective".into()))?;
            lifetime.objectives.insert(key.into());
        }
        let mut domains = Domains::default();
        for (script, rows) in [(false, self.fields), (true, storage.fields.as_slice())] {
            for (path, kind, axes) in rows {
                domains.include(
                    Field {
                        path: path.clone(),
                        kind: kind.clone(),
                        axes: axes.clone(),
                    },
                    script,
                    &storage.roots,
                );
            }
        }
        let mut dispatch = std::collections::HashMap::new();
        let mut linked_unused = Default::default();
        let mut layouts = super::layouts::Facts::default();
        let mut stock = self.layouts;
        stock.retain(|p| {
            !self
                .state
                .plan
                .local
                .contains(ums_galaxy::inventory::domains::root(p))
        });
        let mut empty = Routes::new();
        let mut reset = Routes::new();
        let mut dialogs;
        let members = {
            let mut tree = ast.project_tree(self.original)?;
            dialogs = ast.dialog_builders(self.original, &tree, self.included, self.labels)?;
            for key in [
                "activeCaptions",
                "startupEdges",
                "sharedStartup",
                "functions",
                "wholeRecords",
            ] {
                dialogs[key] = tree[key].clone();
            }
            if self.original.contains("PlayerGroupNextPlayer")
                && tree["errors"].as_array().is_some_and(Vec::is_empty)
            {
                for key in [
                    "sharedUI",
                    "sharedFactories",
                    "sharedUses",
                    "sharedChecks",
                    "attachedButtons",
                    "sharedComparisons",
                    "triggers",
                ] {
                    if let Some(value) = tree.get(key) {
                        dialogs[key] = value.clone();
                    }
                }
            }
            if tree["errors"].as_array().is_some_and(Vec::is_empty) {
                for (key, target) in [
                    ("emptyHandles", &mut empty),
                    ("resetOnlyMembers", &mut reset),
                ] {
                    if let Some(data) = tree.get_mut(key) {
                        let entries: Vec<(String, String)> = serde_json::from_value(data.take())
                            .map_err(|e| Failure::Query(format!("Invalid {key}: {e}")))?;
                        for (name, kind) in entries {
                            if !self
                                .included
                                .contains(ums_galaxy::inventory::domains::root(&name))
                            {
                                target.insert(name, kind);
                            }
                        }
                    }
                }
                layouts = super::layouts::Facts::read(&tree).map_err(Failure::Query)?;
                stock.extend(layouts.rules.keys().cloned());
                if !self.dormant.unused.is_empty()
                    && self.original.contains("libNtve_gf_DisplayScreenButton")
                {
                    // Recovery can omit widget facts when the linked source
                    // has no dialog declarations. No evidence means no exemption.
                    if let Some(actions) = tree
                        .get_mut("widgets")
                        .and_then(|w| w.get_mut("unusedActions"))
                    {
                        linked_unused = serde_json::from_value(actions.take())
                            .map_err(|e| Failure::Query(e.to_string()))?;
                    }
                }
                if let Some(rows) = tree["state"].get("dispatch") {
                    let entries: Vec<(String, Vec<String>)> = serde_json::from_value(rows.clone())
                        .map_err(|e| Failure::Query(e.to_string()))?;
                    dispatch.extend(entries);
                }
                // Transfer the linked AST only after the layout and dormant passes.
                dialogs["ownerLazy"] = tree["lazy"].take();
                dialogs["ownerGlobals"] = tree["state"]["globals"].take();
                dialogs["widgets"] = tree["widgets"].take();
                let mut read = |key: &str| {
                    tree.get_mut(key)
                        .map(|v| names(v.take()))
                        .unwrap_or_else(|| Ok(Names::new()))
                };
                Members {
                    unused: read("unusedMembers")?,
                    escaped: read("wholeRecords")?,
                }
            } else {
                Members::default()
            }
        };
        layouts.destroys_all = ast.destroys_all_controls(self.original)?;
        domains.resolve(&members, self.included, &handles.boards, &families);
        checked_boards.extend(domains.retiring.iter().cloned());
        let factories = ast.factories(self.original.into(), self.clocks.clone())?;
        if let Some(p) = self.interval.as_ref() {
            let proof = ast.startup(
                p.source.clone(),
                Startup {
                    timers: sorted(domains.timers.iter().cloned()),
                    observe_timers: true,
                    ..Default::default()
                },
            )?;
            if !p.clocks.iter().all(|clock| {
                proof["timers"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|name| name == clock))
            }) {
                *self.interval = None;
            }
        }
        let ids = |values: &[i32]| values.iter().copied().map(i64::from).collect();
        let startup = ast.startup(
            self.interval
                .as_ref()
                .map_or_else(|| self.original.into(), |p| p.source.clone()),
            Startup {
                clocks: self.clocks,
                regions: ids(&self.refs.regions.ids),
                points: ids(&self.refs.points),
                names: self.refs.regions.labels.clone(),
                units: ids(&self.refs.units),
                variable_units: true,
                timers: sorted(domains.timers.iter().cloned()),
                listeners: self.placed.to_vec(),
                screens: self.screens,
                unused: sorted(self.dormant.unused.iter().cloned()),
                linked_unused,
                observe_timers: true,
                observe_ranges: true,
                observe_players: true,
                observe_event_player: !self.included.contains("EventPlayer"),
                observe_bounds: true,
                filters: true,
                ..Default::default()
            },
        )?;
        let windows = ast.timer_windows(self.original, self.included, self.actions)?;
        Ok(Inventory {
            dialogs,
            empty,
            reset,
            stock,
            layouts,
            dormant: self.dormant,
            dispatch,
            windows,
            timer_bindings: Default::default(),
            domains,
            handles,
            lifetime,
            checked_boards,
            member_goals,
            user_data: user_data(ast, self.original, self.folder)?,
            tables: ast.tables(self.original.into())?,
            factories,
            startup,
        })
    }
}

fn user_data(ast: &mut Analysis, source: &str, folder: &std::path::Path) -> Result<Value, Failure> {
    use ums_galaxy::transfer::{modules::Helpers, user_fields::calls};
    let (fields, mut report) = crate::user_fields::select(ast, source, Some(folder))?;
    let helpers = Helpers {
        user: fields.clone(),
        ..Default::default()
    }
    .emit();
    report.extend(helpers.report);
    Ok(
        json!({"fields": fields, "report": report, "helpers": helpers.lines,
        "save": calls(&fields,0), "check": calls(&fields,1), "restore": calls(&fields,2)}),
    )
}
