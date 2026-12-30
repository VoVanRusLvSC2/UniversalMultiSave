//! Plan the editable trigger tree and its Galaxy body together. No host
//! document changes until every owner and every source range is validated.
use super::{bindings, walk, Definition, Item};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use ums_galaxy::{
    frames::registrations::patch,
    presentation::{gui, leaves, replay::Journal, rewrite, Pass},
    source::ScalarText,
};
use ums_recovery::{analysis::Analysis, Failure};

pub type Tree = (Vec<Item>, bool, Vec<Definition>);
pub type PauseInput = (String, Tree, HashSet<usize>, HashSet<String>);
pub type PauseOutput = (String, String, Vec<(usize, usize, String)>);
fn links(tree: &Tree, names: &[String], library: &str) -> Result<HashMap<String, usize>, String> {
    let order = walk(&tree.0, tree.1, &tree.2, &HashSet::new())?;
    let prefix = if library.is_empty() {
        String::new()
    } else {
        if order.triggers.len() != names.len() {
            return Err(format!(
                "Unmatched GUI trigger declaration order in library {library}"
            ));
        }
        format!("lib{library}_")
    };
    Ok(bindings(&order.triggers, &tree.2, names, &prefix)
        .into_iter()
        .collect())
}

pub fn pause(code: &str, trees: Vec<PauseInput>) -> Result<PauseOutput, String> {
    let scopes = gui::inspect(code)?;
    let guard = gui::guard();
    let mut edits = vec![];
    let mut pending = vec![];
    let empty = gui::Scope::default();
    for (index, (library, tree, active, mut used)) in trees.into_iter().enumerate() {
        let scope = scopes.get(&library).unwrap_or(&empty);
        let owners = links(&tree, &scope.names, &library)?;
        for entry in &scope.entries {
            if !entry.pause {
                continue;
            }
            let Some(owner) = owners.get(&entry.name).filter(|id| active.contains(id)) else {
                continue;
            };
            let uid = format!("{:08X}", 0xAB250000 + entry.ordinal);
            if !used.insert(uid.clone()) {
                return Err("Pause action ID collision".into());
            }
            let at = entry.actions.0;
            edits.push((at, at, format!("\n    {guard}")));
            pending.push((index, *owner, uid));
        }
    }
    Ok((patch(code, edits)?, guard, pending))
}

pub type Call = (String, Vec<String>, HashSet<String>);
pub type Actions = HashMap<usize, Vec<Item>>;
pub type LeafEdits = Vec<(usize, String)>;
/// One ordered XML transaction per handler. Placed unit calls must be
/// inserted before the wrapper for that handler, not before all wrappers.
pub type Update = (usize, bool, LeafEdits, Option<(bool, String, String)>);
pub struct Document {
    pub tree: Tree,
    pub used: HashSet<String>,
    pub actions: Actions,
    pub calls: Vec<Call>,
    pub references: Vec<String>,
}

struct Calls<'a> {
    native: HashMap<&'a str, (usize, &'a Call)>,
    shared: HashSet<&'a str>,
}

impl<'a> Calls<'a> {
    fn index(rows: &'a [Call], references: &'a [String]) -> Self {
        let mut native = HashMap::new();
        let mut used = HashSet::new();
        let mut shared: HashSet<_> = references
            .iter()
            .map(String::as_str)
            .filter(|id| !used.insert(*id))
            .collect();
        for (i, row) in rows.iter().enumerate() {
            if native.insert(row.0.as_str(), (i, row)).is_some() {
                shared.insert(row.0.as_str());
            }
        }
        Self { native, shared }
    }
    fn private(&self, id: &str) -> Option<usize> {
        let (index, call) = self.native.get(id)?;
        (!id.is_empty() && !self.shared.contains(id) && call.1.len() == 1).then_some(*index)
    }
    fn captions(&self, refs: &[Item], actions: &str, after: &str) -> Option<LeafEdits> {
        let edits = leaves::captions(actions, after)?;
        let mut result = vec![];
        let mut seen = HashSet::new();
        for edit in &edits {
            if !seen.insert(edit.native) {
                continue;
            }
            let mut candidates = edits.iter().filter(|e| e.native == edit.native);
            for (kind, id) in refs {
                if kind != "FunctionCall" {
                    continue;
                }
                let Some((_, row)) = self.native.get(id.as_str()) else {
                    continue;
                };
                if !row.1.iter().any(|key| key == edit.native) {
                    continue;
                }
                let change = candidates.next()?;
                if !change.params.iter().all(|id| row.2.contains(*id)) {
                    return None;
                }
                result.push((self.private(id)?, change.script.to_owned()));
            }
            if candidates.next().is_some() {
                return None;
            }
        }
        Some(result)
    }

