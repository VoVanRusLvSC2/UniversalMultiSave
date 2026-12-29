//! Split recursive edges and large call trees into resumable workers. IDs are
//! allocated in source traversal order. A failed plan never reserves an ID.
pub mod inventory;
use crate::inline::{expand, generic, parameter, Helpers, Names, Sites};
use crate::{
    calls::{arguments, Syntax},
    effects::{suspending, Summary},
    frames::{entry::Catalog, sections, MAX_OWNERS},
};
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FrameRecursive")));
pub type Owners = HashMap<String, u32>;
pub type Entry = (String, u32, String, String);
pub type Plan = (String, Sites, Vec<Entry>);

fn event(name: &str) -> bool {
    name.starts_with("Event") || name == "TriggerGetCurrent"
}

/// Include transitive reads through functions without waits. Only the player
/// response can currently cross a trigger boundary in a synthetic argument.
pub fn dependencies(mut graph: Vec<Summary>) -> (Names, Names, Names) {
    let blocked = suspending(&graph);
    for (_, calls, root) in &mut graph {
        *root = calls.iter().any(|name| event(name));
    }
    let contextual = suspending(&graph);
    for (_, calls, root) in &mut graph {
        *root = calls
            .iter()
            .any(|name| event(name) && name != "EventPlayer");
    }
    let other = suspending(&graph);
    let player = contextual.difference(&other).cloned().collect();
    (blocked, contextual, player)
}

pub struct HelpersIndex {
    ordinary: Helpers,
    contextual: Names,
    player: Helpers,
    combined: OnceLock<Helpers>,
}

impl HelpersIndex {
    pub fn new(ordinary: Helpers, contextual: Names, player: Helpers) -> Self {
        Self {
            ordinary,
            contextual,
            player,
            combined: OnceLock::new(),
        }
    }
    pub fn contextual(&self) -> &Names {
        &self.contextual
    }

    pub fn definitions(&self, partition: bool) -> &Helpers {
        if !partition || self.player.is_empty() {
            return &self.ordinary;
        }
        self.combined.get_or_init(|| {
            let mut helpers = self.player.clone();
            helpers.extend(self.ordinary.clone());
            helpers
        })
    }

    pub fn plan(
        &self,
        body: &str,
        floor: u32,
        ids: Owners,
        partition: bool,
        catalog: &Catalog,
    ) -> Result<Plan, String> {
        let mut pool = Pool {
            index: self,
            floor,
            ids,
            partition,
            pending: vec![],
            slots: HashMap::new(),
        };
        let (source, sites) = pool.lower(body, None)?;
        let mut entries = vec![];
        while let Some(name) = pool.pending.pop() {
            let owner = pool.ids[&name];
            let mut vars = vec![];
            let mut prologue = String::new();
            for (i, kind) in pool.slots[&name].iter().enumerate() {
                let var = format!("uwArg{owner}_{i}");
                prologue.push_str(&format!("{kind} {var};\n"));
                vars.push(var);
            }
            let kind = &self.definitions(partition)[&name].0;
            let entry =
                PARTS[kind.as_str()].replace("$call", &format!("{name}({})", vars.join(",")));
            let (mut flat, _) = pool.lower(&entry, Some(&name))?;
            if pool.lifted(&name) {
                let (rewritten, responses) = catalog.capture(&flat, false)?;
                if responses != [("int".into(), "uwEventPlayer".into(), "EventPlayer()".into())] {
                    return Err("unresolved synthetic event context".into());
                }
                let init = PARTS["player"].replace("$owner", &owner.to_string());
                let (pre, actions) = super::action_section::actions(&rewritten)
                    .ok_or("missing recursive action section")?;
                flat = format!("int uwEventPlayer;\n{pre}{init}{actions}");
                prologue.push_str(&format!("int uwArg{owner}_99;\n"));
            }
            entries.push((name, owner, prologue, flat));
        }
        Ok((source, sites, entries))
    }
}

struct Pool<'a> {
    index: &'a HelpersIndex,
    floor: u32,
    ids: Owners,
    partition: bool,
    pending: Vec<String>,
    slots: HashMap<String, Vec<String>>,
}

