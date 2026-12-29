//! Use the same barrier inventory during worker lowering and map-wide accounting.
//! All argument spans come from complete statements in the Recovery AST.
use crate::{
    calls::Syntax, declarations, effects::Effects, liveness::locals::Pair, source::ScalarText,
    tokens, Kind,
};
use std::collections::{HashMap, HashSet};
pub const IDLE: [(&str, &[&str]); 2] = [
    ("UnitWaitUntilIdle", &["unit", "bool"]),
    ("UnitGroupWaitUntilIdle", &["unitgroup", "int", "bool"]),
];
pub fn barrier(name: &str) -> bool {
    IDLE.iter().any(|(n, _)| *n == name)
        || matches!(
            name,
            "SoundWait"
                | "BankWait"
                | "SoundLengthQueryWait"
                | "TriggerWaitForTrigger"
                | "PortraitWaitForLoad"
        )
}
fn suspended(name: &str) -> bool {
    barrier(name)
        || matches!(
            name,
            "TriggerExecute" | "TransmissionSendForPlayerSelect" | "TransmissionSendForPlayer"
        )
}
pub fn validate(engine: &Effects, actions: &str, film: bool) -> Result<(), String> {
    for (name, line) in engine.wait_calls(actions)? {
        if !(suspended(&name)
            || name == "Wait"
            || film && matches!(name.as_str(), "UMS_FilmCampaign" | "WaitForCutsceneToEnd"))
        {
            return Err(format!("untracked suspension {name} at action line {line}"));
        }
    }
    Ok(())
}
pub fn verify(engine: &Effects, actions: &str, sites: usize) -> Result<(), String> {
    let expected = engine
        .wait_calls(actions)?
        .iter()
        .filter(|(name, _)| suspended(name))
        .count();
    if sites != expected {
        return Err(if actions.contains("BankWait(") {
            "unbound BankWait"
        } else {
            "unbound native wait or unstable portrait"
        }
        .into());
    }
    Ok(())
}
pub type Barrier = (usize, String, Vec<String>);
pub fn pin(actions: &str, body: &str, calls: Vec<Barrier>) -> Result<(String, Vec<Pair>), String> {
    let mut lines: Vec<String> = actions.lines().map(str::to_string).collect();
    let mut cells = Vec::new();
    let body_names = tokens(body)
        .map(|t| t.map(|x| x.text))
        .collect::<Result<HashSet<_>, _>>()
        .map_err(|e| e.to_string())?;
    for (line, name, args) in calls {
        let error = if name == "SoundWait" {
            "unbound SoundWait"
        } else {
            "invalid idle barrier span"
        };
        let row = lines.get_mut(line.wrapping_sub(1)).ok_or(error)?;
        let stmt = row.trim();
        // Replacing a whole line is valid only when it contains exactly the
        // projected call. Never erase a subsequent map action.
        let syntax = Syntax::parse(stmt)?;
        let ts = &syntax.items;
        if ts.len() < 4
            || ts[0].text != name
            || ts[1].text != "("
            || syntax.closes[1] != ts.len() - 2
            || ts.last().unwrap().text != ";"
        {
            return Err(error.into());
        }
        let call = syntax.calls(&name).next().ok_or(error)?;
        let text = ScalarText::new(stmt);
        if call.spans.len() != args.len()
            || call
                .spans
                .iter()
                .zip(&args)
                .any(|(&(a, b), s)| text.slice(a, b) != s)
        {
            return Err(error.into());
        }
        if name == "SoundWait" {
            if args.len() != 3
                || args[0] != "SoundLastPlayed()"
                || args[2] != "c_soundOffsetEnd"
                || !(args[1] == "0"
                    || args[1]
                        .strip_prefix("0.")
                        .is_some_and(|x| !x.is_empty() && x.bytes().all(|c| c == b'0')))
                || body_names.contains("uwCue47")
            {
                return Err(error.into());
            }
            let cell = ("waitsound".into(), "uwCue47".into());
            if !cells.contains(&cell) {
                cells.push(cell);
            }
            *row="uwCue47=SoundLastPlayed();\nSoundWait(uwCue47,0.0,c_soundOffsetEnd);\nuwCue47=null;".into();
            continue;
        }
        let (_, kinds) = IDLE
            .iter()
            .find(|(n, k)| *n == name && k.len() == args.len())
            .ok_or(error)?;
        let mut vars = vec![];
        let mut out = String::new();
        for (kind, arg) in kinds.iter().zip(args) {
            let var = format!("uwIdle{kind}");
            if body_names.contains(var.as_str()) {
                return Err("idle barrier local name conflict".into());
            }
            out.push_str(&format!("{var}={arg};\n"));
            let cell = (kind.to_string(), var.clone());
            if !cells.contains(&cell) {
                cells.push(cell);
            }
            vars.push(var);
        }
        out.push_str(&format!("{name}({});\n{}=null;", vars.join(","), vars[0]));
        *row = out;
    }
    Ok((lines.join("\n"), cells))
}

