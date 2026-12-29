//! Join the constructor inventory with the actual bank projection. If a
//! single child cannot be mapped, its owner must keep the live family.
use super::{Names, Publication};
use crate::transfer::registry::layout::declaration;
use std::collections::HashMap;

pub struct Field {
    pub path: String,
    pub kind: String,
    pub layout: usize,
}
pub struct Recipe {
    pub key: String,
    pub parent: String,
    pub creator: String,
    pub args: Vec<String>,
    pub offset: usize,
}
pub struct Binding {
    pub path: String,
    pub parent: String,
    pub recipe: usize,
}
#[derive(Default)]
pub struct Projection {
    pub bindings: Vec<Binding>,
    pub diagnostics: Vec<String>,
    pub order: Vec<usize>,
    pub artwork: bool,
}
impl Projection {
    pub fn build(
        fields: &[Field],
        recipes: &[Recipe],
        anonymous: &HashMap<String, Publication>,
    ) -> Self {
        let mut result = Self::default();
        let mut keys = vec![];
        let mut slots = HashMap::new();
        for field in fields {
            let key = declaration(&field.path);
            if slots.insert(key.clone(), field).is_none() {
                keys.push(key);
            }
        }
        let index: HashMap<_, _> = recipes
            .iter()
            .enumerate()
            .map(|(i, r)| (&r.key, i))
            .collect();
        let mut incomplete = Names::new();
        for row in recipes {
            let key = &row.key;
            let (owner, kind) = if row.parent.is_empty() {
                (key, "Dialog")
            } else {
                (&row.parent, "Control")
            };
            let valid = slots
                .get(owner)
                .zip(slots.get(key))
                .is_some_and(|(dialog, member)| {
                    dialog.kind == "Dialog"
                        && member.kind == kind
                        && dialog.layout == member.layout
                        && index
                            .get(owner)
                            .is_some_and(|id| recipes[*id].parent.is_empty())
                });
            if !valid {
                incomplete.insert(owner.clone());
                result.diagnostics.push(format!(
                    "IncompleteWidget48\t{owner}\t{key}\tMissing or incompatible UI slot"
                ));
            }
        }
        for key in keys {
            let Some(&recipe) = index.get(&key) else {
                continue;
            };
            let row = &recipes[recipe];
            let owner = if row.parent.is_empty() {
                &key
            } else {
                &row.parent
            };
            if incomplete.contains(owner) {
                continue;
            }
            let field = slots[&key];
            let path = &field.path;
            if let Some((parent, creator, line)) = anonymous.get(&key) {
                result.diagnostics.push(format!(
                    "AnonymousWidget48\t{path}\t{parent}\t{creator}\tline {line}"
                ));
            }
            result.diagnostics.push(format!("WidgetFactory\t{}\t{path}\tAST creation and generation-checked retirement of owned slots.\t{}",field.kind,row.creator));
            result.artwork |= row.args.iter().any(|arg| arg == "@artwork");
            let parent = if row.parent.is_empty() {
                String::new()
            } else {
                slots[owner].path.clone()
            };
            result.bindings.push(Binding {
                path: path.clone(),
                parent,
                recipe,
            });
        }
        // Only relative sibling order belongs to the schema. Moving a family
        // down a few lines must leave existing checkpoints usable.
        result.order = (0..result.bindings.len()).collect();
        result.order.sort_by_key(|i| {
            let binding = &result.bindings[*i];
            (&binding.parent, recipes[binding.recipe].offset)
        });
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_member_excludes_only_its_family() {
        let fields = ["a", "b", "u", "v"].map(|name| Field {
            path: format!("{name}[i0]"),
            kind: if name == "a" || name == "b" {
                "Dialog"
            } else {
                "Control"
            }
            .into(),
            layout: 0,
        });
        let recipes = [("a", "", 0), ("b", "", 1), ("u", "a[]", 4), ("v", "a[]", 3)].map(
            |(name, parent, offset)| Recipe {
                key: format!("{name}[]"),
                parent: parent.into(),
                offset,
                creator: "f".into(),
                args: vec![],
            },
        );
        let full = Projection::build(&fields, &recipes, &HashMap::new());
        assert_eq!(full.order, vec![0, 1, 3, 2]);
        let partial = Projection::build(&fields[..3], &recipes, &HashMap::new());
        assert_eq!(partial.bindings.len(), 1);
        assert_eq!(partial.bindings[0].path, "b[i0]");
    }
}
