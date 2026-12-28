//! Backward liveness of Galaxy locals at each suspension. Syntax is already
//! lowered to structured branches, loops and leaf statements at this point.
use crate::{
    statements::{parse, Row},
    tokens, Kind, Token,
};
use std::collections::{HashMap, HashSet, VecDeque};

pub type Live = HashMap<usize, HashSet<String>>;

type Words<'a> = HashSet<&'a str>;
struct Node<'a> {
    header: &'a str,
    line: usize,
    tokens: Vec<Token<'a>>,
    stop: usize,
    block: bool,
    wait: bool,
    kills: Words<'a>,
    successors: [usize; 2],
}
fn suspension(name: &str) -> bool {
    matches!(
        name,
        "Wait"
            | "UnitWaitUntilIdle"
            | "UnitGroupWaitUntilIdle"
            | "UMS_FilmCampaign"
            | "UMSW_EndFilm"
            | "TriggerExecute"
            | "SoundLengthQueryWait"
            | "TriggerWaitForTrigger"
            | "SoundWait"
            | "BankWait"
            | "PortraitWaitForLoad"
            | "UMSW_Audio"
            | "TransmissionSendForPlayer"
            | "TransmissionSendForPlayerSelect"
    )
}
impl<'a> Node<'a> {
    fn new(index: usize, row: &'a Row) -> Result<Self, String> {
        let ts = tokens(&row.0)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let wait = ts
            .windows(2)
            .any(|s| suspension(s[0].text) && s[1].text == "(");
        let mut kills = HashSet::new();
        if ts.len() >= 2 && ts[0].kind == Kind::Name && ts[1].text == "=" {
            kills.insert(ts[0].text);
        }
        Ok(Self {
            header: &row.0,
            line: row.1,
            tokens: ts,
            stop: row.2.unwrap_or(index + 1),
            block: row.2.is_some(),
            wait,
            kills,
            successors: [usize::MAX; 2],
        })
    }
    fn text(&self, i: usize) -> &'a str {
        self.tokens.get(i).map_or("", |t| t.text)
    }
    fn starts(&self, i: usize, words: &[&str]) -> bool {
        words
            .iter()
            .enumerate()
            .all(|(j, &word)| self.text(i + j) == word)
    }
    fn names(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.tokens
            .iter()
            .filter(|t| t.kind == Kind::Name)
            .map(|t| t.text)
    }
    fn uses(&self) -> Words<'a> {
        if matches!(self.header, "break;" | "continue;") {
            return HashSet::new();
        }
        self.tokens
            .iter()
            .enumerate()
            .filter(|(i, t)| {
                t.kind == Kind::Name
                    && (if *i == 0 {
                        self.text(1) != "="
                    } else {
                        // The public token stream retains the legacy split
                        // between "0" and "xFF". Only adjacent pieces form a literal.
                        let prev = &self.tokens[i - 1];
                        prev.text != "."
                            && !(prev.text == "0"
                                && prev.end == t.start
                                && t.text.strip_prefix(['x', 'X']).is_some_and(|s| {
                                    !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit())
                                }))
                    })
            })
            .map(|(_, t)| t.text)
            .collect()
    }
    fn is_loop(&self) -> bool {
        matches!(self.text(0), "for" | "while")
    }
}

fn nodes(rows: &[Row]) -> Result<Vec<Node<'_>>, String> {
    rows.iter()
        .enumerate()
        .map(|(i, r)| Node::new(i, r))
        .collect()
}

#[derive(Clone, Copy)]
struct Block {
    start: usize,
    end: usize,
    after: usize,
    exit: usize,
    again: usize,
}

