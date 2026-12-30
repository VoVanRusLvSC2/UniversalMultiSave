//! Trigger bindings are selected from Recovery's proven factories and events.
//! Construct the unit slot index first so forward references are independent
//! of source order. Never publish a subset of a callback's target set.
use super::policy::Field;
use crate::keys::binding_key;
use crate::transfer::{registry::layout::declaration, Names, Routes};
use std::collections::HashMap;

#[derive(Default)]
pub struct UnitSlots<'a>(HashMap<String, Option<&'a Field>>);

impl<'a> UnitSlots<'a> {
    pub fn insert(&mut self, field: &'a Field) {
        self.0
            .entry(declaration(&field.path))
            .and_modify(|slot| *slot = None)
            .or_insert(Some(field));
    }

    fn key(&self, path: &str) -> Option<String> {
        let field = self.0.get(&declaration(path))?.as_ref()?;
        let mut result = binding_key(&field.path, "unit");
        let mut rest = path;
        for (_, limit) in &field.axes {
            let (_, index) = rest.split_once('[')?;
            let (literal, tail) = index.split_once(']')?;
            if !literal.bytes().all(|b| b.is_ascii_digit())
                || (literal.len() > 1 && literal.starts_with('0'))
                || literal.parse::<u32>().ok()? >= limit.parse::<u32>().ok()?
            {
                return None;
            }
            result.push('_');
            result.push_str(literal);
            rest = tail;
        }
        (!rest.contains(['[', ']'])).then_some(result)
    }
}

#[derive(Default)]
pub struct Startup {
    pub callback: String,
    pub events: Vec<String>,
    pub units: Vec<String>,
    pub placed: Vec<Placed>,
}
pub struct Placed {
    pub event: String,
    pub target: String,
    pub id: String,
    pub center: bool,
}

pub enum Input {
    Named { size: String, digest: String },
    Unit(String),
    Key(String),
}
pub struct Observed {
    pub number: String,
    pub owner: String,
    pub operand: Input,
}

#[derive(Default)]
pub struct Subscriptions {
    pub workers: HashMap<String, (String, Option<String>)>,
    pub persistent: HashMap<String, Startup>,
    pub factories: Routes,
    pub clocks: Routes,
    pub filters: HashMap<String, Vec<String>>,
    pub ranges: HashMap<String, Vec<String>>,
    pub regions: HashMap<String, (String, String)>,
    pub players: HashMap<String, Vec<Vec<String>>>,
    pub shared: Names,
    pub delivery: HashMap<String, crate::transfer::listeners::order::Delivery>,
    pub circles: Names,
    pub loops: Routes,
    /// External owners whose effect dependencies and emitted continuation
    /// were checked against this exact frame and callback.
    pub closed: HashMap<String, (u32, String)>,
    pub waits: Routes,
    pub modes: Routes,
    pub observed: HashMap<String, Vec<Observed>>,
    pub region_ids: Vec<String>,
    pub destroyed: Names,
}

#[derive(Debug, PartialEq)]
pub enum Binding {
    Immediate(String),
    Fixed(String),
    Tick(String),
    Factory(String),
    Unresolved,
    Destroyed,
}
#[derive(Debug)]
pub struct Plan {
    pub binding: Binding,
    pub notes: Vec<String>,
    pub targets: Routes,
}
impl Plan {
    fn new(binding: Binding, notes: Vec<String>) -> Self {
        Self {
            binding,
            notes,
            targets: Routes::new(),
        }
    }
}
fn verdict(path: &str, mode: &str, detail: &str) -> String {
    format!("{mode}\ttrigger\t{path}\t{detail}")
}