    fn catalog(
        &self,
        ast: &mut Analysis<'_>,
        refs: &[Item],
        body: &str,
    ) -> Result<Option<LeafEdits>, Failure> {
        let Some(lines) = leaves::direct_lines(body).filter(|lines| lines.len() == refs.len())
        else {
            return Ok(None);
        };
        let mut edits = vec![];
        for (line, (kind, id)) in lines.into_iter().zip(refs) {
            let changed = ast.observed_calls(line)?;
            if changed != line {
                let Some(index) = self.private(id).filter(|_| kind == "FunctionCall") else {
                    return Ok(None);
                };
                edits.push((index, changed));
            }
        }
        Ok(Some(edits))
    }
}

#[derive(Default)]
pub struct Output {
    pub code: String,
    pub runtime: String,
    pub repaint: String,
    pub(crate) per_player_repaint: Option<String>,
    pub report: String,
    pub changes: Vec<Update>,
}

#[derive(Default)]
struct Log {
    actors: HashSet<String>,
    recipes: Vec<(String, String)>,
    positions: HashMap<String, usize>,
    counts: BTreeMap<String, usize>,
}

impl Log {
    fn record(&mut self, log: Journal) {
        self.actors
            .extend(log.actors.into_iter().map(|(field, _)| field));
        // Repeated recipes update the first insertion, keeping bank order stable.
        for (key, call) in log.recipes {
            if let Some(&i) = self.positions.get(&key) {
                self.recipes[i].1 = call;
            } else {
                self.positions.insert(key.clone(), self.recipes.len());
                self.recipes.push((key, call));
            }
        }
        for name in log.counts {
            *self.counts.entry(name).or_default() += 1;
        }
    }
}

pub struct Options {
    pub cinema: bool,
    pub vision: bool,
    pub doodads: BTreeSet<i32>,
}

