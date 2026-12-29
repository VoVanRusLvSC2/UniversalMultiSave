//! Ordered checkpoint inventory for a single suspended invocation. Keep
//! declarations (runtime), cells (bank) and per-PC reads (restore) distinct.
use super::{
    allocation::{self, Allocation, Lines},
    bind,
    models::Plan,
    resume::Events,
};
use crate::liveness::{
    after_wait,
    locals::{self, Handles, Pair, Storage},
    Live,
};
use std::collections::{BTreeSet, HashMap, HashSet};

type Names = HashSet<String>;
#[derive(Default)]
pub struct Captures {
    pub series: bool,
    pub motion: Option<(Vec<String>, Vec<Pair>)>,
    pub rectangles: BTreeSet<String>,
    pub actor_locals: Vec<String>,
    pub actor_cells: Vec<Pair>,
    pub group: Option<(String, Vec<Pair>, Vec<String>)>,
    pub sound_flags: Vec<String>,
    pub parked: Vec<Pair>,
}

fn include(cells: &mut Vec<Pair>, cell: Pair) {
    if !cells.contains(&cell) {
        cells.push(cell);
    }
}
fn local(s: &mut Storage, kind: &str, var: String) {
    let ty = if kind == "waitsound" { "sound" } else { kind };
    s.declarations.push(format!("{ty} {var};"));
    s.variables.push((kind.into(), var));
}

impl Captures {
    pub fn prepare(
        self,
        pre: &str,
        mut initial: String,
        actions: &str,
        visual: &Plan,
        mut handles: Handles,
    ) -> Result<(Storage, String), String> {
        if let Some((owner, ..)) = &self.group {
            handles.borrowed.insert(owner.clone());
        }
        handles.models = visual.names().into_iter().collect();
        handles.reset = true;
        let mut s = locals::plan(pre, &format!("{initial}\n{actions}"), &handles)?;
        if self.series {
            s.declarations
                .extend(["int uwMarkerSerial=0;".into(), "int uwMarkerRef;".into()]);
            s.variables.push(("int".into(), "uwMarkerSerial".into()));
        }
        if let Some((pose, inputs)) = self.motion {
            // The displayed pose and the loop's next counters are independent.
            s.declarations.extend([
                "int uwMotion48Panel;".into(),
                "int uwMotion48Image;".into(),
                "int uwMotion48Generation;".into(),
            ]);
            s.variables
                .push(("motion".into(), "uwMotion48Panel".into()));
            s.variables
                .push(("motionepoch".into(), "uwMotion48Generation".into()));
            for name in pose {
                local(&mut s, "int", name);
            }
            for (name, kind) in inputs {
                include(&mut s.variables, (kind, name));
            }
        }
        for (i, var) in self.rectangles.iter().enumerate() {
            let Some(slot) = s
                .variables
                .iter()
                .position(|(t, v)| t == "region" && v == var)
            else {
                continue;
            };
            s.variables.remove(slot);
            let low = format!("uwRect47Min{i}");
            let high = format!("uwRect47Max{i}");
            for (point, func) in [(&low, "RegionGetBoundsMin"), (&high, "RegionGetBoundsMax")] {
                local(&mut s, "point", point.clone());
                initial.push_str(&format!("\n{point}={func}({var});"));
            }
            s.resets.push(format!("{var}=RegionRect(PointGetX({low}),PointGetY({low}),PointGetX({high}),PointGetY({high}));"));
        }
        s.declarations.extend(self.actor_locals);
        for pair in self.actor_cells {
            include(&mut s.variables, pair);
        }
        if let Some((_, inputs, dialogs)) = self.group {
            for pair in inputs {
                include(&mut s.variables, pair);
            }
            s.variables
                .extend(dialogs.into_iter().map(|name| ("popup".into(), name)));
        }
        let (decl, cells) = visual.storage(&s.variables)?;
        s.declarations.extend(decl);
        s.variables.extend(cells);
        for flag in self.sound_flags {
            local(&mut s, "bool", flag);
        }
        for (kind, name) in self.parked {
            local(&mut s, &kind, name);
        }
        Ok((s, initial))
    }
}

#[derive(Default)]
pub struct Entry {
    pub image: Option<(String, Vec<String>)>,
    pub timer: bool,
    pub events: Events,
    pub skip: Vec<(String, String, String)>,
}
impl Entry {
    pub fn bind(self, actions: &str, s: &mut Storage) -> Result<bool, String> {
        let mut used = false;
        if let Some((id, inputs)) = self.image {
            if s.variables.contains(&("int".into(), id.clone())) {
                used = true;
                for (kind, var) in &mut s.variables {
                    if var == &id {
                        *kind = "image".into();
                    }
                }
                for var in inputs {
                    include(&mut s.variables, ("int".into(), var));
                }
            }
        }
        if self.timer {
            local(s, "int", "uwTimerMask".into());
        }
        let live = if self.events.iter().any(|(t, _, _)| t == "unit") {
            after_wait(actions)?
                .into_values()
                .flatten()
                .collect::<Names>()
        } else {
            Names::new()
        };
        for (kind, var, _) in self.events {
            s.declarations.push(format!("{kind} {var};"));
            // A killed unit read only on entry must not block a later load.
            if kind != "unit" || live.contains(&var) {
                s.variables.push((kind, var));
            }
        }
        for (kind, var, default) in self.skip {
            s.declarations.push(format!("{kind} {var}={default};"));
            s.variables.push((kind, var));
        }
        Ok(used)
    }
}