impl Subscriptions {
    pub fn select(
        &self,
        field: &Field,
        expanded: bool,
        exported: bool,
        units: &UnitSlots<'_>,
    ) -> Result<Option<Plan>, String> {
        let path = field.path.as_str();
        if field.axes.is_empty() {
            if expanded {
                if let Some((callback, worker)) = self.workers.get(path) {
                    let plan = if let Some(worker) = worker {
                        let detail=format!("Private eventless worker {worker}. Callback checked on save and restore, flags and counters registered");
                        Plan::new(
                            Binding::Fixed(callback.clone()),
                            vec![
                                verdict(path, "Supported", &detail),
                                format!("WorkerTrigger\t{path}\t{callback}\t{worker}"),
                            ],
                        )
                    } else {
                        let detail=format!("Private eventless callback {callback}. Materialized before registration, logical counters tracked");
                        Plan::new(
                            Binding::Immediate(callback.clone()),
                            vec![
                                verdict(path, "Supported", &detail),
                                format!("ImmediateTrigger\t{path}\t{callback}"),
                            ],
                        )
                    };
                    return Ok(Some(plan));
                }
            }
            if let Some(start) = self.persistent.get(path) {
                return self.startup(path, start, units).map(Some);
            }
            if let Some(factory) = self.factories.get(path) {
                let event = self.clocks.get(path).map_or("no events", String::as_str);
                let note = verdict(
                    path,
                    "TriggerFactory",
                    &format!("AST callback {factory}, {event}, live and retired records"),
                );
                return Ok(Some(Plan::new(
                    Binding::Factory(factory.clone()),
                    vec![note],
                )));
            }
        }
        let root = path.split(['[', '.']).next().unwrap();
        if exported && self.destroyed.contains(root) {
            let note = verdict(path, "Unsupported", "Destroyed script trigger");
            return Ok(Some(Plan::new(Binding::Destroyed, vec![note])));
        }
        Ok(None)
    }

    fn startup(&self, path: &str, start: &Startup, units: &UnitSlots<'_>) -> Result<Plan, String> {
        let callback = &start.callback;
        let mut binding = Binding::Fixed(callback.clone());
        let mut notes = Vec::new();
        if !start.units.is_empty() {
            let mut targets = Routes::new();
            for name in &start.units {
                let Some(key) = units.key(name) else {
                    let detail = format!(
                        "Live callback and counters only. Unresolved variable unit binding {name}"
                    );
                    return Ok(Plan::new(
                        Binding::Unresolved,
                        vec![verdict(path, "Partial", &detail)],
                    ));
                };
                targets.insert(name.clone(), key);
            }
            let events = start.events.join(", ");
            let names = start.units.join(", ");
            let detail=format!("Startup {callback}, {events}. Native variable lookup and live unit slot checked for {names}. Event delivery requires game verification");
            notes.push(verdict(path, "Supported", &detail));
            return Ok(Plan {
                binding,
                notes,
                targets,
            });
        }

        for p in &start.placed {
            notes.push(format!(
                "PlacedSubscription\t{}\t{}\t{}\t{}",
                p.target,
                p.id,
                p.event,
                u8::from(p.center)
            ));
        }
        if let Some(points) = self.ranges.get(path) {
            notes.push(format!(
                "RangePointBinding\t{path}\t{callback}\t{}",
                points.join(",")
            ));
        }
        if let Some((shape, entering)) = self.regions.get(path) {
            notes.push(format!(
                "EventRegionBinding\t{path}\t{callback}\t{shape}\t{entering}"
            ));
        }
        if let Some(players) = self.players.get(path) {
            let selectors = players
                .iter()
                .map(|row| row.join(","))
                .collect::<Vec<_>>()
                .join(";");
            notes.push(format!("PlayerBinding\t{path}\t{callback}\t{selectors}"));
        }
        if let Some(filters) = self.filters.get(path) {
            let mut row = verdict(path, "TimerFilter49", callback);
            for item in filters {
                row.push('\t');
                row.push_str(item);
            }
            notes.push(row);
        }
        if self.shared.contains(path) || self.circles.contains(path) {
            if start.events.is_empty()
                && !(self.shared.contains(path) && self.circles.contains(path))
                && !self.destroyed.contains(path)
                && !self.observed.contains_key(path)
                && !self.loops.contains_key(path)
                && !self.waits.contains_key(path)
            {
                if let Some((unique, detail)) =
                    self.delivery.get(path).and_then(|d| d.detail(callback))
                {
                    notes.push(verdict(
                        path,
                        if unique { "Supported" } else { "Partial" },
                        &detail,
                    ));
                    return Ok(Plan::new(binding, notes));
                }
            }
            notes.push(verdict(
                path,
                "Partial",
                if self.circles.contains(path) {
                    "Private circle owner or registration proof incomplete"
                } else {
                    "Shared region replay. Engine delivery order pending verification"
                },
            ));
            return Ok(Plan::new(binding, notes));
        }
        let mut detail = self.description(path, start, &mut binding);
        if let Some(items) = self.observed.get(path) {
            for item in items {
                let (name, kind, suffix, values) = match &item.operand {
                    Input::Named { size, digest } => (
                        "named region",
                        "NamedInput50",
                        " Ordered region identities checked before restore.",
                        format!("{size}\t{digest}\t{}", self.region_ids.join(",")),
                    ),
                    Input::Unit(args) => (
                        "startup unit",
                        "UnitInput50",
                        " Null startup unit selector checked before restore.",
                        args.clone(),
                    ),
                    Input::Key(args) => (
                        "startup key",
                        "KeyInput50",
                        " Observed key checked before restore.",
                        args.clone(),
                    ),
                };
                if &item.owner != callback {
                    return Err(format!("Conflicting {name} callback {path}"));
                }
                detail.push_str(suffix);
                notes.push(format!(
                    "{kind}\ttrigger\t{path}\t{callback}\t{}\t{values}",
                    item.number
                ));
            }
        }
        if self.filters.contains_key(path) {
            detail.push_str(" Timer filter with verified startup operands.")
        }
        notes.push(detail);
        Ok(Plan::new(binding, notes))
    }

