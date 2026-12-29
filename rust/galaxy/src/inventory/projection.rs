//! Project selected declarations into ordered storage and the auxiliary
//! registries used by the emitter. Never round-trip a disposition through a
//! string: adding a new variant must also update this pass.
use super::{
    lifetime::Storage,
    policy::{Field, Widget},
    regions,
    selection::{Route, Selected},
    subscriptions::{Binding, Subscriptions},
    values,
};
use crate::transfer::Names;
use std::collections::HashMap;

#[derive(Debug, PartialEq)]
pub enum Notice {
    Text(String),
    Builder(String),
    Isolated(String),
    Registered(String, String),
}

#[derive(Debug, PartialEq)]
pub enum Identity {
    Map(String),
    Region,
}

/// Keep insertion order even for registries that are exported as mappings.
/// Factory and trigger emitters consume this order when assigning slots.
pub type Pairs = Vec<(String, String)>;

#[derive(Default)]
pub struct Projection {
    /// Source index and concrete storage kind. Keep the original axis
    /// representation intact for the UMS12 schema fingerprint.
    pub rows: Vec<(usize, String)>,
    pub notices: Vec<Notice>,
    pub dispatch: Vec<(usize, usize)>,
    pub absent: Names,
    pub derived: Pairs,
    pub fixed: Pairs,
    pub immediate: Pairs,
    pub ticks: Names,
    pub factories: Pairs,
    pub listeners: Vec<String>,
    pub isolated: Pairs,
    pub live: Pairs,
    pub dormant: Pairs,
    pub empty: Names,
    pub observed: Names,
    pub grids: Names,
    pub identities: Vec<Identity>,
    pub geometries: Pairs,
    pub arguments: Vec<String>,
    pub placed: Names,
    pub dynamic: Names,
}

pub fn alias_notes(path: &str, ids: &[String]) -> [String; 2] {
    [
        format!("RegionAlias50\tregion\t{path}\t{}",ids.join(",")),
        format!("Supported\tregion\t{path}\tNullable placed alias, {} targets, independent ID and offset readback",ids.len())
    ]
}

impl Projection {
    fn notes(&mut self, values: impl IntoIterator<Item = String>) {
        self.notices.extend(values.into_iter().map(Notice::Text));
    }

    fn trigger(&mut self, path: &str, binding: Binding, events: &Subscriptions) -> bool {
        let callback = match binding {
            Binding::Destroyed => return false,
            Binding::Unresolved => return true,
            Binding::Factory(callback) => {
                self.factories.push((path.into(), callback));
                return true;
            }
            Binding::Fixed(cb) => cb,
            Binding::Immediate(cb) => {
                self.immediate.push((path.into(), cb.clone()));
                cb
            }
            Binding::Tick(cb) => {
                self.ticks.insert(path.into());
                cb
            }
        };
        self.fixed.push((path.into(), callback));
        if !events.workers.contains_key(path)
            && events
                .persistent
                .get(path)
                .is_some_and(|s| !s.placed.is_empty())
        {
            self.listeners.push(path.into());
        }
        true
    }

    fn widget(&mut self, path: &str, kind: &mut String, route: Widget) -> bool {
        self.notes(route.report(path, kind));
        match route {
            Widget::ScriptLifetime | Widget::GlobalLifetime => return false,
            Widget::Guarded(parent) => self.isolated.push((path.into(), parent)),
            Widget::Builder => self.notices.push(Notice::Builder(path.into())),
            Widget::Isolated(true) => {
                self.live.push((path.into(), kind.clone()));
                if kind == "Dialog" {
                    self.notices.push(Notice::Isolated(path.into()));
                }
            }
            Widget::Sentinel(_) | Widget::Dormant(_) | Widget::Vacant => {
                match route {
                    Widget::Sentinel(_) => {
                        self.empty.insert(path.into());
                    }
                    Widget::Dormant(_) => self.dormant.push((path.into(), kind.clone())),
                    _ => {}
                }
                *kind = "int".into();
            }
            Widget::Registered => {
                self.observed.insert(path.into());
                self.notices
                    .push(Notice::Registered(path.into(), kind.clone()));
            }
            Widget::Grid => {
                self.grids.insert(path.into());
            }
            Widget::Image | Widget::External | Widget::Isolated(false) => {}
        }
        true
    }

    fn region(&mut self, path: &str, kind: &str, plan: regions::Plan) {
        use regions::Role;
        self.notes(plan.notes);
        if !matches!(plan.role, Role::Private(_) | Role::Identity) {
            self.identities.push(Identity::Region);
        }
        match plan.role {
            Role::Identity => self.identities.push(Identity::Map(kind.into())),
            Role::Private(form) | Role::Mixed(form) => self.geometries.push((path.into(), form)),
            Role::Argument => self.arguments.push(path.into()),
            Role::Placed => {
                self.placed.insert(path.into());
            }
            Role::Dynamic => {
                self.dynamic.insert(path.into());
            }
            Role::Bound => {}
        }
    }