/// Connect arms to the common join, not to the start of the next arm.
/// Back edges return to the loop condition; breaks skip that condition.
fn link(graph: &mut [Node<'_>]) -> Result<(), String> {
    let end = graph.len();
    let mut tasks = vec![Block {
        start: 0,
        end,
        after: end,
        exit: end,
        again: end,
    }];
    while let Some(scope) = tasks.pop() {
        let mut i = scope.start;
        while i < scope.end {
            let stop = graph[i].stop;
            let next = if stop == scope.end { scope.after } else { stop };
            if !graph[i].block {
                let target = match graph[i].header {
                    "break;" => scope.exit,
                    "continue;" => scope.again,
                    h if h.starts_with("return ") || h == "return;" => end,
                    _ => next,
                };
                graph[i].successors[0] = target;
            } else if graph[i].is_loop() {
                tasks.push(Block {
                    start: i + 1,
                    end: stop,
                    after: i,
                    exit: next,
                    again: i,
                });
                graph[i].successors = [if i + 1 < stop { i + 1 } else { i }, next];
            } else if graph[i].text(0) == "if" {
                let mut join = stop;
                while join < scope.end && graph[join].text(0) == "else" {
                    join = graph[join].stop
                }
                let after = if join == scope.end { scope.after } else { join };
                while i < join {
                    let stop = graph[i].stop;
                    let false_path = if stop < join {
                        stop
                    } else if graph[i].header == "else" {
                        end
                    } else {
                        after
                    };
                    graph[i].successors = [if i + 1 < stop { i + 1 } else { after }, false_path];
                    tasks.push(Block {
                        start: i + 1,
                        end: stop,
                        after,
                        ..scope
                    });
                    i = stop;
                }
                continue;
            } else if graph[i].text(0) == "else" {
                return Err("unpaired else".into());
            } else {
                return Err("unlowered liveness branch".into());
            }
            i = stop;
        }
    }
    Ok(())
}

pub fn after_wait(source: &str) -> Result<Live, String> {
    let rows = parse(source)?;
    let mut graph = nodes(&rows)?;
    propagate(&mut graph, source.contains("IntLoopBegin"))
}

fn propagate(graph: &mut [Node<'_>], counted: bool) -> Result<Live, String> {
    link(graph)?;
    if counted {
        arrays::overwrites(graph);
    }
    let mut predecessors = vec![Vec::new(); graph.len()];
    for (i, node) in graph.iter().enumerate() {
        for next in node.successors {
            if let Some(pred) = predecessors.get_mut(next) {
                pred.push(i);
            }
        }
    }
    // Propagate new reads until all loop back edges reach a fixed point.
    // A definition kills only its incoming value. x = x + 1 still reads x.
    let mut before: Vec<_> = graph.iter().map(Node::uses).collect();
    let mut work: VecDeque<_> = (0..graph.len()).rev().collect();
    let mut queued = vec![true; graph.len()];
    while let Some(i) = work.pop_front() {
        queued[i] = false;
        for &parent in &predecessors[i] {
            if parent == i {
                continue;
            }
            let (src, dst) = if parent < i {
                let (left, right) = before.split_at_mut(i);
                (&right[0], &mut left[parent])
            } else {
                let (left, right) = before.split_at_mut(parent);
                (&left[i], &mut right[0])
            };
            let old = dst.len();
            dst.extend(
                src.iter()
                    .filter(|word| !graph[parent].kills.contains(**word))
                    .copied(),
            );
            if dst.len() != old && !queued[parent] {
                queued[parent] = true;
                work.push_back(parent)
            }
        }
    }
    let mut live = Live::new();
    for node in graph {
        if !node.wait || node.block || node.text(0) == "return" {
            continue;
        }
        let set = live.entry(node.line).or_default();
        for next in node.successors {
            if let Some(names) = before.get(next) {
                set.extend(names.iter().map(|s| s.to_string()));
            }
        }
    }
    Ok(live)
}

mod arrays;
pub mod locals;

/// A reset is safe only when a single known initializer dominates every
/// park. A write inside a nested scope invalidates the enclosing proof.
pub fn empty_handle(source: &str, name: &str, kind: &str) -> Result<Option<String>, String> {
    let rows = parse(source)?;
    let graph = nodes(&rows)?;
    reset_value(&graph, name, kind)
}

fn reset_value(graph: &[Node<'_>], name: &str, kind: &str) -> Result<Option<String>, String> {
    let mut writes = vec![0];
    for node in graph {
        let write = node
            .tokens
            .windows(2)
            .any(|w| w[0].text == name && w[1].text == "=");
        writes.push(writes.last().unwrap() + usize::from(write));
    }
    let mut outcomes = HashSet::new();
    let mut todo = vec![(0, graph.len(), None)];
    while let Some((mut i, stop, mut value)) = todo.pop() {
        while i < stop {
            let n = &graph[i];
            if n.wait {
                outcomes.insert(value);
            }
            if n.block {
                let dirty = writes[n.stop] != writes[i + 1];
                let loop_body = n.is_loop() || n.text(0) == "do";
                todo.push((i + 1, n.stop, if dirty && loop_body { None } else { value }));
                if dirty {
                    value = None;
                }
            } else if n.starts(0, &[name, "="]) {
                value = if n.tokens.len() == 4 && n.starts(2, &["null", ";"]) {
                    Some("null")
                } else if kind != "actor"
                    && n.tokens.len() == 6
                    && n.starts(2, &["TransmissionSource", "(", ")", ";"])
                {
                    Some("TransmissionSource()")
                } else {
                    None
                };
            } else if n.names().any(|key| key == name) {
                value = None
            }
            i = n.stop;
        }
    }
    Ok(if outcomes.len() == 1 {
        outcomes.into_iter().next().flatten().map(String::from)
    } else {
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn needed(code: &str) -> bool {
        after_wait(&format!("Wait(1,0);\n{code}")).unwrap()[&1].contains("x")
    }
    #[test]
    fn literal_suffix_is_not_a_reference() {
        let map = after_wait("Wait(1,0); Use(0xFFFF,0X04,xFF);").unwrap();
        assert!(!map[&1].contains("xFFFF"));
        assert!(!map[&1].contains("X04"));
        assert!(map[&1].contains("xFF"));
    }
    #[test]
    fn both_arms_must_assign() {
        assert!(!needed("if(c){x=1;}else{x=2;} Use(x);"));
        assert!(needed("if(c){x=1;} Use(x);"));
        assert!(needed("if(c){x=1;}else if(d){x=2;} Use(x);"));
        assert!(!needed("if(c){return;}else{x=2;} Use(x);"));
        assert!(needed("x=x+1;"));
    }
    #[test]
    fn loop_back_edges_and_early_exit() {
        let a = after_wait("while(c){ Use(x); Wait(1,0); if(y){continue;} x=1; }").unwrap();
        assert!(a[&1].contains("x"));
        let b = after_wait("while(c){ Use(x); Wait(1,0); break; }").unwrap();
        assert!(!b[&1].contains("x"));
        assert!(!needed("return; Use(x);"));
        assert!(needed("while(c){x=1;} Use(x);"));
    }
    #[test]
    fn counted_writes_cover_observable_indices_only() {
        let code="IntLoopBegin(0,2); for (; !IntLoopDone(); IntLoopStep()) { x[IntLoopCurrentDeprecated()]=Next(); } IntLoopEnd();";
        assert!(!needed(&format!("{code} Use(x[2]);")));
        for tail in ["Use(x[3]);", "Use(x[i]);", "Use(x);", "Use(x[1][0]);"] {
            assert!(needed(&format!("{code} {tail}")));
        }
        assert!(needed(&code.replace("x[", "Wait(1,0); x[")));
    }
    #[test]
    fn empty_references_must_dominate_every_park() {
        let probe = |s| empty_handle(s, "x", "actor").unwrap();
        assert_eq!(probe("x=null; Wait(1,0);").as_deref(), Some("null"));
        assert_eq!(probe("x=null; if(flag){x=New();} Wait(1,0);"), None);
        assert_eq!(probe("x=null; while(c){ Wait(1,0); x=New(); }"), None);
    }
}
