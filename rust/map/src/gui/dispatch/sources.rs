//! A single ordered inventory for include files, editable custom scripts and
//! generated eventless actions. A callback has one owner even if the script
//! is also present in the runnable export.
use super::{
    local::{Binding, Output, Project},
    Environment, Worker,
};
use std::collections::{BTreeSet, HashMap, HashSet};
use ums_galaxy::{
    effects::Effects,
    frames::{
        publish::{self, Callbacks},
        registrations::{Index, Names},
    },
    triggers::Registration,
};
use ums_recovery::{
    analysis::{callbacks, Analysis},
    mirrors::Targets,
    Failure,
};

pub struct Files {
    pub includes: Vec<(String, String)>,
    pub scripts: Vec<(String, String)>,
}

enum Origin {
    Include(usize),
    Script(usize, Targets),
    Generated(Targets),
}

pub struct Plan<'a> {
    source: &'a str,
    code: &'a str,
    entries: Vec<Registration>,
    index: Option<Index>,
    callbacks: Option<callbacks::Callbacks>,
    paths: Vec<String>,
    files: Vec<(String, bool)>,
    origins: Vec<Origin>,
    first: usize,
    floor: u32,
}

pub struct Compiled<'a> {
    plan: Plan<'a>,
    out: Output,
}

pub struct Published {
    pub code: String,
    pub includes: Vec<(usize, String)>,
    pub scripts: Vec<(usize, String)>,
    pub workers: Vec<Worker>,
    pub routes: Callbacks,
    pub links: Links,
}

/// Carry registration identity unchanged from the local compiler through
/// recursive editor planning and final lazy callback installation.
pub struct Links {
    pub bindings: Vec<Binding>,
    pub lazy: BTreeSet<String>,
    pub recursive: Vec<(String, u32)>,
    pub floor: u32,
}

// Strip only a common prefix of ASCII spaces and tabs. A tab is not
// interchangeable with a sequence of spaces in an authored script.
fn unindent(text: &str) -> String {
    let mut prefix = None;
    for line in text.split('\n') {
        let n = line.len() - line.trim_start_matches([' ', '\t']).len();
        if n == line.len() {
            continue;
        }
        let current = &line[..n];
        prefix = Some(match prefix {
            None => current,
            Some(previous) => {
                &current[..current
                    .bytes()
                    .zip(str::bytes(previous))
                    .take_while(|(a, b)| a == b)
                    .count()]
            }
        });
    }
    let indent = prefix.unwrap_or_default();
    text.split('\n')
        .map(|s| {
            if s.trim_matches([' ', '\t']).is_empty() {
                ""
            } else {
                s.strip_prefix(indent).unwrap_or(s)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim_matches(['\r', '\n'])
        .to_owned()
}

impl Files {
    #[allow(clippy::too_many_arguments)]
    pub fn discover<'a>(
        self,
        tree: &mut Analysis<'_>,
        source: &'a str,
        code: &'a str,
        effects: &Effects,
        helpers: Names,
        mut waits: Names,
        first: usize,
    ) -> Result<Plan<'a>, Failure> {
        waits.extend(helpers.iter().cloned());
        let entries = tree.callback_entries(source, &waits)?;
        let floor = first
            .checked_add(entries.len())
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| Failure::InvalidPlan("Callback owner range overflow".into()))?;
        let mut plan = Plan {
            floor,
            source,
            code,
            entries,
            index: None,
            callbacks: None,
            paths: vec![],
            files: vec![],
            origins: vec![],
            first,
        };
        if plan.entries.is_empty() {
            return Ok(plan);
        }
        plan.index = Some(Index::scan(source).map_err(Failure::InvalidPlan)?);
        let mut occupied = HashSet::new();
        for (i, (path, text)) in self.includes.into_iter().enumerate() {
            occupied.insert(path.to_lowercase());
            plan.add(path, text, Origin::Include(i));
        }
        let mut paths = vec![];
        let mut blocks = vec![];
        for (i, (id, text)) in self.scripts.into_iter().enumerate() {
            let path = format!("Triggers/{id}.galaxy");
            if !text.is_empty() && occupied.insert(path.to_lowercase()) {
                paths.push((i, path));
                blocks.push(text);
            }
        }
        let (selected, lazy) = tree.select_mirrors(code, &blocks, &plan.entries)?;
        for (i, targets) in selected {
            let (position, path) = &paths[i];
            plan.add(
                path.clone(),
                unindent(&blocks[i]),
                Origin::Script(*position, targets),
            );
        }
        if let Some((text, targets)) = lazy {
            plan.add(
                "@generated-lazy-callbacks".into(),
                text,
                Origin::Generated(targets),
            );
        }
        if !plan.files.is_empty() {
            plan.callbacks = Some(tree.local_callbacks(
                effects,
                plan.files.clone(),
                plan.entries.clone(),
                source,
                helpers,
            )?);
        }
        Ok(plan)
    }
}

