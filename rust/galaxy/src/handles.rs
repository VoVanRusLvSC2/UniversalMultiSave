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

    pub fn collect(&mut self, source: &str, roots: Option<&HashSet<String>>) -> Result<(), String> {
        let tree = Syntax::parse(source)?;
        let ts = &tree.items;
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
}
