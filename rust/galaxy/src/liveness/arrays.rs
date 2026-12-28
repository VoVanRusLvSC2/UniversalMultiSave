//! A counted loop kills an array only if it writes every observable index
//! before any read or suspension. Dynamic indices and escapes retain it.
use super::{Node, Words};
use crate::Kind;
use std::collections::{HashMap, HashSet};

type Range = (u32, u32);

fn bounds(nodes: &[Node<'_>], previous: usize, current: usize, limit: usize) -> Option<Range> {
    let begin = &nodes[previous];
    let loop_node = &nodes[current];
    if loop_node.stop >= limit
        || nodes[loop_node.stop].header != "IntLoopEnd();"
        || !loop_node.starts(
            0,
            &[
                "for",
                "(",
                ";",
                "!",
                "IntLoopDone",
                "(",
                ")",
                ";",
                "IntLoopStep",
                "(",
                ")",
                ")",
            ],
        )
        || !begin.starts(0, &["IntLoopBegin", "("])
        || begin.text(3) != ","
        || !begin.starts(5, &[")", ";"])
    {
        return None;
    }
    let lo = begin.text(2).parse().ok()?;
    let hi = begin.text(4).parse().ok()?;
    (lo <= hi).then_some((lo, hi))
}

fn writes<'a>(nodes: &[Node<'a>]) -> Vec<&'a str> {
    let mut seen = Words::new();
    let mut names = vec![];
    for node in nodes {
        if node.block
            || node.wait
            || node.names().any(|name| {
                matches!(
                    name,
                    "break" | "continue" | "return" | "IntLoopBegin" | "IntLoopEnd"
                )
            })
        {
            break;
        }
        if node.starts(1, &["[", "IntLoopCurrentDeprecated", "(", ")", "]", "="]) {
            let name = node.text(0);
            if !seen.contains(name) && node.names().filter(|&word| word == name).count() == 1 {
                names.push(name);
            }
        }
        seen.extend(node.names());
    }
    names
}

fn span(node: &Node<'_>, at: usize, active: Option<Range>) -> Option<Range> {
    if node.starts(at + 1, &["[", "IntLoopCurrentDeprecated", "(", ")", "]"])
        && node.text(at + 6) != "["
    {
        return active;
    }
    if node.text(at + 1) == "[" && node.text(at + 3) == "]" && node.text(at + 4) != "[" {
        let index = node.text(at + 2).parse().ok()?;
        return Some((index, index));
    }
    None
}

pub(super) fn overwrites(nodes: &mut [Node<'_>]) {
    let mut todo = vec![(0, nodes.len(), None)];
    let mut ranges = HashMap::<&str, Range>::new();
    let mut escaped = HashSet::new();
    let mut candidates = vec![];
    while let Some((mut i, limit, active)) = todo.pop() {
        let mut previous = None;
        while i < limit {
            let node = &nodes[i];
            if node.block {
                let current = previous.and_then(|start| bounds(nodes, start, i, limit));
                if let (Some(start), Some(range)) = (previous, current) {
                    for key in writes(&nodes[i + 1..node.stop]) {
                        candidates.push((start, key, range));
                    }
                }
                todo.push((i + 1, node.stop, current));
            }
            for (at, token) in node.tokens.iter().enumerate() {
                if token.kind != Kind::Name {
                    continue;
                }
                let name = token.text;
                if let Some((lo, hi)) = span(node, at, active) {
                    let entry = ranges.entry(name).or_insert((lo, hi));
                    entry.0 = entry.0.min(lo);
                    entry.1 = entry.1.max(hi);
                } else {
                    escaped.insert(name);
                }
            }
            previous = Some(i);
            i = node.stop;
        }
    }
    for (begin, name, (lo, hi)) in candidates {
        if !escaped.contains(name)
            && ranges
                .get(name)
                .is_some_and(|&(min, max)| lo <= min && max <= hi)
        {
            nodes[begin].kills.insert(name);
        }
    }
}