impl Pool<'_> {
    fn lifted(&self, name: &str) -> bool {
        self.partition && self.index.player.contains_key(name)
    }

    fn lower(&mut self, body: &str, root: Option<&str>) -> Result<(String, Sites), String> {
        let defs = self.index.definitions(self.partition);
        expand(body, defs, |name, args, dest, recursive| {
            if !recursive
                && (!self.partition
                    || Some(name) == root
                    || !self.index.ordinary.contains_key(name))
            {
                return Ok(None);
            }
            if dest.is_some() && (!self.partition || defs[name].0 != "bool") {
                return if recursive {
                    Err(format!("recursive call to {name}"))
                } else {
                    Ok(None)
                };
            }
            if !self.slots.contains_key(name) {
                match self.parameters(name) {
                    Ok(fields) => {
                        self.slots.insert(name.into(), fields);
                    }
                    Err(_) if !recursive => return Ok(None),
                    Err(msg) => return Err(msg),
                }
            }
            if (defs[name].0 == "bool") != dest.is_some() {
                return Err("invalid recursive result destination".into());
            }
            self.invoke(name, args, dest).map(Some)
        })
    }

    fn parameters(&self, name: &str) -> Result<Vec<String>, String> {
        let (kind, params, inner) = &self.index.definitions(self.partition)[name];
        if !matches!(kind.as_str(), "void" | "bool")
            || !self.lifted(name)
                && (self.index.contextual.contains(name)
                    || Syntax::parse(inner)?.calls("").any(|call| event(call.name)))
        {
            return Err("recursive frame needs a void entry without event reads".into());
        }
        let mut fields = vec![];
        for spec in arguments(params)? {
            let (ty, _) = parameter(spec).ok_or("unsupported recursive argument type")?;
            if !generic(ty) && ty != "playergroup" {
                return Err("unsupported recursive argument type".into());
            }
            fields.push(ty.into());
        }
        if self.lifted(name) && fields.len() >= 100 {
            return Err("no event argument slot".into());
        }
        Ok(fields)
    }

    fn invoke(&mut self, name: &str, args: &[&str], dest: Option<&str>) -> Result<String, String> {
        if self.slots[name].len() != args.len() {
            return Err("recursive argument count mismatch".into());
        }
        let owner = if let Some(&known) = self.ids.get(name) {
            known
        } else {
            let next = MAX_OWNERS.saturating_sub(self.ids.len() as u32);
            if next == 0 || next < self.floor {
                return Err("no free continuation entries".into());
            }
            self.ids.insert(name.into(), next);
            self.pending.push(name.into());
            next
        };
        let mut text = String::new();
        for (i, arg) in args.iter().enumerate() {
            text.push_str(&format!("uwArg{owner}_{i}={arg};\n"));
        }
        if self.lifted(name) {
            text.push_str(&format!("uwArg{owner}_99=EventPlayer();\n"));
        }
        text.push_str(&PARTS["invoke"].replace("$owner", &owner.to_string()));
        if let Some(var) = dest {
            text.push('\n');
            text.push_str(&PARTS["receive"].replace("$dest", var));
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_pure_player_reads_cross_the_boundary() {
        let graph = vec![
            ("Choice".into(), vec!["Label".into()], true),
            ("Label".into(), vec!["EventPlayer".into()], false),
            (
                "Mixed".into(),
                vec!["Choice".into(), "EventUnit".into()],
                false,
            ),
        ];
        let (waiting, context, player) = dependencies(graph);
        assert!(waiting.contains("Mixed") && !waiting.contains("Label"));
        assert_eq!(context.len(), 3);
        assert_eq!(player, Names::from(["Choice".into(), "Label".into()]));
    }
    #[test]
    fn allocate_once_and_reuse_across_roots() {
        let index = HelpersIndex::new(
            Helpers::from([(
                "Again".into(),
                (
                    "void".into(),
                    "int i".into(),
                    "Wait(1,c_timeGame); Again(i);".into(),
                ),
            )]),
            Names::new(),
            Helpers::new(),
        );
        let root = "// Actions\nAgain(Next()); Again(Next());";
        let catalog = Catalog::default();
        let (text, _, entries) = index.plan(root, 1, Owners::new(), false, &catalog).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].1, MAX_OWNERS);
        assert_eq!(text.matches("Next()").count(), 2);
        let mut taken = Owners::from([("Existing".into(), MAX_OWNERS)]);
        assert!(index
            .plan(root, MAX_OWNERS, taken.clone(), false, &catalog)
            .unwrap_err()
            .contains("no free"));
        taken.insert("Again".into(), MAX_OWNERS - 1);
        let (text, _, entries) = index.plan(root, 1, taken, false, &catalog).unwrap();
        assert!(entries.is_empty());
        assert!(text.contains(&format!("TriggerExecute(uwMap[{}]", MAX_OWNERS - 1)));
    }
    #[test]
    fn mixed_event_context_remains_inline() {
        let index = HelpersIndex::new(
            Helpers::from([(
                "F".into(),
                (
                    "void".into(),
                    "".into(),
                    "Set(EventUnit()); Wait(1,c_timeGame);".into(),
                ),
            )]),
            Names::new(),
            Helpers::new(),
        );
        let (text, _, entries) = index
            .plan(
                "// Actions\nF();",
                1,
                Owners::new(),
                true,
                &Catalog::default(),
            )
            .unwrap();
        assert!(entries.is_empty());
        assert!(text.contains("EventUnit()"));
    }
}
