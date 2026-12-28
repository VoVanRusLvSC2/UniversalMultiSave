//! Park a player group copy and its one-based iterator when the body can
//! suspend. The group's expression is evaluated once, before the first step.
use crate::{
    effects::Effects,
    statements::{canonical, canonical_range, parse},
    tokens,
};

fn substitute(text: &str, current: &str) -> Result<String, String> {
    if !text.contains("PlayerGroupLoopCurrent") {
        return Ok(text.to_owned());
    }
    let ts = tokens(text)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut result = String::new();
    let mut chars = text.chars();
    let mut start = 0;
    for site in ts.windows(3) {
        if matches!(
            site[0].text,
            "PlayerGroupLoopCurrentDeprecated" | "PlayerGroupLoopCurrent"
        ) && site[1].text == "("
            && site[2].text == ")"
        {
            result.extend(chars.by_ref().take(site[0].start - start));
            chars.by_ref().nth(site[2].end - site[0].start - 1);
            result.push_str(current);
            start = site[2].end;
        }
    }
    result.push_str(chars.as_str());
    Ok(result)
}

pub fn lower(
    effects: &Effects,
    actions: &str,
    source: &str,
) -> Result<(String, Vec<String>), String> {
    if !actions.contains("PlayerGroupLoopBegin") {
        return Ok((actions.to_owned(), vec![]));
    }
    let mut tree = parse(actions)?;
    let mut declarations = vec![];
    let mut stack = vec![(0, tree.len(), None::<String>)];
    while let Some((mut i, end, current)) = stack.pop() {
        let start = i;
        while i < end {
            if let Some(name) = &current {
                tree[i].0 = substitute(&tree[i].0, name)?;
            }
            let Some(stop) = tree[i].2 else {
                i += 1;
                continue;
            };
            let mut inside = current.clone();
            if tree[i].0.split_whitespace().collect::<String>()
                == "for(;!PlayerGroupLoopDone();PlayerGroupLoopStep())"
            {
                let body = canonical_range(&tree, i + 1, stop)?.join("\n");
                if effects.wait_calls(&body)?.is_empty() && !body.contains("UMSW_") {
                    i = stop;
                    continue;
                }
                let error = "unpaired player loop across a wait";
                if i == start || stop >= end || tree[stop].0 != "PlayerGroupLoopEnd();" {
                    return Err(error.into());
                }
                let arg = tree[i - 1]
                    .0
                    .strip_prefix("PlayerGroupLoopBegin(")
                    .and_then(|s| s.strip_suffix(");"))
                    .filter(|s| !s.is_empty())
                    .ok_or(error)?;
                let line = tree[i].1;
                let group = format!("uwPlayers{line}");
                let index = format!("uwIndex{line}");
                if source.contains(&group) || source.contains(&index) {
                    return Err("player cursor name collision".into());
                }
                declarations.push(format!("playergroup {group};"));
                declarations.push(format!("int {index};"));
                tree[i - 1].0 = format!("{group} = PlayerGroupCopy({arg});");
                tree[i].0 = format!(
                    "for ({index} = 1; {index} <= PlayerGroupCount({group}); {index} += 1)"
                );
                tree[stop].0 = format!("{group} = null;");
                inside = Some(format!("PlayerGroupPlayer({group}, {index})"));
            }
            stack.push((stop, end, current.clone()));
            stack.push((i + 1, stop, inside));
            break;
        }
    }
    Ok((canonical(&tree)?.join("\n"), declarations))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshots_only_suspended_groups() {
        let actions="PlayerGroupLoopBegin(Select());\nfor (; !PlayerGroupLoopDone(); PlayerGroupLoopStep()) { Wait(1,0); Use(PlayerGroupLoopCurrent()); }\nPlayerGroupLoopEnd();";
        let (body, decl) = lower(&Effects::catalog(), actions, "").unwrap();
        assert_eq!(decl.len(), 2);
        assert_eq!(body.matches("Select()").count(), 1);
        assert!(body.contains("Use(PlayerGroupPlayer(uwPlayers2, uwIndex2))"));
        assert!(
            lower(&Effects::catalog(), &actions.replace("Wait(1,0);", ""), "")
                .unwrap()
                .1
                .is_empty()
        );
    }
}
