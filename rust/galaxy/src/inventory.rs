//! Custom scripts, external libraries and GUI storage all terminate in
//! storage::expand. Only collection of declarations differs by source.
pub mod dialog_projection;
pub mod dialogs;
pub mod domains;
pub mod factories;
pub mod identity;
pub mod lifetime;
pub mod origins;
pub mod policy;
pub mod project;
pub mod projection;
pub mod publication;
pub mod readers;
pub mod region_keys;
pub mod regions;
pub mod retention;
pub mod scope;
pub mod selection;
pub mod shapes;
pub mod slots;
pub mod startup;
pub mod startup_controls;
pub mod stock;
pub mod subscriptions;
pub mod values;
pub mod widget_sites;
use crate::declarations::{self, Detail};
use crate::storage::{expand, Decl, Field};
use std::collections::{HashMap, HashSet};

pub type Variable = (String, String, Vec<Vec<String>>);
pub type Alias = (String, String, Vec<String>);
pub type Constant = (String, Vec<String>);

#[derive(Debug)]
pub struct Inventory {
    pub fields: Vec<Field>,
    pub roots: HashSet<String>,
    pub handles: HashSet<String>,
    pub external_sizes: HashMap<String, i32>,
}

#[derive(Default)]
struct Sizes(HashMap<String, i32>);

impl Sizes {
    fn resolve<T: AsRef<str>>(&self, expr: &[T]) -> Option<i64> {
        crate::integer::fold(expr, |key| self.0.get(key).copied()).map(i64::from)
    }

    fn from_constants(constants: &[Constant]) -> Self {
        let mut sizes = Self::default();
        for (name, expr) in constants {
            // A forward reference is unknown at the declaration site.
            let value = sizes.resolve(expr);
            if let Some(size) = value {
                sizes.0.insert(name.clone(), size as i32);
            } else {
                sizes.0.remove(name);
            }
        }
        sizes
    }

    fn members(&self, body: &str) -> Result<Vec<Decl>, String> {
        let mut fields = Vec::new();
        for decl in declarations::declarations(body)? {
            let Detail::Variable { kind, dimensions } = decl.detail else {
                return Err(format!(
                    "Invalid nested declaration {} at line {}",
                    decl.name, decl.line
                ));
            };
            let dims = dimensions.iter().map(|d| self.resolve(d)).collect();
            fields.push((decl.name.to_owned(), kind.to_owned(), dims));
        }
        Ok(fields)
    }

    fn alias_dimension(&self, text: &str) -> Result<Option<i64>, String> {
        let ts = crate::tokens(text)
            .map(|t| t.map(|x| x.text))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(self.resolve(&ts))
    }
}

pub fn inventory(
    constants: Vec<Constant>,
    records: Vec<(String, String)>,
    variables: Vec<Variable>,
    aliases: Vec<Alias>,
) -> Result<Inventory, String> {
    let sizes = Sizes::from_constants(&constants);
    let mut defs = Vec::new();
    for (name, body) in records {
        defs.push((name, sizes.members(&body)?));
    }
    let mut typedefs = Vec::new();
    for (name, kind, dims) in aliases {
        let axes = dims
            .iter()
            .map(|expr| sizes.alias_dimension(expr))
            .collect::<Result<_, _>>()?;
        typedefs.push((name, kind, axes));
    }
    let mut roots = HashSet::new();
    let mut globals = Vec::new();
    for (kind, name, dims) in variables {
        if !roots.insert(name.clone()) {
            return Err(format!("Ambiguous script global {name}"));
        }
        let axes = dims.iter().map(|expr| sizes.resolve(expr)).collect();
        globals.push((name, kind, axes));
    }
    let fields = expand(&globals, &defs, &typedefs)?;
    // Only scalar top-level trigger handles participate in direct binding.
    let handles = fields
        .iter()
        .filter(|(path, kind, axes)| kind == "trigger" && axes.is_empty() && roots.contains(path))
        .map(|(path, _, _)| path.clone())
        .collect();
    let external_sizes = sizes
        .0
        .into_iter()
        .filter(|(name, size)| name.starts_with("lib") && *size > 0)
        .collect();
    Ok(Inventory {
        fields,
        roots,
        handles,
        external_sizes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn composed_dimensions_and_direct_events() {
        let data = inventory(
            vec![
                ("N".into(), vec!["2".into()]),
                ("libSize".into(), vec!["N".into(), "+".into(), "3".into()]),
            ],
            vec![("Child".into(), "Handle t; int[libSize] values;".into())],
            vec![
                ("Grid".into(), "group".into(), vec![vec!["N".into()]]),
                ("Handle".into(), "onClick".into(), vec![]),
            ],
            vec![
                ("Grid".into(), "Child".into(), vec!["N + 1".into()]),
                ("Handle".into(), "trigger".into(), vec![]),
            ],
        )
        .unwrap();
        assert_eq!(data.handles, HashSet::from(["onClick".into()]));
        assert_eq!(data.external_sizes, HashMap::from([("libSize".into(), 5)]));
        assert_eq!(data.fields[1].0, "group[i0][i1].values[i2]");
        assert_eq!(
            data.fields[1]
                .2
                .iter()
                .map(|(_, n)| n.as_str())
                .collect::<Vec<_>>(),
            ["2", "3", "5"]
        );
    }
    #[test]
    fn forward_constants_are_not_guessed() {
        let data = inventory(
            vec![
                ("N".into(), vec!["F".into()]),
                ("F".into(), vec!["2".into()]),
            ],
            vec![],
            vec![("int".into(), "a".into(), vec![vec!["N".into()]])],
            vec![],
        )
        .unwrap();
        assert_eq!(data.fields[0].1, "DynamicArray");
    }
    #[test]
    fn reject_repeated_roots() {
        let var = ("int".to_owned(), "x".to_owned(), vec![]);
        assert_eq!(
            inventory(vec![], vec![], vec![var.clone(), var], vec![]).unwrap_err(),
            "Ambiguous script global x"
        );
    }
}
