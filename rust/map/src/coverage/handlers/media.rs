//! Journal the owning actor provider before collecting event facts. Runtime
//! actor IDs, film slots and objective handles need different replay rules.
use super::{expanded, inventory::Inventory, replace_include, Analysis, Failure};
use serde_json::{json, Value};
use ums_galaxy::{
    inventory::{
        lifetime::{Handles, Storage},
        policy::{Declarations, Field, Widgets},
    },
    presentation::actors::Update,
    storage,
    transfer::{registry::layout::declaration, router::Router, Names, Plan, Routes},
};

mod films;
pub(super) use films::objectives;
pub(super) use films::vacant;

pub(super) struct Sources<'a> {
    pub original: &'a str,
    pub fields: &'a [storage::Field],
    pub sizes: Vec<(String, i32)>,
    pub repaint: &'a str,
    pub transferred: Names,
}

#[derive(Default)]
pub(super) struct Owners {
    table_journal: bool,
    proven: Names,
    conditional: Names,
    repaint: Names,
    transferred: Names,
}

impl Sources<'_> {
    pub fn observe(
        self,
        ast: &mut Analysis,
        out: &mut expanded::Output,
        includes: &mut [(String, String)],
    ) -> Result<Owners, Failure> {
        let runtime = &mut out.runtime.frames.script;
        let sources = || {
            includes
                .iter()
                .map(|(_, text)| text.clone())
                .collect::<Vec<_>>()
        };
        let mut owners = Owners {
            transferred: self.transferred,
            ..Default::default()
        };
        if !includes.is_empty() {
            let paths = self
                .fields
                .iter()
                .filter(|(path, kind, _)| kind == "actor" && !owners.transferred.contains(path))
                .map(|(p, _, _)| p.clone())
                .collect();
            if let Some((index, update)) = ast.include_actors(sources(), runtime.clone(), paths)? {
                let body = owners.install(runtime, update);
                replace_include(includes, &mut out.files, index, body)?;
            }
        }
        // A live library journal has priority over the map provider. Repaint
        // exclusions are resolved in Recovery against the actual lowered code.
        if !owners.table_journal
            && owners.proven.is_empty()
            && owners.conditional.is_empty()
            && (self.original.contains("libNtve_gf_ActorLastCreated")
                || self.original.contains("ActorFromDoodad"))
        {
            let files = includes
                .iter()
                .map(|(_, text)| text.clone())
                .collect::<Vec<_>>();
            if let Some(update) = ast.map_actors(
                &files,
                out.code.clone(),
                runtime.clone(),
                self.original,
                self.sizes,
                self.repaint,
            )? {
                out.code = owners.install(runtime, update);
            }
        }
        if !self.repaint.is_empty() {
            owners.repaint = ums_galaxy::markers::owners::Inputs {
                original: self.original,
                transformed: &format!("{}\n{runtime}", out.code),
                repaint: self.repaint,
                ..Default::default()
            }
            .classify(Names::new())
            .owners
            .into_keys()
            .collect();
        }
        Ok(owners)
    }
}

impl Owners {
    fn install(&mut self, runtime: &mut String, update: Update) -> String {
        self.table_journal |= update.table_journal;
        self.proven.extend(update.proven);
        self.conditional.extend(update.conditional);
        *runtime = update.runtime;
        update.source
    }