    fn description(&self, path: &str, start: &Startup, binding: &mut Binding) -> String {
        if let Some(owner) = self.loops.get(path) {
            if let Some((id, callback)) = self.closed.get(path) {
                if *id != 0
                    && *owner == id.to_string()
                    && start.callback == *callback
                    && start.events == ["TriggerAddEventUnitClick"]
                    && !self.shared.contains(path)
                    && !self.destroyed.contains(path)
                    && !self.observed.contains_key(path)
                {
                    return verdict(path,"Supported",&format!("External click frame {owner}: startup binding, flags, counters, effect inputs and continuation checked. Text tag fade is estimated"));
                }
            }
            let reason=format!("Private frame {owner} captures the wait and locals. External UI and actions dispatched to other callbacks require independent checks");
            return verdict(path, "Partial", &reason);
        }
        if let Some(site) = self.waits.get(path) {
            return verdict(path,"Partial",&format!("Startup callback and counters checked. External continuation not captured at {site}"));
        }
        let mut details = start.events.join(", ");
        if details.is_empty() {
            details.push_str("no subscriptions")
        }
        if let Some(mode) = self.modes.get(path) {
            details.push_str(" only when ");
            details.push_str(mode);
        }
        if start.events == ["TriggerAddEventTimePeriodic"] && !self.clocks.contains_key(path) {
            *binding = Binding::Tick(start.callback.clone());
            details.push_str(" (native game tick, suspended during checkpoint IO)");
        }
        let callback = &start.callback;
        verdict(path,"Supported",&format!("Single startup binding {callback}, {details}. Callback, enabled and logical counters checked. Execution frames audited separately"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_receiver_needs_a_matching_sole_listener_proof() {
        let mut registry = Subscriptions::default();
        registry.shared.insert("gate".into());
        let mut initial = Startup {
            callback: "OnGate".into(),
            ..Default::default()
        };
        let inspect = |s: &Subscriptions, event: &Startup| {
            s.startup("gate", event, &UnitSlots::default())
                .unwrap()
                .notes
                .iter()
                .any(|r| r.starts_with("Supported\ttrigger\tgate\t"))
        };
        assert!(!inspect(&registry, &initial));
        let mut order = crate::transfer::listeners::order::Plan::default();
        order.local("gate", "OnGate");
        registry.delivery = order.finish();
        assert!(inspect(&registry, &initial));
        initial.callback = "OnOther".into();
        assert!(!inspect(&registry, &initial));
        initial.callback = "OnGate".into();
        initial.events.push("TriggerAddEventMapInit".into());
        assert!(!inspect(&registry, &initial));
    }
    #[test]
    fn closure_receipt_is_specific_to_its_owner_callback_and_registration() {
        let mut registry = Subscriptions::default();
        let mut event = Startup {
            callback: "Entry".into(),
            events: vec!["TriggerAddEventUnitClick".into()],
            ..Default::default()
        };
        registry.loops.insert("hook".into(), "7".into());
        let inspect = |s: &Subscriptions, e: &Startup| {
            s.startup("hook", e, &UnitSlots::default())
                .unwrap()
                .notes
                .iter()
                .any(|r| r.starts_with("Supported\ttrigger\thook\t"))
        };
        assert!(!inspect(&registry, &event));
        registry.closed.insert("hook".into(), (7, "Entry".into()));
        assert!(inspect(&registry, &event));
        registry.loops.insert("hook".into(), "8".into());
        assert!(!inspect(&registry, &event));
        registry.loops.insert("hook".into(), "7".into());
        event.callback = "Other".into();
        assert!(!inspect(&registry, &event));
        event.callback = "Entry".into();
        event.events.push("TriggerAddEventUnitClick".into());
        assert!(!inspect(&registry, &event));
    }
    fn slot() -> Field {
        Field {
            path: "team[i].member[j]".into(),
            kind: "unit".into(),
            axes: vec![("i".into(), "4".into()), ("j".into(), "3".into())],
        }
    }
    #[test]
    fn all_unit_paths_must_have_one_unambiguous_saved_slot() {
        let field = slot();
        let mut units = UnitSlots::default();
        units.insert(&field);
        let path = "team[2].member[1]";
        assert_eq!(
            units.key(path),
            Some(format!("{}_2_1", binding_key(&field.path, "unit")))
        );
        let registry = Subscriptions::default();
        for bad in [
            "team[4].member[0]",
            "team[1].member[03]",
            "team[3].member[i]",
            "team[1].other[0]",
            "team[1].member[3]",
            "team[1].member[-1]",
            "team[1].member[4294967296]",
        ] {
            let start = Startup {
                callback: "doIt".into(),
                units: vec![path.into(), bad.into()],
                ..Default::default()
            };
            let plan = registry.startup("task", &start, &units).unwrap();
            assert_eq!(plan.binding, Binding::Unresolved);
            assert!(plan.targets.is_empty());
            assert!(plan.notes[0].ends_with(bad));
        }
        units.insert(&field);
        assert!(units.key(path).is_none());
    }
    #[test]
    fn clocks_and_observed_inputs_require_their_own_owner() {
        let units = UnitSlots::default();
        let mut registry = Subscriptions::default();
        let start = Startup {
            callback: "play".into(),
            events: vec!["TriggerAddEventTimePeriodic".into()],
            ..Default::default()
        };
        let resolve = |reg: &Subscriptions| reg.startup("task", &start, &units);
        assert_eq!(
            resolve(&registry).unwrap().binding,
            Binding::Tick("play".into())
        );
        registry.clocks.insert("task".into(), "clock".into());
        assert_eq!(
            resolve(&registry).unwrap().binding,
            Binding::Fixed("play".into())
        );
        registry.observed.insert(
            "task".into(),
            vec![Observed {
                owner: "different".into(),
                number: "7".into(),
                operand: Input::Key("B".into()),
            }],
        );
        assert!(resolve(&registry).is_err());
    }
    #[test]
    fn never_certify_a_destroyed_script_array_from_a_scalar_factory() {
        let mut registry = Subscriptions::default();
        registry.destroyed.insert("team".into());
        let mut field = slot();
        field.kind = "trigger".into();
        registry
            .factories
            .insert(field.path.clone(), "onPlay".into());
        let p = registry
            .select(&field, true, true, &UnitSlots::default())
            .unwrap()
            .unwrap();
        assert_eq!(p.binding, Binding::Destroyed);
    }
}
