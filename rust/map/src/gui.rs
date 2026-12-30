//! Structural view of an editor's Triggers tree. Keep XML nodes in their
//! owning document. Return indices into it so editor metadata is untouched.
use std::collections::{HashMap, HashSet};

pub mod actions;
pub mod assembly;
pub mod binding;
pub mod dispatch;
pub mod document;
pub mod entry;
pub mod expanded;
pub mod format;
pub mod guards;
pub mod inputs;
pub mod placed;
pub mod presentation;
pub mod readback;
pub mod receipts;
pub mod records;
pub mod runtime;
pub mod stage;
pub mod startup;
pub mod storage;
pub mod transaction;
pub mod workers;
pub type Item = (String, String);
pub type Definition = (Item, bool, String, Vec<Item>);

#[derive(Default, Debug)]
pub struct Order {
    pub triggers: Vec<usize>,
    pub actions: Vec<usize>,
    pub after_scripts: usize,
}

enum Step<'a> {
    Visit(&'a Item, bool),
    Exit(usize),
}

/// A script may be nested under disabled folders. Its root position is
/// independent of whether the folder contributes runnable trigger handlers.
pub fn walk(
    items: &[Item],
    enabled: bool,
    definitions: &[Definition],
    scripts: &HashSet<String>,
) -> Result<Order, String> {
    let lookup: HashMap<_, _> = definitions
        .iter()
        .enumerate()
        .map(|(i, d)| (&d.0, i))
        .collect();
    let mut order = Order::default();
    let mut active = HashSet::new();
    for (index, item) in items.iter().enumerate() {
        let mut pending = vec![Step::Visit(item, enabled)];
        while let Some(step) = pending.pop() {
            let (item, runnable) = match step {
                Step::Exit(i) => {
                    active.remove(&i);
                    continue;
                }
                Step::Visit(key, flag) => (key, flag),
            };
            if item.0 == "CustomScript" && scripts.contains(&item.1) {
                order.after_scripts = index + 1;
            }
            let Some(&definition) = lookup.get(item) else {
                continue;
            };
            let (_, available, _, children) = &definitions[definition];
            let live = runnable && *available;
            match item.0.as_str() {
                "FunctionDef" if live && definitions[definition].2 != "UMSMapBanks" => {
                    order.actions.push(definition)
                }
                "Trigger" if live => order.triggers.push(definition),
                "Category" if live || !scripts.is_empty() => {
                    if !active.insert(definition) {
                        return Err(format!("Cyclic editor category {}", item.1));
                    }
                    pending.push(Step::Exit(definition));
                    pending.extend(children.iter().rev().map(|child| Step::Visit(child, live)));
                }
                _ => (),
            }
        }
    }
    Ok(order)
}

/// Use explicit identifiers only when they form an unambiguous bijection.
/// Otherwise preserve the editor's positional pairing for the whole file.
pub fn bindings(
    indices: &[usize],
    definitions: &[Definition],
    names: &[String],
    prefix: &str,
) -> Vec<(String, usize)> {
    let explicit: Vec<_> = indices
        .iter()
        .map(|&i| (format!("{prefix}gt_{}", definitions[i].2), i))
        .collect();
    let keys: HashSet<_> = explicit.iter().map(|(key, _)| key).collect();
    if indices.len() == names.len()
        && keys.len() == names.len()
        && names.iter().collect::<HashSet<_>>() == keys
    {
        explicit
    } else {
        names.iter().cloned().zip(indices.iter().copied()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(kind: &str, key: &str) -> Item {
        (kind.into(), key.into())
    }
    #[test]
    fn folders_and_disabled_items_have_separate_roles() {
        let a = item("Trigger", "1");
        let b = item("Trigger", "2");
        let folder = item("Category", "1");
        let disabled = item("Category", "2");
        let script = item("CustomScript", "3");
        let defs = vec![
            (a.clone(), true, "First".into(), vec![]),
            (b.clone(), true, "Second".into(), vec![]),
            (
                folder.clone(),
                true,
                String::new(),
                vec![b.clone(), a.clone()],
            ),
            (disabled.clone(), false, String::new(), vec![script, a]),
        ];
        let result = walk(
            &[folder, disabled],
            true,
            &defs,
            &HashSet::from(["3".into()]),
        )
        .unwrap();
        assert_eq!(result.after_scripts, 2);
        assert_eq!(result.triggers, [1, 0]);
        let names = ["libX_gt_First".to_string(), "libX_gt_Second".to_string()];
        let links = bindings(&result.triggers, &defs, &names, "libX_");
        assert_eq!(links[0], (names[1].clone(), 1));
        assert_eq!(
            bindings(&result.triggers, &defs, &names, "")[0],
            (names[0].clone(), 1)
        );
    }
    #[test]
    fn cycles_are_diagnosed_without_unbounded_recursion() {
        let folder = item("Category", "A");
        let defs = vec![(folder.clone(), true, String::new(), vec![folder.clone()])];
        assert!(walk(&[folder], true, &defs, &HashSet::new())
            .unwrap_err()
            .contains("A"));
    }
}
