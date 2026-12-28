//! Classify integer locals before slot allocation. A player or a UI control
//! needs rebinding after a load, even if Galaxy declares it as an integer.
use super::{allocation::Counts, entry::player_response};
use crate::{calls::Syntax, liveness::locals::Pair, Kind};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Writes {
    count: usize,
    player: bool,
    control: bool,
}

fn assignments(source: &str) -> Result<HashMap<String, Writes>, String> {
    let syntax = Syntax::parse(source)?;
    let tokens = &syntax.items;
    let token = |i: usize| tokens.get(i).map_or("", |t| t.text);
    let mut result = HashMap::<String, Writes>::new();
    for (i, t) in tokens.iter().enumerate() {
        if t.kind != Kind::Name || (i > 0 && token(i - 1) == ".") {
            continue;
        }
        let mut j = i + 1;
        while token(j) == "[" && token(j + 2) == "]" && tokens[j + 1].kind == Kind::Number {
            j += 3
        }
        let op = token(j);
        let suffix = token(j + 1);
        let inc = matches!(op, "+" | "-") && op == suffix;
        let compound = matches!(op, "+" | "-" | "*" | "/" | "%") && suffix == "=";
        let prefix = i >= 2 && matches!(token(i - 2), "+" | "-") && token(i - 2) == token(i - 1);
        if op != "=" && !inc && !compound && !prefix {
            continue;
        }
        let key = tokens[i..j].iter().map(|t| t.text).collect::<String>();
        let row = result.entry(key).or_default();
        row.count += 1;
        if op == "=" && token(j + 2) == ";" {
            row.player |= suffix == "uwEventPlayer";
            row.control |= suffix == "uwEventDialogControl";
        }
    }
    Ok(result)
}

pub fn layout(
    actions: &str,
    data: Vec<Pair>,
    geometry: &HashMap<String, String>,
    controls: &HashSet<String>,
    handles: &HashSet<String>,
) -> Result<(Vec<Pair>, Counts), String> {
    let writes = assignments(actions)?;
    let mut fields = Vec::with_capacity(data.len());
    let mut sizes = Counts::new();
    for (kind, name) in data {
        let mut ty = kind.as_str();
        let write = writes.get(&name);
        if ty == "region" {
            ty = geometry.get(&name).map_or(ty, String::as_str)
        }
        if player_response(&name)
            || (ty == "int" && write.is_some_and(|w| w.count == 1 && w.player))
        {
            ty = "player"
        }
        let root = name.split('[').next().unwrap();
        if name == "uwEventDialogControl"
            || (ty == "int"
                && (controls.contains(root)
                    || handles.contains(&name)
                    || write.is_some_and(|w| w.control)))
        {
            ty = "control"
        }
        let width = if let Some((_, n)) = sizes.iter_mut().find(|(t, _)| t == ty) {
            *n += 1;
            *n
        } else {
            sizes.push((ty.to_owned(), 1));
            1
        };
        fields.push((name, format!("uwData{ty}{width}")));
    }
    Ok((fields, sizes))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn player_assignment_is_exclusive_and_index_specific() {
        let data = ["x", "y[0]", "y[1]", "z", "b"]
            .map(|v| ("int".into(), v.into()))
            .to_vec();
        let actions="x=uwEventPlayer; x+=1; y[0]=uwEventPlayer; y[1]=0; z=uwEventPlayer; ++z; b=uwEventDialogControl;";
        let (fields, _) = layout(
            actions,
            data,
            &HashMap::new(),
            &HashSet::new(),
            &HashSet::new(),
        )
        .unwrap();
        let slots = fields.iter().map(|p| p.1.as_str()).collect::<Vec<_>>();
        assert_eq!(
            slots,
            [
                "uwDataint1",
                "uwDataplayer1",
                "uwDataint2",
                "uwDataint3",
                "uwDatacontrol1"
            ]
        );
    }
}
