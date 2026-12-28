//! Plan the caller's local storage against the same structured statements
//! used for liveness. Only suspendable loops can carry a use backwards.
use super::{nodes, parse, propagate, reset_value, Node};
use crate::{codecs, tokens, Kind};
use std::collections::{HashMap, HashSet};

pub type Pair = (String, String);

pub fn indices(mut shape: &str) -> Result<Vec<String>, String> {
    let error = "unsupported local array size";
    let mut result = vec![String::new()];
    let mut depth = 0;
    while !shape.is_empty() {
        let (size, rest) = shape
            .strip_prefix('[')
            .and_then(|s| s.split_once(']'))
            .ok_or(error)?;
        let size = size.parse::<usize>().map_err(|_| error)?;
        depth += 1;
        if depth > 4 || size == 0 || size > 64 / result.len() {
            return Err(error.into());
        }
        result = result
            .into_iter()
            .flat_map(|base| (0..size).map(move |i| format!("{base}[{i}]")))
            .collect();
        shape = rest;
    }
    if depth == 0 {
        return Err(error.into());
    }
    Ok(result)
}

#[derive(Default)]
pub struct Handles {
    pub models: HashSet<String>,
    pub sounds: HashSet<String>,
    pub timers: HashSet<String>,
    pub borrowed: HashSet<String>,
    pub reset: bool,
}

#[derive(Default, Debug)]
pub struct Storage {
    pub declarations: Vec<String>,
    pub variables: Vec<Pair>,
    pub resets: Vec<String>,
    pub scalars: Vec<Pair>,
    pub audiences: Vec<String>,
}

// Scan names once regardless of the number of declarations. A name seen
// only once inside a repeating block may be used on its next iteration.
fn crossing<'a>(graph: &[Node<'a>]) -> HashSet<&'a str> {
    let mut parks = vec![0];
    for n in graph {
        parks.push(parks.last().unwrap() + usize::from(n.wait));
    }
    let mut first = HashMap::new();
    let mut crosses = HashSet::new();
    let mut through = 0;
    for (i, n) in graph.iter().enumerate() {
        if n.is_loop() && parks[n.stop] > parks[i] {
            through = through.max(n.stop)
        }
        let mut epoch = parks[i];
        for (j, t) in n.tokens.iter().enumerate() {
            if t.kind != Kind::Name {
                continue;
            }
            if i < through || *first.entry(t.text).or_insert(epoch) < epoch {
                crosses.insert(t.text);
            }
            if super::suspension(t.text) && n.text(j + 1) == "(" {
                epoch = parks[i + 1];
            }
        }
    }
    crosses
}

fn declaration(line: &str) -> Result<(&str, String, &str), String> {
    let error = "custom local declaration";
    let ts = tokens(line)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let [kind, dims @ .., name, end] = ts.as_slice() else {
        return Err(error.into());
    };
    if kind.kind != Kind::Name
        || name.kind != Kind::Name
        || end.text != ";"
        || !dims.len().is_multiple_of(3)
        || dims.as_chunks::<3>().0.iter().any(|s| {
            s[0].text != "[" || !s[1].text.bytes().all(|b| b.is_ascii_digit()) || s[2].text != "]"
        })
    {
        return Err(error.into());
    }
    Ok((kind.text, dims.iter().map(|t| t.text).collect(), name.text))
}

pub fn plan(pre: &str, actions: &str, handles: &Handles) -> Result<Storage, String> {
    let rows = parse(actions)?;
    let mut graph = nodes(&rows)?;
    let crosses = crossing(&graph);
    let mut result = Storage::default();
    let mut live = None;
    for line in pre.lines().map(str::trim) {
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        result.declarations.push(line.into());
        if line.starts_with("const ") {
            continue;
        }
        let (kind, shape, name) = declaration(line)?;
        let scalar = shape.is_empty();
        if scalar {
            if matches!(kind, "int" | "fixed") {
                result.scalars.push((kind.into(), name.into()))
            }
            if handles.borrowed.contains(name) {
                continue;
            }
            if kind == "playergroup" {
                result.audiences.push(name.into())
            }
        }
        if !crosses.contains(name) {
            continue;
        }
        let generic = codecs::TYPES.iter().any(|(t, _)| *t == kind);
        if !generic || !scalar || kind == "unit" {
            if live.is_none() {
                live = Some(
                    propagate(&mut graph, actions.contains("IntLoopBegin"))?
                        .into_values()
                        .flatten()
                        .collect::<HashSet<_>>(),
                );
            }
            if !live.as_ref().unwrap().contains(name) {
                continue;
            }
        }
        if handles.reset && matches!(kind, "actor" | "transmissionsource") {
            if let Some(value) = reset_value(&graph, name, kind)? {
                result.resets.push(format!("{name}={value};"));
                continue;
            }
        }
        if !scalar
            && kind == "actor"
            && handles
                .models
                .iter()
                .any(|m| m.split_once('[').is_some_and(|(base, _)| base == name))
        {
            for i in indices(&shape)? {
                let cell = format!("{name}{i}");
                if handles.models.contains(&cell) {
                    result.variables.push((kind.into(), cell))
                }
            }
            continue;
        }
        let private = scalar
            && match kind {
                "sound" => handles.sounds.contains(name),
                "actor" => handles.models.contains(name),
                "timer" => handles.timers.contains(name),
                _ => false,
            };
        if !generic
            && !private
            && !matches!(
                kind,
                "playergroup" | "trigger" | "region" | "bitmask" | "doodad"
            )
        {
            return Err(format!("live {kind} local"));
        }
        if scalar {
            result.variables.push((kind.into(), name.into()))
        } else {
            for i in indices(&shape)? {
                result.variables.push((kind.into(), format!("{name}{i}")))
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_array_order() {
        assert_eq!(
            indices("[2][2]").unwrap(),
            ["[0][0]", "[0][1]", "[1][0]", "[1][1]"]
        );
        for shape in [
            "",
            "[0]",
            "[8][9]",
            "[1][1][1][1][1]",
            "[18446744073709551615][2]",
            "[i]",
        ] {
            assert!(indices(shape).is_err())
        }
    }
    #[test]
    fn loop_back_edge_and_redefinition() {
        let src = "old=Next(); while(flag){ Put(i); Wait(1,0); old=Next(); Put(old); }";
        let result = plan("int i;\nunit old;\nint textOnly;", src, &Handles::default()).unwrap();
        assert_eq!(result.variables, [("int".into(), "i".into())]);
    }
    #[test]
    fn dynamic_local_requires_a_codec() {
        let src = "a=New(); Wait(1,0); Use(a);";
        assert_eq!(
            plan("actor a;", src, &Handles::default()).unwrap_err(),
            "live actor local"
        );
        let handles = Handles {
            models: HashSet::from(["a".into()]),
            ..Default::default()
        };
        assert_eq!(plan("actor a;", src, &handles).unwrap().variables.len(), 1);
    }
}