#[derive(Default)]
pub struct Reads {
    pub steps: usize,
    pub handoffs: Live,
    pub profiles: Vec<(usize, String)>,
    pub skips: Vec<String>,
    pub audiences: Vec<String>,
    pub samples: Names,
}
impl Reads {
    pub fn finish(self, s: &mut Storage) -> Live {
        let mut required = self.handoffs;
        for (pc, player) in self.profiles {
            required.entry(pc).or_default().insert(player);
        }
        for audience in &self.audiences {
            include(&mut s.variables, ("playergroup".into(), audience.clone()));
        }
        for name in self.skips.into_iter().chain(self.audiences) {
            for pc in 1..=self.steps {
                required.entry(pc).or_default().insert(name.clone());
            }
        }
        let reads: HashSet<_> = required.values().flatten().map(String::as_str).collect();
        if reads.contains("uwHandoffText") {
            s.declarations
                .push("text uwHandoffText=StringToText(\"\");".into());
            s.variables.push(("text".into(), "uwHandoffText".into()));
        }
        for field in s.scalars.drain(..) {
            if !self.samples.contains(&field.1) && reads.contains(field.1.as_str()) {
                include(&mut s.variables, field);
            }
        }
        required
    }
}

pub struct Slots {
    pub data: Vec<Pair>,
    pub geometry: HashMap<String, String>,
    pub controls: Names,
    pub handles: Names,
    pub lines: Lines,
    pub count: usize,
    pub required: Live,
    pub models: bool,
    pub borrowed: Vec<Pair>,
}
impl Slots {
    pub fn assign(&mut self, actions: &str) -> Result<(Allocation, Live), String> {
        let (fields, counts) = bind::layout(
            actions,
            std::mem::take(&mut self.data),
            &self.geometry,
            &self.controls,
            &self.handles,
        )?;
        let plan = allocation::share(
            &fields,
            &counts,
            actions,
            &self.lines,
            self.count,
            &self.required,
        )
        .unwrap_or_else(|| Allocation {
            fields,
            counts,
            active: Default::default(),
        });
        let mut live = Live::new();
        // An unknown branch must retain all original reference checks. An
        // absent row is not equivalent to a proven empty set of live units.
        if !self.lines.is_empty()
            && (self.models || plan.counts.iter().any(|(t, n)| t == "unit" && *n > 0))
        {
            if let Ok(rows) = after_wait(actions) {
                for (pc, line) in &self.lines {
                    if let Some(row) = rows.get(line) {
                        let mut names = row.clone();
                        if let Some(extra) = self.required.get(pc) {
                            names.extend(extra.iter().cloned());
                        }
                        live.insert(*pc, names);
                    }
                }
            }
        }
        Ok((plan, live))
    }
    pub fn owners(&self, live: &mut Live) {
        for names in live.values_mut() {
            for (actor, unit) in &self.borrowed {
                if names.contains(actor) {
                    names.insert(unit.clone());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair(a: &str, b: &str) -> Pair {
        (a.into(), b.into())
    }
    #[test]
    fn replay_only_inputs_stay_in_the_right_frame() {
        let mut storage = Storage {
            scalars: vec![pair("int", "i"), pair("int", "child")],
            ..Default::default()
        };
        let reads = Reads {
            steps: 2,
            handoffs: Live::from([(
                1,
                Names::from(["uwHandoffText".into(), "i".into(), "child".into()]),
            )]),
            profiles: vec![(2, "caller".into())],
            skips: vec!["skip".into()],
            audiences: vec!["viewers".into()],
            samples: Names::from(["child".into()]),
        };
        let live = reads.finish(&mut storage);
        assert!(live[&1].contains("i") && !live[&2].contains("i"));
        assert!(live[&2].contains("caller") && !live[&1].contains("caller"));
        assert!(live
            .values()
            .all(|s| s.contains("skip") && s.contains("viewers")));
        assert_eq!(
            storage.variables,
            [
                pair("playergroup", "viewers"),
                pair("text", "uwHandoffText"),
                pair("int", "i")
            ]
        );
    }
    #[test]
    fn entry_only_event_units_do_not_survive_into_the_bank() {
        let mut storage = Storage::default();
        let entry = Entry {
            events: vec![
                ("unit".into(), "dead".into(), "EventUnit()".into()),
                ("unit".into(), "live".into(), "EventUnitTargetUnit()".into()),
            ],
            ..Default::default()
        };
        entry
            .bind("Use(dead); Wait(1.0, c_timeGame); Use(live);", &mut storage)
            .unwrap();
        assert_eq!(storage.variables, [pair("unit", "live")]);
        assert_eq!(storage.declarations, ["unit dead;", "unit live;"]);
    }
    #[test]
    fn rectangle_is_rebuilt_from_two_points_with_stable_indices() {
        let pre = "region r;";
        let captures = Captures {
            rectangles: BTreeSet::from(["a".into(), "r".into()]),
            ..Default::default()
        };
        let (s, initial) = captures
            .prepare(
                pre,
                "r=RegionRect(0,0,1,1);".into(),
                "Wait(1,c_timeGame); Use(r);",
                &Plan::default(),
                Handles::default(),
            )
            .unwrap();
        assert_eq!(
            s.variables,
            [pair("point", "uwRect47Min1"), pair("point", "uwRect47Max1")]
        );
        assert!(initial.ends_with("uwRect47Max1=RegionGetBoundsMax(r);"));
        assert!(s.resets[0].starts_with("r=RegionRect("));
    }
}
