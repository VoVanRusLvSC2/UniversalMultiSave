//! Walk only local GUI references underneath the selected conditions or
//! actions. Reserve both generated IDs for the entire edit before returning
//! any patches, so an ID collision cannot leave a half-converted document.
use super::Item;
use std::collections::{HashMap, HashSet};
use ums_galaxy::keys::fingerprint;

pub type Node = (Item, Option<String>, Vec<Item>);
pub type Change = (usize, String, String, String);

pub fn plan(nodes: &[Node], pending: Vec<Item>) -> Result<Vec<Change>, String> {
    Ok(groups(nodes, vec![pending], HashSet::new())?
        .pop()
        .unwrap_or_default())
}

/// Walk shared references once in handler order. Reserve every generated
/// wrapper before allocating a placed call, even if its owner is visited later.
pub fn groups(
    nodes: &[Node],
    roots: Vec<Vec<Item>>,
    wrappers: HashSet<String>,
) -> Result<Vec<Vec<Change>>, String> {
    let mut index = HashMap::new();
    let mut ambiguous = HashSet::new();
    let mut reserved = HashSet::new();
    for (i, (key, _, _)) in nodes.iter().enumerate() {
        if index.insert(key, i).is_some() {
            ambiguous.insert(key);
        }
        reserved.insert(key.clone());
    }
    let mut seen = HashSet::new();
    reserved.extend(wrappers.into_iter().map(|id| ("FunctionCall".into(), id)));
    roots
        .into_iter()
        .map(|mut pending| {
            let mut changes = Vec::new();
            while let Some(key) = pending.pop() {
                if ambiguous.contains(&key) {
                    return Err(format!("Ambiguous placed reference {} {}", key.0, key.1));
                }
                let Some(&i) = index.get(&key) else { continue };
                if !seen.insert(i) {
                    continue;
                }
                let ((kind, name), unit, children) = &nodes[i];
                if !matches!(kind.as_str(), "Param" | "FunctionCall") {
                    continue;
                }
                pending.extend(children.iter().cloned());
                let Some(id) = unit else { continue };
                if kind != "Param" || id.is_empty() || !id.bytes().all(|n| n.is_ascii_digit()) {
                    continue;
                }
                let fresh = |prefix: &str| {
                    fingerprint(&format!("{prefix}{name}"))[..8].to_ascii_uppercase()
                };
                let (call, arg) = (fresh("call"), fresh("arg"));
                if !reserved.insert(("FunctionCall".into(), call.clone()))
                    || !reserved.insert(("Param".into(), arg.clone()))
                {
                    return Err("Placed unit expression ID already exists".into());
                }
                changes.push((i, id.clone(), call, arg));
            }
            Ok(changes)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_params_and_cycles_are_visited_once_and_collisions_are_fatal() {
        let call = ("FunctionCall".into(), "B".into());
        let arg = ("Param".into(), "A".into());
        let mut nodes = vec![
            (call.clone(), None, vec![arg.clone(), arg.clone()]),
            (arg.clone(), Some("42".into()), vec![call.clone()]),
        ];
        let changes = plan(&nodes, vec![call.clone()]).unwrap();
        assert_eq!(changes.len(), 1);
        let roots = vec![vec![call.clone()], vec![arg.clone()]];
        assert_eq!(
            groups(&nodes, roots.clone(), HashSet::new()).unwrap(),
            [changes.clone(), vec![]]
        );
        assert!(groups(&nodes, roots, HashSet::from([changes[0].2.clone()])).is_err());
        assert_eq!(changes[0].0, 1);
        nodes.push((("Param".into(), changes[0].3.clone()), None, vec![]));
        assert!(plan(&nodes, vec![call]).is_err());
    }
}
