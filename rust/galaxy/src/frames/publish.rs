//! Only committed workers may contribute event routes or UI lifetime facts.
//! Staged plans can be discarded when a later registration fails to compile.
use super::{
    control_slots::{Cell, Steps},
    parking,
    registrations::{local::Request, Index},
    scroll::Claims,
};
use crate::{inline::Names, tokens};
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Bindings = HashMap<String, Vec<(u32, String)>>;
pub type Closed = HashMap<String, (String, Option<u32>)>;
#[derive(Default)]
pub struct Callbacks {
    pub closed: Closed,
    pub unsafe_handles: Vec<String>,
    pub unstable: Names,
    pub notes: Vec<String>,
}

pub fn callbacks(
    registry: Option<&Index>,
    entries: &[Request],
    resolved: &Bindings,
    private: &HashMap<String, String>,
    workers: &HashMap<u32, String>,
    closed: Vec<(String, String)>,
) -> Callbacks {
    let mut result = Callbacks::default();
    let mut suspending = HashSet::new();
    for (handle, name, line) in entries {
        suspending.insert(name);
        if resolved.contains_key(name) {
            continue;
        }
        if let Some(handle) = handle
            .as_ref()
            .filter(|h| !h.is_empty() && registry.is_some_and(|r| r.single_registration(h, name)))
        {
            result.unsafe_handles.push(handle.clone());
            result.notes.push(format!(
                "Blocked\t0\t{name} while active on {handle} (line {line})"
            ));
        } else {
            result.unstable.insert(name.clone());
            result.notes.push(format!(
                "Unsupported\ttrigger\t{name}\tNo stable trigger handle at line {line}"
            ));
        }
    }
    for (name, handle) in closed {
        // Eventless functions without waits still have logical execution counts.
        let owner = if suspending.contains(&name) {
            let Some([(id, bound)]) = resolved.get(&name).map(Vec::as_slice) else {
                continue;
            };
            if private.get(&name) != Some(&handle)
                || *bound != handle
                || workers.get(id) != Some(&handle)
            {
                continue;
            }
            Some(*id)
        } else {
            None
        };
        result.closed.insert(handle, (name, owner));
    }
    result
}

pub type Scroll = (u32, String, String, Vec<usize>);
pub type Widths = HashMap<String, usize>;
pub type Sites = BTreeMap<String, Vec<String>>;

#[derive(Default)]
pub struct Proof {
    pub checks: Vec<Scroll>,
    pub sites: Sites,
    pub notes: Vec<String>,
}

pub struct Inputs {
    pub names: Names,
    pub claims: Option<Claims>,
    pub slots: HashMap<u32, Vec<Cell>>,
    pub steps: HashMap<u32, Steps>,
    pub regions: usize,
}
impl Inputs {
    pub fn committed(&self, workers: Vec<(u32, String, Widths)>) -> Proof {
        let mut result = Proof::default();
        for (owner, name, widths) in workers {
            for (var, cell, field) in self.slots.get(&owner).into_iter().flatten() {
                result
                    .notes
                    .push(format!("WaitControl48\t{owner}\t{name}\t{var}\t{cell}"));
                let Some(claims) = &self.claims else { continue };
                if !self.names.contains(&name) {
                    continue;
                }
                let callback = format!("{name}_Func");
                if let Some((_, handler, alias, _)) = claims.get(field) {
                    let Some(live) = self.steps.get(&owner).and_then(|row| row.get(field)) else {
                        continue;
                    };
                    if live.is_empty() || handler != &callback || alias != var {
                        continue;
                    }
                    result
                        .checks
                        .push((owner, cell.clone(), field.clone(), live.clone()));
                }
                result
                    .sites
                    .entry(field.clone())
                    .or_default()
                    .push(callback);
            }
            if widths.get("motion").is_some_and(|n| *n > 0) {
                result.notes.push(format!("MotionPanel48\t{owner}\t{name}\tInvocation-local timed panel and constructor inputs"));
            }
            for shape in ["localcircle", "localrect"] {
                if let Some(size) = widths.get(shape) {
                    result.notes.push(format!("PortableRegion\t{owner}\t{name}\t{size} {shape} slots by realized geometry"));
                }
            }
            if widths.contains_key("region") {
                result.notes.push(format!("RegionFrame\t{owner}\t{name}\t{} placed IDs, dynamic identities require the original match (4096 distinct regions), shape edits not rewound",self.regions));
            }
        }
        result
    }
}

