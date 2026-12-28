//! Deterministic scheduling of windows, sibling groups and staged artwork.
//! The bank schema depends on order. Hash map iteration never selects a winner.
use std::collections::{HashMap, VecDeque};

#[derive(Debug, PartialEq, Eq)]
pub enum ScheduleError {
    Cycle,
    Incomplete,
}

/// Return (destination, source) moves. Preserve all unrelated field positions.
/// Repeated edges are legal when multiple proofs constrain the same siblings.
pub fn schedule(
    fields: &[String],
    dependencies: &[(String, Vec<String>)],
    preserve_valid: bool,
) -> Result<Vec<(usize, usize)>, ScheduleError> {
    let mut ids = HashMap::<&str, usize>::new();
    let mut edges = Vec::new();
    for (child, parents) in dependencies {
        let next = ids.len();
        let to = *ids.entry(child).or_insert(next);
        for parent in parents {
            let next = ids.len();
            let from = *ids.entry(parent).or_insert(next);
            edges.push((from, to));
        }
    }

    let mut incoming = vec![0usize; ids.len()];
    let mut outgoing = vec![Vec::new(); ids.len()];
    for &(from, to) in &edges {
        outgoing[from].push(to);
        incoming[to] += 1;
    }
    let mut ready: VecDeque<usize> = (0..ids.len()).filter(|&i| incoming[i] == 0).collect();
    let mut order = Vec::with_capacity(ids.len());
    while let Some(node) = ready.pop_front() {
        order.push(node);
        for &target in &outgoing[node] {
            incoming[target] -= 1;
            if incoming[target] == 0 {
                ready.push_back(target);
            }
        }
    }
    if order.len() != ids.len() {
        return Err(ScheduleError::Cycle);
    }

    let mut source = vec![usize::MAX; ids.len()];
    let mut positions = Vec::with_capacity(ids.len());
    for (pos, name) in fields.iter().enumerate() {
        if let Some(&node) = ids.get(name.as_str()) {
            if source[node] != usize::MAX {
                return Err(ScheduleError::Incomplete);
            }
            source[node] = pos;
            positions.push(pos);
        }
    }
    if positions.len() != ids.len() {
        return Err(ScheduleError::Incomplete);
    }
    if preserve_valid && edges.iter().all(|&(from, to)| source[from] < source[to]) {
        return Ok(Vec::new());
    }
    Ok(positions
        .into_iter()
        .zip(order.into_iter().map(|node| source[node]))
        .filter(|(dst, src)| dst != src)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fields(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_owned).collect()
    }
    #[test]
    fn unrelated_positions_and_sibling_order() {
        let dependencies = [
            ("ok".into(), fields("dialog title")),
            ("title".into(), fields("dialog")),
        ];
        assert_eq!(
            schedule(&fields("ok x title y dialog"), &dependencies, true),
            Ok(vec![(0, 4), (4, 0)])
        );
        assert_eq!(
            schedule(&fields("dialog x title y ok"), &dependencies, true),
            Ok(vec![])
        );
        assert_eq!(
            schedule(&fields("dialog ok ok"), &dependencies, true),
            Err(ScheduleError::Incomplete)
        );
        assert_eq!(
            schedule(&fields("dialog ok"), &dependencies, true),
            Err(ScheduleError::Incomplete)
        );
    }
    #[test]
    fn repeated_edges_and_cycles() {
        let mut deps = vec![("two".into(), fields("one one"))];
        assert_eq!(
            schedule(&fields("two one"), &deps, false),
            Ok(vec![(0, 1), (1, 0)])
        );
        deps.push(("one".into(), fields("two")));
        assert_eq!(
            schedule(&fields("two one"), &deps, false),
            Err(ScheduleError::Cycle)
        );
    }
    #[test]
    fn valid_but_different_order() {
        let deps = [
            ("a".into(), fields("parent")),
            ("b".into(), fields("parent")),
        ];
        let rows = fields("parent b a");
        assert_eq!(schedule(&rows, &deps, true), Ok(Vec::new()));
        assert_eq!(schedule(&rows, &deps, false), Ok(vec![(1, 2), (2, 1)]));
    }
}