impl<'a> Plan<'a> {
    fn add(&mut self, path: String, text: String, origin: Origin) {
        self.paths.push(path);
        self.files
            .push((text, matches!(origin, Origin::Generated(_))));
        self.origins.push(origin);
    }
    pub fn floor(&self) -> u32 {
        self.floor
    }
    pub fn compile(
        self,
        ast: &mut Analysis<'_>,
        env: Environment<'_>,
        controls: &HashMap<String, Names>,
    ) -> Result<Compiled<'a>, Failure> {
        if env.floor != self.floor || env.frame.source.code != self.source {
            return Err(Failure::InvalidPlan(
                "Stale local callback environment".into(),
            ));
        }
        let out = if let (Some(callbacks), Some(index)) = (&self.callbacks, &self.index) {
            let project = Project {
                callbacks,
                index,
                paths: &self.paths,
                files: &self.files,
                controls,
            };
            project.compile(ast, env, self.first)?
        } else {
            Output::default()
        };
        Ok(Compiled { plan: self, out })
    }
}

impl Compiled<'_> {
    pub fn publish(self, tree: &mut Analysis<'_>, closed: bool) -> Result<Published, Failure> {
        let Self { plan, out } = self;
        let floor = plan.floor;
        let resolved = out.bindings.iter().cloned().collect::<publish::Bindings>();
        let exported = resolved.keys().cloned().collect();
        let routes = tree.lazy_routes(plan.source, &exported, closed)?;
        let workers = out
            .workers
            .iter()
            .filter(|w| w.2.is_none())
            .map(|w| (w.0, w.1.clone()))
            .collect();
        let mut result = publish::callbacks(
            plan.index.as_ref(),
            &plan.entries,
            &resolved,
            &routes.private,
            &workers,
            routes.closed,
        );
        result.notes.splice(0..0, out.notes);
        let mut lazy = routes.private.into_keys().collect::<BTreeSet<_>>();
        let mut includes = vec![];
        let mut scripts = vec![];
        let mut blocks = vec![];
        let mut updates = out.updates.into_iter().collect::<HashMap<_, _>>();
        for (i, origin) in plan.origins.into_iter().enumerate() {
            let targets = match origin {
                Origin::Include(index) => {
                    if let Some(text) = updates.remove(&i) {
                        includes.push((index, text));
                    }
                    continue;
                }
                Origin::Generated(targets) => {
                    lazy.extend(targets.keys().cloned());
                    targets
                }
                Origin::Script(index, targets) => {
                    if let Some(text) = updates.get(&i) {
                        scripts.push((index, text.clone()));
                    }
                    targets
                }
            };
            if targets.keys().any(|name| resolved.contains_key(name)) {
                let text = updates
                    .remove(&i)
                    .ok_or_else(|| Failure::InvalidPlan("Missing callback source edit".into()))?;
                blocks.push((text, targets));
            }
        }
        if !updates.is_empty() {
            return Err(Failure::InvalidPlan("Unowned callback edit".into()));
        }
        let code = if blocks.is_empty() {
            plan.code.to_owned()
        } else {
            tree.sync_mirrors(plan.code, &blocks, &resolved)?
        };
        let recursive = out
            .workers
            .iter()
            .filter(|w| w.2.is_some())
            .map(|w| (w.1.clone(), w.0))
            .collect();
        Ok(Published {
            code,
            includes,
            scripts,
            workers: out.workers,
            routes: result,
            links: Links {
                bindings: out.bindings,
                lazy,
                recursive,
                floor,
            },
        })
    }
}
