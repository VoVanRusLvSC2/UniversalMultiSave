//! A timer window is recreated in Prepare. Its appearance and progress
//! are restored later, after the clock has recovered its saved state.
use super::{inventory::Inventory, Failure};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use ums_galaxy::{
    inventory::{
        lifetime::{Handles, Storage},
        policy::{Declarations, Field, Widgets},
    },
    transfer::{
        router::{Route, Router},
        surface,
        window_owners::Constructors,
        Names, Phase, Plan,
    },
};

#[derive(Default)]
pub struct Clocks {
    pub plan: Plan,
    pub lifetimes: Handles,
    pub private: Names,
    pub direct: Constructors,
}

impl Clocks {
    // A dense editor array can be declared and reset without ever owning
    // a countdown. Require the exact full-width initializer and no other
    // access, including aliases, in both the author and the worker scripts.
    pub(super) fn vacant_arrays<'a>(
        mut self,
        fields: &[Field],
        source: &str,
        emitted: impl Iterator<Item = &'a str>,
    ) -> Self {
        let mut arrays = fields
            .iter()
            .filter_map(|f| {
                let [(axis, n)] = f.axes.as_slice() else {
                    return None;
                };
                let root = f.path.strip_suffix("[i0]")?;
                let size = n.parse::<usize>().ok()?;
                (f.kind == "TimerWindow"
                    && axis == "i0"
                    && root.starts_with("gv_")
                    && !root.contains(['.', '['])
                    && size > 0)
                    .then_some((root, size, &f.path))
            })
            .collect::<Vec<_>>();
        if arrays.is_empty() {
            return self;
        }
        let lowered = emitted.collect::<Vec<_>>().join("\n");
        for code in [source, &lowered] {
            let Ok(tree) = ums_galaxy::calls::Syntax::parse(code) else {
                return self;
            };
            let words: Vec<_> = tree.items.iter().map(|t| t.text).collect();
            if tree
                .items
                .windows(2)
                .any(|s| s[1].text == "c_timerWindowNone" && s[0].kind == ums_galaxy::Kind::Name)
            {
                return self;
            }
            arrays.retain(|(name, n, _)| vacant_array(&words, name, *n));
        }
        self.plan
            .absent
            .extend(arrays.into_iter().map(|(_, _, path)| path.clone()));
        self
    }

    pub(super) fn from_inventory(inventory: &Inventory) -> Result<Self, Failure> {
        let w = &inventory.windows;
        let started = inventory
            .startup
            .get("timers")
            .ok_or_else(|| Failure::InvalidPlan("Missing finalized clock owners".into()))?;
        Ok(Self {
            plan: Plan {
                expanded: true,
                retire_timers: w.retired.clone(),
                provider_clocks: inventory.timer_bindings.provider.clone(),
                startup_timers: serde_json::from_value(started.clone())
                    .map_err(|e| Failure::Query(e.to_string()))?,
                windows: w
                    .recipes
                    .iter()
                    .filter_map(|(name, recipe)| Some((name.clone(), recipe.clone()?)))
                    .collect(),
                owned_windows: w.origins.keys().cloned().collect(),
                window_records: w.records.keys().cloned().collect(),
                window_clocks: inventory
                    .timer_bindings
                    .clocks
                    .clone()
                    .into_iter()
                    .collect(),
                checked_windows: w.checked.clone().into_iter().collect(),
                ..Default::default()
            },
            lifetimes: Handles {
                idle: w.idle.clone().into_iter().collect(),
                recipes: w.recipes.keys().cloned().collect(),
                destroyed: inventory.lifetime.destroyed.clone(),
                destroyed_all: inventory
                    .lifetime
                    .destroyed_all
                    .iter()
                    .map(|t| t.to_string())
                    .collect(),
                ..Default::default()
            },
            private: w.timers.clone(),
            direct: w.direct.clone(),
        })
    }

    pub fn compile<'a>(
        mut self,
        fields: Vec<Field>,
        decl: &Declarations,
        sources: impl Iterator<Item = &'a str>,
    ) -> Result<Value, String> {
        use ums_galaxy::{inventory::identity, transfer::registry::layout::declaration};
        // A countdown owns the window only if the lowered program proves its
        // bind, lookup and replacement. Any escape invalidates that ownership.
        let roots: Names = fields
            .iter()
            .filter(|f| {
                f.kind == "TimerWindow"
                    && !decl.exports.contains(&f.path)
                    && declaration(&f.path).contains("[].")
            })
            .map(|f| f.path.split('[').next().unwrap().to_owned())
            .collect();
        let bound = if roots.is_empty() {
            identity::Managed::default()
        } else {
            identity::members(&sources.collect::<Vec<_>>().join("\n"), &roots)?
        };
        let mut registry = std::collections::BTreeSet::new();
        let ui = Widgets::default();
        let router = Router::default();
        let mut selected = vec![];
        let mut types = BTreeMap::new();
        let mut prepare = BTreeMap::new();
        let mut deferred = vec![];
        let mut absent_notes = BTreeMap::new();
        for f in fields {
            let kind = &f.kind;
            if !matches!(kind.as_str(), "timer" | "TimerWindow") {
                return Err(format!("Invalid clock kind {kind}"));
            }
            if bound
                .get(&declaration(&f.path))
                .is_some_and(|(owner, _, _)| owner == kind)
            {
                if !registry.insert(f.path.clone()) {
                    return Err(format!("Duplicate registered window {}", f.path));
                }
                continue;
            }
            if kind == "TimerWindow" && self.plan.absent.contains(&f.path) {
                absent_notes.insert(f.path.clone(),vec![format!("Supported\tTimerWindow\t{}\tInvariant c_timerWindowNone across the full array. Bank markers, preflight and restore readback.", f.path)]);
            } else if let Some(disposition) = self.lifetimes.select(decl, &ui, &f, kind, false) {
                match disposition.storage {
                    Storage::Absent => {
                        self.plan.absent.insert(f.path.clone());
                        absent_notes.insert(f.path.clone(), disposition.notes);
                    }
                    _ => {
                        deferred.extend(disposition.notes);
                        continue;
                    }
                }
            }
            if types.insert(f.path.clone(), kind.clone()).is_some() {
                return Err(format!("Duplicate clock path {}", f.path));
            }
            let row = self
                .plan
                .row(&f.path, kind, f.axes.clone(), Phase::Prepare)?;
            let (route, _) = router.route(&self.plan, &row)?;
            match route {
                Route::Skip if self.plan.absent.contains(&f.path) => {}
                Route::Prepare => {
                    let code = if kind == "timer" {
                        surface::timer(&self.plan, &row, self.private.contains(&f.path))
                    } else {
                        surface::countdown(&self.plan, &row, self.direct.get(&f.path).cloned())?
                    };
                    let mut lines = row.begin();
                    lines.extend(row.finish(&code)?);
                    prepare.insert(f.path.clone(), lines.join("\n"));
                }
                _ => return Err(format!("Unexpected timer preparation for {}", f.path)),
            }
            selected.push(f);
        }
        let steps = super::values::steps(selected, &self.plan, &router)?;
        let mut absent = self.plan.absent.into_iter().collect::<Vec<_>>();
        absent.sort();
        Ok(
            json!({"registry":registry,"types":types,"prepare":prepare,"absent":absent,"absentNotes":absent_notes,"steps":steps,"deferred":deferred}),
        )
    }
}

