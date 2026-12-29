//! Infer the semantic kind of integer handles from places and direct uses.
//! Never rewrite a source identifier to simulate GUI naming conventions.
use crate::{calls::Syntax, Kind};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Default, PartialEq)]
pub struct Evidence {
    pub hints: BTreeMap<String, &'static str>,
    pub boards: HashSet<String>,
    pub creates_board: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Target {
    Handle(&'static str),
    Board,
}

fn assignment(name: &str, call: bool) -> Option<Target> {
    let kind = if !call {
        match name {
            "c_invalidDialogControlId" => "Control",
            "c_invalidDialogId" => "Dialog",
            "c_invalidTimerWindowId" => "TimerWindow",
            "c_invalidPingId" => "Ping",
            "c_cutsceneNone" | "c_invalidCutsceneId" => "Cutscene",
            "c_invalidObjectiveId" => "Objective",
            _ => return None,
        }
    } else {
        match name {
            "DialogControlCreate"
            | "DialogControlCreateFromTemplate"
            | "DialogControlCreateInPanel"
            | "DialogControlCreateInPanelFromTemplate"
            | "DialogControlHookup"
            | "DialogControlHookupStandard"
            | "DialogControlHookupUnitStatus"
            | "DialogControlLastCreated" => "Control",
            "DialogCreate" | "DialogLastCreated" => "Dialog",
            "TimerWindowCreate" | "TimerWindowLastCreated" => "TimerWindow",
            "PingCreate" | "PingCreateFromData" | "PingCreateWithPlayerId" | "PingLastCreated" => {
                "Ping"
            }
            "CutsceneCreate"
            | "CutsceneCreateNew"
            | "CutsceneCreateNoPosition"
            | "CutsceneLastCreated" => "Cutscene",
            "ObjectiveCreate" | "ObjectiveCreateForPlayers" | "ObjectiveLastCreated" => "Objective",
            "BoardCreate" | "BoardLastCreated" => return Some(Target::Board),
            _ => return None,
        }
    };
    Some(Target::Handle(kind))
}

fn operand(name: &str) -> Option<Target> {
    for (prefix, kind) in [("DialogControl", "Control"), ("Dialog", "Dialog")] {
        if let Some(op) = name.strip_prefix(prefix) {
            if matches!(
                op,
                "SetVisible"
                    | "SetSize"
                    | "SetPosition"
                    | "IsVisible"
                    | "Destroy"
                    | "SetPropertyAsBool"
                    | "SetPropertyAsInt"
                    | "SetPropertyAsFixed"
                    | "SetPropertyAsString"
                    | "SetPropertyAsColor"
                    | "SetPropertyAsText"
                    | "SetPropertyAsUnit"
                    | "SetPropertyAsDoodad"
                    | "SetPropertyAsActor"
                    | "SetPropertyAsPlayerGroup"
            ) {
                return Some(Target::Handle(kind));
            }
        }
    }
    None
}

struct Place {
    key: String,
    after: usize,
}

/// Parse a variable followed by member or indexed accesses. An index is
/// one axis even when it contains nested calls, commas or other arrays.
fn place(tree: &Syntax<'_>, at: usize, roots: Option<&HashSet<String>>) -> Option<Place> {
    let ts = &tree.items;
    let first = ts.get(at)?;
    if first.kind != Kind::Name || at > 0 && ts[at - 1].text == "." {
        return None;
    }
    if !roots.map_or_else(
        || first.text.starts_with("gv_"),
        |names| names.contains(first.text),
    ) {
        return None;
    }
    let mut key = first.text.to_string();
    let mut i = at + 1;
    while let Some(t) = ts.get(i) {
        match t.text {
            "." => {
                let field = ts.get(i + 1)?;
                if field.kind != Kind::Name {
                    return None;
                }
                key.push('.');
                key.push_str(field.text);
                i += 2;
            }
            "[" => {
                key.push_str("[]");
                i = tree.closes[i] + 1;
            }
            _ => break,
        }
    }
    Some(Place { key, after: i })
}

#[derive(Default)]
pub struct Lifetime {
    pub destroyed: HashSet<String>,
    pub destroyed_all: HashSet<&'static str>,
    pub objectives: HashSet<String>,
    pub retired_triggers: HashSet<String>,
    pub single_use: HashSet<String>,
}
impl Lifetime {
    fn observe(&mut self, tree: &Syntax<'_>, i: usize, scripts: &HashSet<String>) {
        let t = &tree.items[i];
        let token = |at: usize| tree.items.get(at).map_or("", |t| t.text);
        let resolve = |at| place(tree, at, None).or_else(|| place(tree, at, Some(scripts)));
        if token(i + 1) == "(" {
            if t.text == "TriggerDestroy" {
                // A destroy through any projection invalidates the root unless
                // a more specific trigger factory owns its lifetime.
                let mut start = i + 2;
                while token(start) == "(" {
                    start += 1;
                }
                if let Some(root) = tree.items.get(start).filter(|item| item.kind == Kind::Name) {
                    self.retired_triggers.insert(root.text.to_owned());
                }
                return;
            }
            let allowed = matches!(
                t.text,
                "ObjectiveDestroy" | "TimerWindowDestroy" | "PingDestroy"
            );
            if allowed {
                let mut start = i + 2;
                let mut after = tree.closes[i + 1];
                while token(start) == "(" && tree.closes[start] + 1 == after {
                    start += 1;
                    after -= 1;
                }
                if let Some(site) = resolve(start) {
                    if site.after == after {
                        self.destroyed.insert(site.key);
                    }
                }
            } else if matches!(
                t.text,
                "ObjectiveDestroyAll" | "TimerWindowDestroyAll" | "PingDestroyAll"
            ) && (i == 0 || token(i - 1) != "void")
            {
                self.destroyed_all.insert(match t.text {
                    "ObjectiveDestroyAll" => "Objective",
                    "TimerWindowDestroyAll" => "TimerWindow",
                    _ => "Ping",
                });
            }
        } else if (i == 0 || matches!(token(i - 1), "{" | "}" | ";" | ":"))
            && (t.text.starts_with("gv_") || scripts.contains(t.text))
        {
            if let Some(site) = resolve(i) {
                let at = site.after;
                if token(at) == "="
                    && token(at + 1) == "ObjectiveLastCreated"
                    && token(at + 2) == "("
                    && token(at + 3) == ")"
                    && token(at + 4) == ";"
                {
                    self.objectives.insert(site.key);
                }
            }
        }
    }
}

impl Evidence {
    fn observe(&mut self, site: Place, kind: Target) {
        match kind {
            Target::Board => {
                self.boards.insert(site.key);
            }
            Target::Handle(kind) => {
                self.hints
                    .entry(site.key)
                    .and_modify(|previous| {
                        if *previous != kind {
                            *previous = "Ambiguous"
                        }
                    })
                    .or_insert(kind);
            }
        }
    }

    /// Lifetime and type inference must agree on the exact member, even
    /// when a computed index contains another array or a multi-argument call.
    pub fn collect_map(
        &mut self,
        source: &str,
        script_roots: &HashSet<String>,
    ) -> Result<Lifetime, String> {
        let mut facts = Lifetime::default();
        self.scan(source, None, Some((script_roots, &mut facts)))?;
        Ok(facts)
    }
    pub fn collect(&mut self, source: &str, roots: Option<&HashSet<String>>) -> Result<(), String> {
        self.scan(source, roots, None)
    }

    fn scan(
        &mut self,
        source: &str,
        roots: Option<&HashSet<String>>,
        mut lifetime: Option<(&HashSet<String>, &mut Lifetime)>,
    ) -> Result<(), String> {
        let tree = Syntax::parse(source)?;
        let ts = &tree.items;
        if let Some((_, facts)) = lifetime.as_mut() {
            // Count identifiers, including declarations. A one-use revealer
            // still needs a runtime null guard for unobserved external writes.
            let mut counts = std::collections::HashMap::new();
            for item in ts.iter().filter(|item| item.kind == Kind::Name) {
                counts
                    .entry(item.text)
                    .and_modify(|seen| *seen = false)
                    .or_insert(true);
            }
            facts.single_use = counts
                .into_iter()
                .filter(|(_, unique)| *unique)
                .map(|(key, _)| key.to_string())
                .collect();
        }
        let token = |i: usize| ts.get(i).map_or("", |t| t.text);
        let canonical = |i| {
            let name = token(i);
            // The library wrappers keep the native's first argument and
            // result. Only unwrap this reserved namespace for script roots.
            if roots.is_some() && name.starts_with("UMSL47_Dialog") {
                &name["UMSL47_".len()..]
            } else {
                name
            }
        };
        for (i, t) in ts.iter().enumerate() {
            if t.kind != Kind::Name || i > 0 && token(i - 1) == "." {
                continue;
            }
            if let Some((scripts, facts)) = lifetime.as_mut() {
                facts.observe(&tree, i, scripts);
            }
            if token(i + 1) == "(" {
                self.creates_board |= t.text == "BoardCreate";
                if let Some(kind) = operand(canonical(i)) {
                    if let Some(site) = place(&tree, i + 2, roots) {
                        if matches!(token(site.after), "," | ")") {
                            self.observe(site, kind);
                        }
                    }
                }
            } else if let Some(site) = place(&tree, i, roots) {
                if token(site.after) != "=" {
                    continue;
                }
                let rhs = site.after + 1;
                let call = token(rhs + 1) == "(";
                if let Some(kind) = assignment(canonical(rhs), call) {
                    let end = if call {
                        tree.closes[rhs + 1] + 1
                    } else {
                        rhs + 1
                    };
                    if matches!(token(end), ";" | "," | ")" | "") {
                        self.observe(site, kind);
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_and_uses_are_structural() {
        let mut data = Evidence::default();
        data.collect(
            r#"
            int gv_panel = c_invalidDialogId;
            gv_grid[get(a[b], 2)].entry [j] = DialogControlLastCreated();
            DialogControlSetVisible(gv_table[i].button,players,true);
            DialogDestroy(gv_panel);
            gv_board = BoardCreate(1);
            // gv_panel=PingLastCreated();
            string s="gv_other = DialogLastCreated();";
            gv_not=DialogCreateCustom();
            gv_math=DialogLastCreated()+1;
            other.gv_shadow=PingLastCreated();
        "#,
            None,
        )
        .unwrap();
        assert_eq!(
            data.hints,
            BTreeMap::from([
                ("gv_panel".into(), "Dialog"),
                ("gv_grid[].entry[]".into(), "Control"),
                ("gv_table[].button".into(), "Control")
            ])
        );
        assert!(data.creates_board && data.boards.contains("gv_board"));
    }

    #[test]
    fn library_roots_share_conflicts_across_sources() {
        let mut data = Evidence::default();
        let roots = HashSet::from(["record".to_string()]);
        data.collect(
            "record.item=UMSL47_DialogControlLastCreated(); other.record=DialogLastCreated();",
            Some(&roots),
        )
        .unwrap();
        assert_eq!(data.hints["record.item"], "Control");
        data.collect("DialogSetSize(record.item, 5, 6);", Some(&roots))
            .unwrap();
        assert_eq!(data.hints["record.item"], "Ambiguous");
        assert_eq!(data.hints.len(), 1);
    }
    #[test]
    fn lifetime_tracks_whole_members_without_folding_unrelated_calls() {
        let mut data = Evidence::default();
        let roots = HashSet::from(["owner".into()]);
        let lifetime = data
            .collect_map(
                r#"
          native void PingDestroyAll();
          string noise="TimerWindowDestroyAll()";
          // ObjectiveDestroyAll();
          void Run() {
             gv_goals[Find(index[k],i)].task=ObjectiveLastCreated ( );
             gv_offset = ObjectiveLastCreated()+1;
             owner.goal = ObjectiveLastCreated();
             TimerWindowDestroy((gv_countdowns[indices[i]].window));
             PingDestroy(owner.markers[3]);
             PingDestroy(gv_not_a_handle + 1);
             other.ObjectiveDestroy(gv_unrelated);
             ObjectiveDestroyAll();
          }
        "#,
                &roots,
            )
            .unwrap();
        assert_eq!(
            lifetime.destroyed,
            HashSet::from(["gv_countdowns[].window".into(), "owner.markers[]".into()])
        );
        assert_eq!(lifetime.destroyed_all, HashSet::from(["Objective"]));
        assert_eq!(
            lifetime.objectives,
            HashSet::from(["gv_goals[].task".into(), "owner.goal".into()])
        );
    }
}