    fn value(&mut self, path: &str, kind: &str, plan: values::Plan) {
        use values::Role;
        if matches!(plan.role, Role::Dispatch) {
            // The declaration may already have contributed an independent note.
            self.dispatch.push((self.rows.len(), self.notices.len()));
        }
        self.notes(plan.notes);
        match plan.role {
            Role::Absent => {
                self.absent.insert(path.into());
            }
            Role::Live | Role::Builder => {
                self.live.push((path.into(), kind.into()));
                if matches!(plan.role, Role::Builder) {
                    self.notices.push(Notice::Builder(path.into()));
                }
            }
            Role::Ordinary | Role::Dispatch => {}
        }
    }

    pub fn build(
        fields: &[Field],
        selected: Vec<Selected>,
        events: &Subscriptions,
        aliases: &HashMap<String, Vec<String>>,
    ) -> Result<Self, String> {
        if fields.len() != selected.len() {
            return Err("Field selection length mismatch".into());
        }
        let mut out = Self::default();
        for (index, (field, decision)) in fields.iter().zip(selected).enumerate() {
            let path = field.path.as_str();
            out.notes(decision.note);
            let Some(mut kind) = decision.kind else {
                continue;
            };
            match decision
                .route
                .ok_or_else(|| format!("Missing field route for {path}"))?
            {
                Route::Handle(h) => {
                    out.notes(h.notes);
                    match h.storage {
                        Storage::Excluded => continue,
                        Storage::Absent => {
                            out.absent.insert(path.into());
                        }
                        Storage::Derived(value) => out.derived.push((path.into(), value)),
                        Storage::AreaAlias => {
                            let ids = aliases.get(path).ok_or_else(|| {
                                format!("Missing placed region targets for {path}")
                            })?;
                            out.notes(alias_notes(path, ids));
                        }
                        Storage::Reference => {}
                    }
                }
                Route::Widget(w) => {
                    if !out.widget(path, &mut kind, w) {
                        continue;
                    }
                }
                Route::Trigger(t) => {
                    out.notes(t.notes);
                    if !out.trigger(path, t.binding, events) {
                        continue;
                    }
                }
                Route::Region(r) => out.region(path, &kind, r),
                Route::Value(v) => out.value(path, &kind, v),
            }
            out.rows.push((index, kind));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::lifetime::Disposition;
    fn row(path: &str) -> Field {
        Field {
            path: path.into(),
            kind: "int".into(),
            axes: vec![],
        }
    }
    fn pick(kind: &str, route: Route) -> Selected {
        Selected {
            kind: Some(kind.into()),
            note: None,
            managed: false,
            route: Some(route),
        }
    }

    #[test]
    fn report_slots_and_storage_slots_are_independent() {
        let fields = [row("old"), row("button"), row("ref"), row("table")];
        let mut table = pick(
            "trigger",
            Route::Value(values::Plan {
                role: values::Role::Dispatch,
                notes: vec!["table note".into()],
            }),
        );
        table.note = Some("separate declaration".into());
        let selected = vec![
            pick("Control", Route::Widget(Widget::GlobalLifetime)),
            pick("Control", Route::Widget(Widget::Registered)),
            pick(
                "region",
                Route::Handle(Disposition {
                    storage: Storage::AreaAlias,
                    notes: vec![],
                }),
            ),
            table,
        ];
        let out = Projection::build(
            &fields,
            selected,
            &Subscriptions::default(),
            &HashMap::from([("ref".into(), vec!["3".into()])]),
        )
        .unwrap();
        assert_eq!(
            out.rows,
            [
                (1, "Control".into()),
                (2, "region".into()),
                (3, "trigger".into())
            ]
        );
        assert_eq!(out.dispatch, [(2, 5)]);
        assert_eq!(
            out.notices[1],
            Notice::Registered("button".into(), "Control".into())
        );
        assert_eq!(out.notices[5], Notice::Text("table note".into()));
    }

    #[test]
    fn default_slots_keep_a_marker_and_the_original_ui_kind() {
        let fields = [row("empty"), row("dormant"), row("gone")];
        let selected = vec![
            pick("Control", Route::Widget(Widget::Sentinel("read".into()))),
            pick("Dialog", Route::Widget(Widget::Dormant("unused".into()))),
            pick("Control", Route::Widget(Widget::Vacant)),
        ];
        let out = Projection::build(
            &fields,
            selected,
            &Subscriptions::default(),
            &HashMap::new(),
        )
        .unwrap();
        assert!(out.empty.contains("empty"));
        assert_eq!(out.dormant, [("dormant".into(), "Dialog".into())]);
        assert!(out.rows.iter().all(|(_, kind)| kind == "int"));
    }

    #[test]
    fn missing_decisions_and_alias_targets_are_rejected() {
        let fields = [row("area")];
        let selected = vec![pick(
            "region",
            Route::Handle(Disposition {
                storage: Storage::AreaAlias,
                notes: vec![],
            }),
        )];
        for decisions in [vec![], selected] {
            assert!(Projection::build(
                &fields,
                decisions,
                &Subscriptions::default(),
                &HashMap::new()
            )
            .is_err());
        }
    }
}