fn vacant_array(words: &[&str], name: &str, n: usize) -> bool {
    let mut uses = words
        .iter()
        .enumerate()
        .filter(|(_, w)| **w == name)
        .map(|(i, _)| i);
    let (Some(decl), Some(write), None) = (uses.next(), uses.next(), uses.next()) else {
        return false;
    };
    if decl < 4
        || write < 16
        || words.get(decl - 4..decl + 2) != Some(&["int", "[", &n.to_string(), "]", name, ";"][..])
    {
        return false;
    }
    let Some(index) = words.get(write + 2).copied() else {
        return false;
    };
    if !index.starts_with("init_") {
        return false;
    }
    let end = (n - 1).to_string();
    let pattern = [
        "for",
        "(",
        index,
        "=",
        "0",
        ";",
        index,
        "<=",
        end.as_str(),
        ";",
        index,
        "+",
        "=",
        "1",
        ")",
        "{",
        name,
        "[",
        index,
        "]",
        "=",
        "c_timerWindowNone",
        ";",
        "}",
    ];
    let start = write - 16;
    words.get(start..start + pattern.len()) == Some(&pattern[..])
        && words[..decl].iter().filter(|w| **w == "{").count()
            == words[..decl].iter().filter(|w| **w == "}").count()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_countdown_arrays_need_a_full_reset_and_no_alias() {
        let code="int[3] gv_W; void InitGlobals(){int init_i; for(init_i=0;init_i<=2;init_i+=1){gv_W[init_i]=c_timerWindowNone;}}";
        let fields = [Field {
            path: "gv_W[i0]".into(),
            kind: "TimerWindow".into(),
            axes: vec![("i0".into(), "3".into())],
        }];
        let prove = |a: &str, b: &str| {
            Clocks::default()
                .vacant_arrays(&fields, a, [b].into_iter())
                .plan
                .absent
                .contains("gv_W[i0]")
        };
        assert!(prove(code, code));
        for broken in [
            code.replace("<=2", "<=1"),
            code.replace("[3]", "[4]"),
            code.replace("init_i]", "0]"),
            format!("{code} void Run(){{Escape(gv_W);}}"),
            format!("{code} int c_timerWindowNone;"),
            format!("{code} void Load(){{gv_W[1]=TimerWindowLastCreated();}}"),
        ] {
            assert!(!prove(&broken, code) && !prove(code, &broken));
        }
    }
    #[test]
    fn registry_requires_the_same_owner_and_no_escape() {
        let run = |source: &str| {
            let mut clocks = Clocks::default();
            clocks.plan.expanded = true;
            clocks.lifetimes.destroyed.insert("player[].window".into());
            let fields = vec![Field {
                path: "player[i0].window".into(),
                kind: "TimerWindow".into(),
                axes: vec![("i0".into(), "9".into())],
            }];
            clocks
                .compile(
                    fields,
                    &Declarations {
                        expanded: true,
                        ..Default::default()
                    },
                    [source].into_iter(),
                )
                .unwrap()
        };
        let src="player[udIndex[i]].window=udWindow[i]; player[udIndex[i]].window=id; if(player[udIndex[i]].window==udWindow[i]){}";
        let plan = run(src);
        assert_eq!(plan["registry"], json!(["player[i0].window"]));
        assert_eq!(plan["steps"], json!([]));
        for broken in [
            format!("{src} Escape(player[i]);"),
            src.replace("==udWindow[i]", "==udWindow[j]"),
        ] {
            let plan = run(&broken);
            assert_eq!(plan["registry"], json!([]));
            assert_ne!(plan["deferred"], json!([]));
        }
    }
}
