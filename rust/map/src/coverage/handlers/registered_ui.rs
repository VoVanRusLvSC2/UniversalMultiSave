//! Single phase pipeline for factory-backed fields. Always generate checks
//! and the position/fade bindings from the same registered object.
use super::{
    dialog_families::{invalid, Inputs},
    Failure,
};
use std::collections::HashMap;
use ums_galaxy::{
    inventory::policy::Field,
    transfer::{
        registered::{fades::Fades, Target, Widget},
        registry::{
            factories::Factories,
            layout::declaration,
            subscriptions::{Origin, Owners},
        },
        router::{Route, Router},
        Names, Phase, Plan, Routes,
    },
};

pub(super) fn profiles(
    input: &Inputs<'_>,
    mut factories: Factories,
    origins: &HashMap<String, Origin>,
    notes: &mut Vec<String>,
) -> Result<HashMap<String, (String, u32)>, Failure> {
    let triggers: Vec<(String, String)> =
        serde_json::from_value(input.triggers["fixed"].clone()).map_err(invalid)?;
    factories.owners = Owners::from_triggers(&triggers.into_iter().collect::<Routes>())
        .with_player_bindings(
            input.triggers["report"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_str),
        );
    factories.emit = true;
    factories.sampling = true;
    let mut paths: Vec<_> = factories
        .scalar
        .keys()
        .chain(factories.rebuild.keys())
        .chain(factories.loops.keys())
        .cloned()
        .collect();
    paths.sort_unstable();
    paths.dedup();
    let mut profiles = HashMap::new();
    let bindings = &input.private.subscriptions.bindings;
    let mut resolved = factories.resolve(paths, origins, bindings);
    for (path, origin) in &input.private.cell_origins {
        if !factories.scalar.contains_key(path) || resolved.iter().any(|r| &r.path == path) {
            continue;
        }
        let local = HashMap::from([(declaration(path), origin.clone())]);
        resolved.extend(factories.resolve(vec![path.clone()], &local, bindings));
    }
    for p in resolved {
        notes.extend(p.report);
        notes.push(format!(
            "RegisteredControl49\tControl\t{}\t{}\t{}\t{}",
            p.path, p.parent, p.native, p.operations
        ));
        profiles.insert(p.path, (p.native, p.mask));
    }
    // A seat-specific listener may prevent a full binding proof. Keep the
    // typed per-seat caption/geometry checks, without promoting the verdict.
    for path in factories.loops.keys() {
        let key = declaration(path);
        if input.private.sparse_buttons.contains(&key) {
            profiles
                .entry(path.clone())
                .or_insert_with(|| ("c_triggerControlTypeButton".into(), 0));
        }
    }

    Ok(profiles)
}
pub(super) struct Transfers {
    router: Router,
    plan: Plan,
    fades: Fades,
    vacant: Routes,
}
impl Transfers {
    pub fn new(paths: Names, indexed: bool) -> Self {
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let mut router = Router::default();
        if indexed {
            router.widgets.rebuild = paths.clone();
        }
        router.widgets.observed = paths.clone();
        router.widgets.index = indexed;
        let fades = Fades {
            factories: paths,
            ..Default::default()
        };
        Self {
            plan,
            router,
            fades,
            vacant: Routes::new(),
        }
    }
    pub fn retained(
        paths: Names,
        isolated: Routes,
        vacant: Routes,
        slots: HashMap<String, ums_galaxy::transfer::registered::Slot>,
        borrowed: Names,
    ) -> Self {
        let mut out = Self::new(paths, false);
        out.loops(borrowed);
        out.router.widgets.isolated = isolated.keys().cloned().collect();
        out.fades = Fades {
            gaps: vacant
                .keys()
                .filter(|p| !slots.contains_key(*p))
                .cloned()
                .collect(),
            slots,
            isolated,
            observed: out.router.widgets.observed.clone(),
            ..Default::default()
        };
        out.vacant = vacant;
        out
    }
    pub fn loops(&mut self, borrowed: Names) {
        self.router.widgets.borrowed = borrowed;
        self.router.widgets.index = true;
    }
    pub fn emit(
        &self,
        f: &Field,
        notes: &mut Vec<String>,
        slot: Option<&ums_galaxy::transfer::registered::Slot>,
        widget: impl Fn(Phase) -> Widget,
    ) -> Result<Vec<String>, Failure> {
        let Self {
            router,
            plan,
            fades,
            vacant,
        } = self;
        let path = &f.path;
        let mut checks = vec![];
        let mut readback = vec![];
        let mut links = vec![];
        let mut step = vec![path.clone()];
        for phase in [Phase::Save, Phase::Prepare, Phase::Refresh] {
            let row = plan
                .row(path, &f.kind, f.axes.clone(), phase)
                .map_err(Failure::InvalidPlan)?;
            let (route, mut stmt) = router.route(plan, &row).map_err(Failure::InvalidPlan)?;
            if matches!(route, Route::Skip) && phase == Phase::Refresh {
                step.push(String::new());
                continue;
            }
            let mut lines = router
                .opening(plan, &row, &mut stmt)
                .map_err(Failure::InvalidPlan)?;
            checks.extend(stmt.checks);
            notes.extend(stmt.report);
            let code = match route {
                Route::Registered => {
                    let slot = slot.or_else(|| fades.slots.get(path));
                    let target =
                        if let Some(condition) = vacant.get(path).filter(|_| slot.is_none()) {
                            Target::Vacant(condition.clone())
                        } else if let Some(parent) = fades.isolated.get(path) {
                            Target::Isolated(parent.clone())
                        } else {
                            Target::Observed(Box::new(widget(phase)))
                        };
                    let out = target
                        .emit(&row, &row.key_line, slot)
                        .map_err(Failure::InvalidPlan)?;
                    checks.extend(out.checks);
                    readback.extend(out.readback);
                    links.extend(out.links);
                    notes.extend(out.report);
                    if let Some(condition) = vacant.get(path).filter(|_| slot.is_some()) {
                        // Mixed families keep the original per-index claims
                        // except where a concrete cell has an owned factory.
                        format!("if ({condition}) {{ {} }}", out.code)
                    } else {
                        out.code
                    }
                }
                Route::Native if phase == Phase::Refresh => stmt.code,
                _ => {
                    return Err(Failure::InvalidPlan(format!(
                        "Unexpected registered UI route for {path}"
                    )))
                }
            };
            lines.extend(row.finish(&code).map_err(Failure::InvalidPlan)?);
            step.push(lines.join("\n"));
        }
        step.extend([checks.join("\n"), readback.join("\n"), links.join("\n")]);
        if f.kind == "Control" && !fades.gaps.contains(path) {
            if fades.factories.contains(path) {
                notes.push(format!("OwnedPosition\tControl\t{path}"));
            }
            let (code, note) = fades.fragment(path, &f.axes).ok_or_else(|| {
                Failure::InvalidPlan(format!("Missing fade ownership for {path}"))
            })?;
            notes.push(note);
            step.push(code);
        } else {
            step.push(String::new())
        }
        Ok(step)
    }
}