    pub fn compile(
        self,
        fields: Vec<Field>,
        inventory: &Inventory,
        declarations: &Declarations,
        includes: &Names,
        mut reset: Routes,
        film_fields: Option<Names>,
        empty_goals: Names,
    ) -> Result<Value, Failure> {
        let cinema = film_fields.is_some();
        let empty_films = film_fields.unwrap_or_default();
        reset.extend(inventory.reset.clone());
        let lifetime = Handles {
            empty: inventory.empty.clone(),
            reset,
            ..Default::default()
        };
        let widgets = Widgets {
            include_names: includes.clone(),
            ..Default::default()
        };
        let mut plan = Plan {
            expanded: true,
            goals: inventory.lifetime.objectives.clone(),
            destroyed_all: inventory
                .lifetime
                .destroyed_all
                .iter()
                .map(|t| (*t).to_owned())
                .collect(),
            visual_paths: self.proven.union(&self.conditional).cloned().collect(),
            ..Default::default()
        };
        for member in inventory
            .member_goals
            .as_array()
            .ok_or_else(|| Failure::Query("Missing member objectives".into()))?
        {
            plan.member_goals.insert(
                member[0]
                    .as_str()
                    .ok_or_else(|| Failure::Query("Invalid member objective".into()))?
                    .into(),
            );
        }
        let mut rows = vec![];
        let mut deferred = vec![];
        let mut absent_notes = std::collections::BTreeMap::new();
        let mut repaint = Names::new();
        for field in fields {
            let kind = &field.kind;
            let family = declaration(&field.path);
            match kind.as_str() {
                "Objective"
                    if empty_goals.contains(&field.path)
                        && !includes
                            .contains(ums_galaxy::inventory::domains::root(&field.path))
                        && !plan.goals.contains(&field.path)
                        && !plan.member_goals.contains(&family) =>
                {
                    plan.absent.insert(field.path.clone());
                    absent_notes.insert(field.path.clone(),vec![format!(
                        "Supported\tObjective\t{}\tInvariant c_invalidObjectiveId in source and emitted code. Bank marker, preflight and restore readback.",field.path
                    )]);
                }
                "actor" if self.transferred.contains(&field.path) => {
                    if !field.axes.is_empty()
                        || self.repaint.contains(&family)
                        || plan.visual_paths.contains(&family)
                    {
                        return Err(Failure::InvalidPlan(format!(
                            "Ambiguous invocation ownership for {family}"
                        )));
                    }
                    continue;
                }
                "actor" if self.repaint.contains(&family) => {
                    if plan.visual_paths.contains(&family) {
                        return Err(Failure::InvalidPlan(format!(
                            "Two actor owners for {family}"
                        )));
                    }
                    repaint.insert(field.path.clone());
                    continue;
                }
                "actor" if !plan.visual_paths.contains(&family) => {
                    deferred.push((field.path.clone(), "No independent actor journal"));
                    continue;
                }
                "Cutscene" if !cinema => {
                    deferred.push((field.path.clone(), "No film runtime"));
                    continue;
                }
                "Cutscene"
                    if empty_films.contains(&field.path)
                        && !includes
                            .contains(ums_galaxy::inventory::domains::root(&field.path)) =>
                {
                    plan.absent.insert(field.path.clone());
                    absent_notes.insert(field.path.clone(), vec![format!(
                        "Supported\tCutscene\t{}\tAST invariant c_cutsceneNone. Explicit bank marker, preflight and restore readback.", field.path
                    )]);
                }
                "sound" => {
                    if let Some(proof) = lifetime
                        .select(declarations, &widgets, &field, kind, false)
                        .filter(|d| d.storage == Storage::Absent)
                    {
                        plan.absent.insert(field.path.clone());
                        absent_notes.insert(field.path.clone(), proof.notes);
                    }
                }
                "actor" | "Cutscene" | "Objective" => {}
                _ => {
                    return Err(Failure::InvalidPlan(format!(
                        "Invalid presentation kind {kind}"
                    )))
                }
            }
            rows.push(field);
        }
        let router = Router {
            visuals: !plan.visual_paths.is_empty(),
            cinema,
            ..Default::default()
        };
        let types = rows
            .iter()
            .map(|r| (r.path.clone(), r.kind.clone()))
            .collect::<std::collections::BTreeMap<_, _>>();
        if types.len() != rows.len() {
            return Err(Failure::InvalidPlan("Duplicate media transfer".into()));
        }
        let steps = super::values::steps(rows, &plan, &router).map_err(Failure::InvalidPlan)?;
        let sorted = |names: Names| names.into_iter().collect::<std::collections::BTreeSet<_>>();
        Ok(
            json!({"types":types,"steps":steps,"transferred":sorted(self.transferred),"repaint":sorted(repaint),"absent":sorted(plan.absent),"absentNotes":absent_notes,"actorTable":self.table_journal,"actors":sorted(self.proven),"conditional":sorted(self.conditional),"deferred":deferred}),
        )
    }
}
