//! File-private recovery recipes, including the single permitted startup
//! edge from the map to a library. Count identifier occurrences once.
use super::Alias;
use crate::{tokens, Kind};
use std::collections::{BTreeMap, HashMap, HashSet};

type Names = HashSet<String>;
type Pairs = BTreeMap<String, String>;

#[derive(Default)]
pub struct Facts {
    pub errors: bool,
    pub aliases: Vec<Alias>,
    pub literal: Pairs,
    pub derived: Pairs,
    pub reset: Pairs,
    pub startup: Vec<String>,
}

#[derive(Default)]
pub struct Scope {
    pub aliases: BTreeMap<String, (String, Vec<String>)>,
    pub include: Names,
    pub actions: Names,
    pub private: Names,
    pub imports: Names,
    pub literal: Pairs,
    pub derived: Pairs,
    pub reset: Pairs,
}

struct Usage {
    first: usize,
    count: usize,
    shared: bool,
}
type Symbols<'a> = HashMap<&'a str, Usage>;

fn symbols<'a>(sources: &'a [String], scope: &mut Scope) -> Result<Symbols<'a>, String> {
    let mut names = Symbols::new();
    if sources.len() == 1 {
        return Ok(names);
    }
    for (id, text) in sources.iter().enumerate() {
        for token in tokens(text) {
            let t = token.map_err(|e| e.to_string())?;
            if t.kind == Kind::Name {
                let use_ = names.entry(t.text).or_insert(Usage {
                    first: id,
                    count: 0,
                    shared: false,
                });
                use_.count += 1;
                use_.shared |= use_.first != id;
            } else if id > 0 && t.kind == Kind::String && t.text.starts_with("\"gf_") {
                scope.actions.insert(t.text[1..t.text.len() - 1].to_owned());
            }
        }
    }
    for (&name, usage) in &names {
        if usage.first != 0 || usage.shared {
            scope.include.insert(name.into());
        }
        if usage.first != 0 && !usage.shared {
            scope.private.insert(name.into());
        }
    }
    Ok(names)
}

pub fn resolve<E: From<String>>(
    sources: &[String],
    mut query: impl FnMut(usize, bool) -> Result<Facts, E>,
) -> Result<Scope, E> {
    let mut scope = Scope::default();
    let names = symbols(sources, &mut scope)?;
    let startup = scope.include.contains("DialogControlHookupStandard")
        && scope.include.len() > scope.private.len();
    let recipes = sources.iter().any(|text| {
        [
            "transmissionsource",
            "wavetarget",
            "aifilter",
            "waveinfo",
            "ActorScopeFromUnit",
            "AIUnitGetWave",
        ]
        .iter()
        .any(|kind| text.contains(kind))
    });
    let mut complete = true;
    for (id, text) in sources.iter().enumerate() {
        let reset =
            id != 0 && text.contains("null") && (text.contains("region") || text.contains("sound"));
        let init = id == 0 && startup;
        if !recipes && !init && !reset && !text.contains("typedef") {
            continue;
        }
        let facts = query(id, init)?;
        if facts.errors {
            complete = false;
            continue;
        }
        for (alias, kind, axes) in facts.aliases {
            let value = (kind, axes);
            if let Some(old) = scope.aliases.insert(alias.clone(), value.clone()) {
                if old != value {
                    return Err(format!("Ambiguous type alias {alias}").into());
                }
            }
        }
        if init {
            scope.imports.extend(facts.startup.into_iter().filter(|n| {
                names
                    .get(n.as_str())
                    .is_some_and(|u| u.shared && u.count == 2)
            }));
        }
        if reset {
            scope.reset.extend(
                facts
                    .reset
                    .into_iter()
                    .filter(|(k, _)| scope.private.contains(k.split(['.', '[']).next().unwrap())),
            );
        }
        if recipes && complete {
            // A mention of the constructor, handle or unit in a sibling
            // translation unit invalidates a file-local proof.
            let exclusive = |n: &str| names.get(n).is_none_or(|u| !u.shared && u.first == id);
            scope.derived.extend(
                facts
                    .derived
                    .into_iter()
                    .filter(|(n, owner)| exclusive(n) && exclusive(owner)),
            );
            scope
                .literal
                .extend(facts.literal.into_iter().filter(|(n, r)| {
                    exclusive(n)
                        && exclusive(r.split('(').next().unwrap())
                        && (!r.contains("Point(") || exclusive("Point"))
                }));
        }
    }
    if !complete {
        scope.derived.clear();
        scope.literal.clear();
    }
    Ok(scope)
}

pub fn conflicts(chain: &[String], shared: &Names, imports: &Names) -> bool {
    let Some((last, parents)) = chain.split_last() else {
        return true;
    };
    if last != "InitMap" {
        return true;
    }
    chain.iter().any(|name| {
        shared.contains(name) && (parents.last() != Some(name) || !imports.contains(name))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_startup_edge_is_exempt() {
        let sources = vec![
            "void InitMap(){Open(); Other(); Other();}".into(),
            "void Open(){DialogControlHookupStandard();} void Other(){} string s=\"gf_Load\";"
                .into(),
        ];
        let scope = resolve::<String>(&sources, |i, request| {
            assert_eq!(i, 0);
            assert!(request);
            Ok(Facts {
                startup: vec!["Open".into(), "Other".into()],
                ..Facts::default()
            })
        })
        .unwrap();
        assert_eq!(scope.imports, Names::from(["Open".into()]));
        assert!(scope.actions.contains("gf_Load"));
        assert!(!scope.private.contains("Open"));
        let shared = Names::from(["Open".into(), "Other".into()]);
        assert!(!conflicts(
            &["Open".into(), "InitMap".into()],
            &shared,
            &scope.imports
        ));
        assert!(conflicts(
            &["Other".into(), "Open".into(), "InitMap".into()],
            &shared,
            &scope.imports
        ));
    }
    #[test]
    fn sibling_aliases_and_parse_failures_invalidate_only_justified_claims() {
        let mut sources = vec![
            "unit leader;".into(),
            "aifilter f; wave w; region r; void F(){uses(leader);r=null;}".into(),
        ];
        let facts = |i: usize, _| {
            Ok::<_, String>(match i {
                1 => Facts {
                    derived: Pairs::from([("w".into(), "leader".into())]),
                    literal: Pairs::from([("f".into(), "AIFilter()".into())]),
                    reset: Pairs::from([("r.field".into(), "region".into())]),
                    ..Facts::default()
                },
                2 => Facts {
                    errors: true,
                    ..Facts::default()
                },
                _ => Facts::default(),
            })
        };
        let result = resolve(&sources, facts).unwrap();
        assert!(result.derived.is_empty() && result.literal.contains_key("f"));
        sources.push("void Unresolved(){}".into());
        let result = resolve(&sources, facts).unwrap();
        assert!(result.literal.is_empty() && result.reset.contains_key("r.field"));
    }
}