pub fn independent(code: &str, local: &str) -> Result<bool, String> {
    const PAUSE: &str = "GameSetMissionTimePaused";
    for src in [code, local] {
        if !src.contains(PAUSE) {
            continue;
        }
        for token in tokens(src) {
            if token.map_err(|e| e.to_string())?.text == PAUSE {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub fn finish(
    declarations: Vec<String>,
    mut runtime: String,
    guard: bool,
    callbacks: Vec<String>,
) -> Result<String, String> {
    if !declarations.is_empty() {
        runtime = format!("{}\n{runtime}", declarations.join("\n"));
    }
    if guard {
        runtime.push('\n');
        runtime.push_str(&galaxy!("WaitGuard").replace("\r\n", "\n"));
    }
    for text in callbacks {
        runtime.push('\n');
        runtime.push_str(&text);
    }
    parking::verify(&runtime)?;
    Ok(runtime)
}

/// Validate speculative UI plans against the final dispatcher. String literals
/// and comments mentioning our generated helpers must never publish a slot.
#[derive(Default)]
pub struct Ui {
    pub overlays: Vec<(u32, String)>,
    pub review: Vec<(u32, String)>,
    pub screen: Option<(u32, String, String, String)>,
}

pub type Screen = (String, String, String);
pub fn independent_screen(local: &str, actions: &str) -> bool {
    actions.contains("libNtve_gf_DisplayScreenButton")
        && ![
            "ScreenButton",
            "libNtve_gv_screenButton",
            "DialogDestroyAll",
            "DialogControlDestroyAll",
            "uwScreenPublished50",
            "UMSW_Screen50",
        ]
        .iter()
        .any(|name| local.contains(name))
}

fn published(body: &str, name: &str, next: &str) -> Result<bool, String> {
    if !body.contains(name) {
        return Ok(false);
    }
    let mut matched = false;
    for item in tokens(body) {
        let t = item.map_err(|e| e.to_string())?.text;
        if matched && t == next {
            return Ok(true);
        }
        matched = t == name;
    }
    Ok(false)
}

pub fn ui(
    workers: Vec<(u32, String)>,
    overlays: Vec<(u32, String)>,
    mut screens: HashMap<u32, Screen>,
) -> Result<Ui, String> {
    let mut result = Ui::default();
    let mut candidates: HashSet<_> = overlays.iter().map(|p| p.0).collect();
    let mut active = HashSet::new();
    for (owner, body) in workers {
        if let Some((slot, callback, create)) = screens.remove(&owner) {
            if published(&body, "uwScreenPublished50", "=")? {
                if result.screen.is_some() {
                    return Err("Ambiguous shared screen slot".into());
                }
                let code = crate::templates::render(
                    galaxy!("ScreenSlot50"),
                    &[
                        ("slot", &slot),
                        ("callback", &callback),
                        ("create", &create),
                    ],
                );
                result.screen = Some((owner, slot, callback, code));
            }
        }
        if candidates.remove(&owner) && published(&body, "UMSW48_NewOverlay", "(")? {
            active.insert(owner);
        } else if body.contains("CreateDialogItemImage") && body.contains("DialogLastCreated") {
            result.review.push((owner, body));
        }
    }
    // Preserve the original plan order for deterministic UMS12 output.
    result.overlays = overlays
        .into_iter()
        .filter(|(id, _)| active.contains(id))
        .collect();
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_committed_screen_and_overlay_can_publish() {
        let stale = r#"Print("UMSW48_NewOverlay("); // uwScreenPublished50=true;"#;
        let live = "uwScreenPublished50 = true; UMSW48_NewOverlay (1);";
        let plan = ("2".into(), "callback".into(), "Print(\"@slot\");".into());
        let result = ui(
            vec![(1, stale.into()), (2, live.into())],
            vec![(2, "a".into()), (1, "b".into()), (3, "c".into())],
            HashMap::from([(1, plan.clone()), (2, plan.clone()), (3, plan.clone())]),
        )
        .unwrap();
        assert_eq!(result.overlays, vec![(2, "a".to_string())]);
        let (owner, _, _, code) = result.screen.unwrap();
        assert_eq!(owner, 2);
        assert!(code.contains("Print(\"@slot\");") && code.contains("callback==null"));
        assert!(ui(
            vec![(1, live.into()), (2, live.into())],
            vec![],
            HashMap::from([(1, plan.clone()), (2, plan)])
        )
        .is_err());
    }

    #[test]
    fn library_globals_can_share_the_screen_slot() {
        let actions = "libNtve_gf_DisplayScreenButton(1);";
        assert!(independent_screen("", actions));
        for symbol in [
            "libNtve_gv_screenButton",
            "libNtve_gf_ScreenButton",
            "DialogDestroyAll",
            "DialogControlDestroyAll",
            "uwScreenPublished50",
            "UMSW_Screen50",
        ] {
            assert!(!independent_screen(symbol, actions));
        }
    }

    #[test]
    fn only_a_matching_worker_can_own_a_suspension() {
        let src = r#"void Init(){a=TriggerCreate("F");}"#;
        let registry = Index::scan(src).unwrap();
        let calls = vec![
            (Some("a".into()), "F".into(), 1),
            (None, "Dynamic".into(), 2),
        ];
        let closed = vec![("F".into(), "a".into()), ("Idle".into(), "b".into())];
        let score = callbacks(
            Some(&registry),
            &calls,
            &Bindings::new(),
            &HashMap::new(),
            &HashMap::new(),
            closed.clone(),
        );
        assert_eq!(score.unsafe_handles, ["a"]);
        assert!(score.unstable.contains("Dynamic"));
        assert_eq!(score.closed.len(), 1);
        assert_eq!(score.closed["b"].1, None);
        let bindings = Bindings::from([("F".into(), vec![(3, "a".into())])]);
        let private = HashMap::from([("F".into(), "a".into())]);
        for (handle, expected) in [("a", true), ("other", false)] {
            let registered = HashMap::from([(3, handle.into())]);
            let has = callbacks(
                Some(&registry),
                &calls,
                &bindings,
                &private,
                &registered,
                closed.clone(),
            );
            assert_eq!(has.closed.contains_key("a"), expected);
        }
    }

    #[test]
    fn discard_evidence_from_an_abandoned_owner_or_a_different_alias() {
        let slot = vec![("lv".into(), "cell".into(), "label".into())];
        let mut input = Inputs {
            names: Names::from(["owner".into()]),
            claims: Some(Claims::from([(
                "label".into(),
                ("panel".into(), "owner_Func".into(), "lv".into(), 1),
            )])),
            slots: HashMap::from([(1, slot.clone()), (2, slot)]),
            steps: HashMap::from([(1, Steps::from([("label".into(), vec![2])]))]),
            regions: 0,
        };
        let workers = vec![(1, "owner".into(), Widths::new())];
        let result = input.committed(workers.clone());
        assert_eq!(result.sites["label"], ["owner_Func"]);
        assert_eq!(result.checks.len(), 1);
        assert_eq!(result.notes.len(), 1);
        input.slots.get_mut(&1).unwrap()[0].0 = "other".into();
        assert!(input.committed(workers).sites.is_empty());
    }
    #[test]
    fn clock_detection_ignores_comments_and_literals() {
        assert!(!independent(
            "Print(\"GameSetMissionTimePaused\");",
            "// GameSetMissionTimePaused"
        )
        .unwrap());
        assert!(independent("", "GameSetMissionTimePaused(true);").unwrap());
    }
}