pub type Constants = HashMap<String, i64>;
fn fold_dim(expr: &[crate::Token<'_>], constants: &Constants) -> Option<i32> {
    declarations::extent(&expr.iter().map(|t| t.text).collect::<Vec<_>>(), |k| {
        constants.get(k).copied()
    })
}
/// Only a declaration's type may be folded. Initializer subscripts can
/// contain side effects and must remain exactly as written.
pub fn fold(line: &str, constants: &Constants, initializer: bool) -> Option<String> {
    let tree = Syntax::parse(line).ok()?;
    let t = &tree.items;
    if t.first()?.kind != Kind::Name || t.get(1)?.text != "[" {
        return None;
    }
    let view = ScalarText::new(line);
    let mut i = 1;
    let mut last = 0;
    let mut out = String::new();
    while t.get(i)?.text == "[" {
        let stop = tree.closes[i];
        if let Some(size) = fold_dim(&t[i + 1..stop], constants).filter(|s| *s <= 512) {
            out.push_str(view.slice(last, t[i].start));
            out.push_str(&format!("[{size}]"));
            last = t[stop].end;
        }
        i = stop + 1;
    }
    if t.get(i)?.kind != Kind::Name
        || !(t.get(i + 1)?.text == ";" && t.len() == i + 2
            || initializer && t.get(i + 1)?.text == "=")
    {
        return None;
    }
    out.push_str(&line[view.byte(last)..]);
    Some(out)
}
pub fn extents(decl: &str, mut constants: Constants) -> String {
    let mut result = vec![];
    for line in decl.lines() {
        if line.trim_start().starts_with("const") {
            if let Ok(tree) = Syntax::parse(line) {
                let t = &tree.items;
                if t.len() >= 6
                    && t[0].text == "const"
                    && t[1].text == "int"
                    && t[2].kind == Kind::Name
                    && t[3].text == "="
                    && t.last().unwrap().text == ";"
                {
                    let val = fold_dim(&t[4..t.len() - 1], &constants);
                    constants.remove(t[2].text);
                    if let Some(n) = val {
                        constants.insert(t[2].text.into(), i64::from(n));
                    }
                }
            }
        }
        result.push(if line.contains('[') {
            fold(line, &constants, false).unwrap_or_else(|| line.into())
        } else {
            line.into()
        });
    }
    result.join("\n")
}

pub fn bank_locals(declarations: &str) -> Result<Vec<String>, String> {
    let tree = Syntax::parse(declarations)?;
    Ok(tree
        .items
        .windows(3)
        .filter(|row| row[0].text == "bank" && row[1].kind == Kind::Name && row[2].text == ";")
        .map(|row| row[1].text.into())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_consumed_once_and_cleared() {
        let args = vec![(
            1,
            "UnitWaitUntilIdle".into(),
            vec!["Select(Get(i))".into(), "true".into()],
        )];
        let stmt = "UnitWaitUntilIdle(Select(Get(i)),true);";
        let (body, slots) = pin(stmt, "", args.clone()).unwrap();
        assert_eq!(body.matches("Get(i)").count(), 1);
        assert!(body.ends_with("uwIdleunit=null;"));
        assert_eq!(slots.len(), 2);
        assert!(pin(&format!("{stmt} Reward();"), "", args.clone()).is_err());
        assert!(pin("UnitWaitUntilIdle(Another(),true);", "", args).is_err());
    }
    #[test]
    fn preserve_indices_outside_dimensions() {
        let s = "const int n = 3;\nint[n+1][k] v;\nint i = v[n+1][0];\nv[n+1]=1;";
        let out = extents(s, Constants::from([("k".into(), 2)]));
        assert_eq!(out, s.replace("int[n+1][k]", "int[4][2]"));
        let src = "int[N] tmp=pick[N];";
        assert_eq!(
            fold(src, &Constants::from([("N".into(), 5)]), true).unwrap(),
            "int[5] tmp=pick[N];"
        );
    }
}