pub fn plan(
    ast: &mut Analysis<'_>,
    mut doc: Document,
    code: &str,
    runtime: &str,
    options: Options,
) -> Result<Output, Failure> {
    let mut out = Output::default();
    let mut log = Log::default();
    let (observed, first) = ast.observe_actions(runtime, options.vision, &options.doodads)?;
    log.record(first);
    let scope = gui::inspect(code)
        .map_err(Failure::InvalidPlan)?
        .remove("")
        .unwrap_or_default();
    let owners = links(&doc.tree, &scope.names, "").map_err(Failure::InvalidPlan)?;
    let source = ScalarText::new(code);
    let calls = Calls::index(&doc.calls, &doc.references);
    let mut patches = vec![];
    let mut helpers = vec![];
    for entry in scope.entries {
        let Some(&owner) = owners.get(&entry.name).filter(|_| entry.visual) else {
            continue;
        };
        let refs = doc.actions.get(&owner).map_or(&[][..], Vec::as_slice);
        let (start, end) = entry.actions;
        let original = source.slice(start, end);
        let (mut after, records) =
            ast.observe_actions(original, options.vision, &options.doodads)?;
        log.record(records);
        if options.cinema && entry.bookmarks != 0 {
            after = leaves::bookmark(entry.ordinal) + &after;
            out.report.push_str(&format!(
                "BookmarkGuard\t{}\t{}\n",
                entry.bookmarks, entry.name
            ));
        }
        if after == original {
            continue;
        }
        let uid = format!("{:08X}", 0xAB230000 + entry.ordinal);
        if !doc.used.insert(uid.clone()) {
            return Err(Failure::InvalidPlan(
                "Observation action ID collision".into(),
            ));
        }
        let mut actions = original;
        let placed;
        if leaves::campaign(actions).map_err(Failure::InvalidPlan)? {
            placed = rewrite(actions, Pass::Placed).map_err(Failure::InvalidPlan)?;
            if placed != original {
                actions = &placed;
            }
        }
        let needs_placed = actions != original;
        if after == actions {
            out.changes.push((owner, needs_placed, vec![], None));
            patches.push((start, end, after));
            continue;
        }
        if let Some(edits) = calls.captions(refs, actions, &after) {
            out.changes.push((owner, needs_placed, edits, None));
            patches.push((start, end, after));
            continue;
        }
        if let Some(tail) = leaves::tail(actions, &after) {
            let compatible = if tail.plain == actions {
                Some(vec![])
            } else if tail.plain == ast.observed_calls(actions)? {
                calls.catalog(ast, refs, tail.body)?
            } else {
                None
            };
            if let Some(edits) = compatible {
                out.changes.push((
                    owner,
                    needs_placed,
                    edits,
                    Some((false, uid, tail.record.trim().into())),
                ));
                patches.push((start, end, tail.merged));
                continue;
            }
        }
        let locals = source.slice(entry.locals.0, entry.locals.1);
        let (dispatch, handler, call) = leaves::worker(entry.ordinal, locals, &after);
        patches.push((entry.marker, end, dispatch));
        helpers.push(handler);
        out.changes
            .push((owner, needs_placed, vec![], Some((true, uid, call))));
    }
    out.code = patch(code, patches).map_err(Failure::InvalidPlan)?;
    out.runtime = observed + "\n" + &helpers.join("\n");
    (out.repaint, out.per_player_repaint) =
        gui::replay_variants(log.actors.into_iter().collect(), log.recipes);
    for (name, count) in log.counts {
        out.report.push_str(&format!("Observed\t{count}\t{name}\n"));
    }
    if out.report.is_empty() {
        out.report.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_guard_uses_library_local_ids_and_rejects_collisions() {
        let src="// 🐉\ntrigger libA_gt_Go;\nbool libA_gt_Go_Func(bool testConds,bool runActions){\n    // Actions\n    if (!runActions) {return true;}\n    Go();\n    return true;\n}";
        let id = ("Trigger".into(), "9".into());
        let tree = (
            vec![id.clone()],
            true,
            vec![(id, true, "Go".into(), vec![])],
        );
        let input = ("A".into(), tree, HashSet::from([0]), HashSet::new());
        let (after, guard, edits) = pause(src, vec![input.clone()]).unwrap();
        assert_eq!(edits, [(0, 0, "AB250000".into())]);
        assert_eq!(
            after,
            src.replace("\n    Go();", &format!("\n    {guard}\n    Go();"))
        );
        let mut collision = input.clone();
        collision.3.insert("AB250000".into());
        assert_eq!(
            pause(src, vec![collision]).unwrap_err(),
            "Pause action ID collision"
        );
        assert!(pause("", vec![input]).is_err());
    }
    #[test]
    fn caption_ownership_requires_private_parameters_and_a_unique_action() {
        let refs = vec![("FunctionCall".into(), "a".into())];
        let rows = vec![(
            "a".into(),
            vec!["00B542C6".into()],
            HashSet::from(["42".into()]),
        )];
        let uses = vec!["a".into(), "a".into()];
        let body = "    TransmissionSendForPlayerSelect(libFoo());";
        let changed =
            "    UMSX_TransmissionSendForPlayerSelect(StringExternal(\"Param/Value/42\"));";
        let calls = Calls::index(&rows, &uses[..1]);
        assert_eq!(
            calls.captions(&refs, body, changed),
            Some(vec![(0, changed.trim().into())])
        );
        assert!(calls
            .captions(&refs, body, &changed.replace("42", "43"))
            .is_none());
        assert!(Calls::index(&rows, &uses)
            .captions(&refs, body, changed)
            .is_none());
    }
}
