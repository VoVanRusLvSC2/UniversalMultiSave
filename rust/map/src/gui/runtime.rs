//! Finalize a set of compiled workers in one transaction. Inferred UI bindings
//! only escape after Recovery and the assembled dispatcher agree on the code.
use crate::references;
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::{
    frames::{
        handoff::stage,
        publish::{self, Inputs, Screen, Scroll, Sites},
        Input,
    },
    inventory::region_keys::Keys,
};
use ums_recovery::{
    analysis::{compile::Validator, Analysis},
    Failure,
};

pub struct Dispatch {
    pub code: String,
    pub local: String,
    pub evidence: Inputs,
    pub screens: HashMap<u32, Screen>,
    pub declarations: Vec<String>,
    pub guarded: bool,
    pub callbacks: Vec<String>,
}

pub struct Runtime {
    pub input: Input,
    pub plans: stage::Plans,
    pub overlays: BTreeMap<u32, String>,
    pub regions: Option<Keys>,
    pub checks: Vec<Scroll>,
}

pub struct Published {
    /// Final dispatch inventory includes extra startup and library workers.
    pub workers: Vec<(u32, String, u32)>,
    pub script: String,
    pub notes: Vec<String>,
    pub screen: Option<String>,
    pub sites: Sites,
}

impl Runtime {
    fn references(&mut self) -> Result<(), Failure> {
        let uses = |kind: &str| {
            self.input
                .workers
                .iter()
                .any(|w| w.4.iter().any(|(name, _)| name == kind))
        };
        if uses("region") {
            self.input.regions = self
                .regions
                .as_ref()
                .ok_or_else(|| Failure::InvalidPlan("Missing frame region namespace".into()))?
                .waits();
        }
        if uses("doodad") && !self.input.doodads.is_empty() {
            let ids = self
                .input
                .doodads
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>();
            let template =
                include_str!("../../../../src/ums_scenario/galaxy/DoodadReference.galaxy");
            self.input.doodad_module =
                references::definition(&template.replace("\r\n", "\n"), "doodad", &ids)
                    .map_err(Failure::InvalidPlan)?;
        }
        Ok(())
    }

    fn ui(
        &mut self,
        ast: &mut Analysis<'_>,
        screens: HashMap<u32, Screen>,
        notes: &mut Vec<String>,
    ) -> Result<Option<String>, Failure> {
        let workers = self
            .input
            .workers
            .iter()
            .filter(|w| {
                self.overlays.contains_key(&w.0)
                    || screens.contains_key(&w.0)
                    || w.2.contains("CreateDialogItemImage")
            })
            .map(|w| (w.0, w.2.clone()))
            .collect();
        let (active, screen, review) =
            ast.frame_ui(workers, self.input.overlay_slots.clone(), screens)?;
        let live: HashSet<_> = active.into_iter().collect();
        self.input
            .overlay_slots
            .retain(|(owner, _)| live.contains(owner));
        self.overlays.retain(|owner, _| live.contains(owner));
        notes.extend(review);
        Ok(screen.map(|(callback, code)| {
            self.input.screen = code;
            callback
        }))
    }

    pub fn emit(
        mut self,
        ast: &mut Analysis<'_>,
        mut dispatch: Option<Dispatch>,
    ) -> Result<Published, Failure> {
        let mut notes = vec![];
        let mut screen = None;
        let mut sites = Sites::new();
        if let Some(d) = dispatch.as_mut() {
            self.input.independent =
                publish::independent(&d.code, &d.local).map_err(Failure::InvalidPlan)?;
            let workers = self
                .input
                .workers
                .iter()
                .map(|(owner, name, _, _, widths)| {
                    (
                        *owner,
                        name.clone(),
                        widths
                            .iter()
                            .map(|(kind, n)| (kind.clone(), *n as usize))
                            .collect(),
                    )
                })
                .collect();
            let proof = d.evidence.committed(workers);
            self.checks = proof.checks;
            sites = proof.sites;
            notes.extend(proof.notes);
            screen = self.ui(ast, std::mem::take(&mut d.screens), &mut notes)?;
        }
        self.references()?;
        self.input.scroll = !self.checks.is_empty();
        let workers = self
            .input
            .workers
            .iter()
            .map(|w| (w.0, w.1.clone(), w.3))
            .collect();
        let (mut script, entries, windows) = ast.runtime(self.input, self.plans, self.overlays)?;
        Validator::default().check(ast, &script)?;
        notes.extend(windows);
        for (owner, cell, field, steps) in self.checks {
            let pcs = steps
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(",");
            notes.push(format!("ScrollSlot50\t{owner}\t{cell}\t{field}\t{pcs}"));
        }
        for entry in entries {
            script.push('\n');
            script.push_str(&entry)
        }
        if let Some(d) = dispatch {
            script = publish::finish(d.declarations, script, d.guarded, d.callbacks)
                .map_err(Failure::InvalidPlan)?;
        }
        Ok(Published {
            workers,
            script,
            notes,
            screen,
            sites,
        })
    }
}

/// Startup actions and recursive helpers share the same owner namespace as
/// registered map callbacks. Never overwrite an earlier worker on collision.
#[derive(Default)]
pub struct Extras {
    pub workers: Vec<ums_galaxy::schema::Worker>,
    pub install: Vec<String>,
    pub callbacks: Vec<String>,
    pub notes: Vec<String>,
}

pub fn extras(
    mut occupied: HashSet<u32>,
    entries: Vec<super::workers::Worker>,
) -> Result<Extras, String> {
    let mut result = Extras::default();
    for (owner, name, body, count, widths, args) in entries {
        if !(1..=ums_galaxy::frames::MAX_OWNERS).contains(&owner) || !occupied.insert(owner) {
            return Err(format!("Invalid or duplicate extra frame owner {owner}"));
        }
        let (install, callback, notes) =
            ums_galaxy::frames::gui::extra(owner, &name, args.as_deref(), count, &body);
        result.workers.push(schema_worker(
            owner,
            format!("uwMap[{owner}]"),
            body,
            count,
            widths,
        )?);
        result.install.extend(install);
        result.callbacks.push(callback);
        result.notes.extend(notes);
    }
    Ok(result)
}

pub(super) fn schema_worker(
    owner: u32,
    name: String,
    body: String,
    count: usize,
    widths: ums_galaxy::frames::allocation::Counts,
) -> Result<ums_galaxy::schema::Worker, String> {
    let widths = widths
        .into_iter()
        .map(|(kind, n)| u32::try_from(n).map(|n| (kind, n)))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| format!("Invalid frame width for {owner}"))?;
    Ok((
        owner,
        name,
        body,
        u32::try_from(count).map_err(|_| format!("Invalid step count for {owner}"))?,
        widths,
    ))
}
