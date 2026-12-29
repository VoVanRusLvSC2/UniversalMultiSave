//! Build a single map + include graph before specializing a suspended call.
//! The same lexical owners determine region aliases and event dependencies.
use super::{dependencies, HelpersIndex};
use crate::{
    effects::{Declaration, Effects, OwnedCall, Summary},
    frames::barriers::{extents, Constants},
    inline::{Definition, Helpers, Names},
    inventory::readers,
    source::ScalarText,
};

pub type Syntax = (Vec<Declaration>, Vec<OwnedCall>);
pub type Named = (String, Definition);

struct Candidate<'a> {
    name: String,
    line: usize,
    kind: String,
    arguments: &'a str,
    body: &'a str,
}

impl Candidate<'_> {
    fn original(&self) -> Definition {
        (self.kind.clone(), self.arguments.into(), self.body.into())
    }
}

fn generated(name: &str) -> bool {
    name == "InitMap"
        || ["libA55E0401_", "gt_", "UMS", "ums_"]
            .iter()
            .any(|p| name.starts_with(p))
        || name
            .strip_prefix("lib")
            .is_some_and(|s| s.rfind("_gt_").is_some_and(|i| i > 0))
}

pub struct Candidates<'a> {
    definitions: Vec<Candidate<'a>>,
    blocked: Names,
    contextual: Names,
    player: Names,
}

pub struct Graph {
    pub index: HelpersIndex,
    pub ordered: Vec<String>,
    pub blocked: Names,
    pub readers: Vec<readers::Definition>,
}

impl<'a> Candidates<'a> {
    pub fn collect(
        effects: &Effects,
        map: (&'a str, Option<Syntax>),
        includes: (&'a str, Option<Syntax>),
    ) -> Result<Self, String> {
        let mut definitions = Vec::new();
        let mut graph: Vec<Summary> = Vec::new();
        for (is_map, (source, syntax)) in [(true, map), (false, includes)] {
            if !source.contains('{') {
                continue;
            }
            let view = ScalarText::new(source);
            for f in effects.functions(source, syntax)? {
                // Only MapScript has generated handlers. The same names in
                // local libraries denote ordinary user-defined functions.
                if is_map && generated(&f.name) {
                    continue;
                }
                let calls = f.calls.into_iter().map(|(name, _)| name).collect();
                graph.push((f.name.clone(), calls, !f.waits.is_empty()));
                definitions.push(Candidate {
                    name: f.name,
                    line: f.line,
                    kind: f.kind,
                    arguments: view.slice(f.arguments.0, f.arguments.1),
                    body: view.slice(f.body.0, f.body.1),
                });
            }
        }
        let (blocked, contextual, player) = dependencies(graph);
        Ok(Self {
            definitions,
            blocked,
            contextual,
            player,
        })
    }

    pub fn needs_dimensions(&self) -> bool {
        self.definitions
            .iter()
            .any(|f| f.body.contains('[') && self.blocked.contains(&f.name))
    }

    pub fn resolve(self, globals: &Constants, libraries: Vec<Named>) -> Result<Graph, String> {
        let mut ordinary = Helpers::new();
        let mut player = Helpers::new();
        let mut ordered = vec![];
        let mut readers = vec![];
        let mut owned = Names::new();
        for f in self.definitions {
            // Even a non-suspending local override shadows the external definition.
            let unique = owned.insert(f.name.clone());
            readers.push(readers::Definition {
                name: f.name.clone(),
                declaration: f.arguments.contains("region").then(|| f.original()),
            });
            if self.player.contains(&f.name) {
                player.insert(f.name.clone(), f.original());
            }
            if self.blocked.contains(&f.name) {
                if !unique {
                    return Err(format!("Ambiguous helper {} at line {}", f.name, f.line));
                }
                let body = if f.body.contains('[') {
                    extents(f.body, globals.clone())
                } else {
                    f.body.into()
                };
                ordered.push(f.name.clone());
                ordinary.insert(f.name, (f.kind, f.arguments.into(), body));
            }
        }
        for (name, value) in libraries {
            // WaitForTimer must retain the concrete timer identity in the scheduler.
            if name != "libNtve_gf_WaitForTimer" && !owned.contains(&name) {
                ordered.push(name.clone());
                ordinary.insert(name, value);
            }
        }
        Ok(Graph {
            index: HelpersIndex::new(ordinary, self.contextual, player),
            ordered,
            blocked: self.blocked,
            readers,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dependency(name: &str) -> Named {
        (name.into(), ("void".into(), "".into(), "Wait(3,0);".into()))
    }

    #[test]
    fn library_shadowing_and_context_use_the_same_source_owners() {
        let map = "// 🌐\nvoid InitMap(){Wait(1,0);} void InitMapA(){gt_Task();}\n\
                   void Local(){} void Reader(region r){EventPlayer();}";
        let local = "void gt_Task(){ Reader(null); Wait(1,0); }";
        let result = Candidates::collect(&Effects::catalog(), (map, None), (local, None))
            .unwrap()
            .resolve(
                &Constants::new(),
                vec![
                    dependency("Local"),
                    dependency("Other"),
                    dependency("libNtve_gf_WaitForTimer"),
                ],
            )
            .unwrap();
        assert_eq!(result.ordered, ["InitMapA", "gt_Task", "Other"]);
        assert_eq!(result.index.contextual.len(), 3);
        assert!(result.index.player.contains_key("InitMapA"));
        assert!(!result.index.ordinary.contains_key("Reader"));
        assert_eq!(result.readers.len(), 4);
        assert_eq!(
            result.readers[2].declaration.as_ref().unwrap().1,
            "region r"
        );
        assert_eq!(result.index.ordinary["InitMapA"].2, "gt_Task();");
    }

    #[test]
    fn extents_are_private_and_duplicate_wait_owners_fail_closed() {
        let map = "void A(){\nconst int N = 2;\nint[N] a;\nWait(1,0);\n}\n\
                   void B(){\nint[N] b;\nA();\n}";
        let effects = Effects::catalog();
        let candidates = Candidates::collect(&effects, (map, None), ("", None)).unwrap();
        assert!(candidates.needs_dimensions());
        let graph = candidates
            .resolve(&Constants::from([("N".into(), 4)]), vec![])
            .unwrap();
        assert!(graph.index.ordinary["A"].2.contains("int[2] a;"));
        assert!(graph.index.ordinary["B"].2.contains("int[4] b;"));
        let duplicate = Candidates::collect(&effects, (map, None), ("\nvoid B(){}", None)).unwrap();
        assert!(
            matches!(duplicate.resolve(&Constants::new(), vec![]),Err(e) if e == "Ambiguous helper B at line 2")
        );
    }
}
