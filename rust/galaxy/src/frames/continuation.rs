//! Lower canonical Galaxy statements into replayable operations. The preorder
//! form is also editable by the UI and profile passes before final emission.
use super::allocation::Lines;
use crate::{
    calls::{arguments, Syntax},
    effects::Effects,
    Kind,
};
use std::collections::BTreeMap;

pub mod edit;
pub mod emit;

/// With no payload, zero denotes a statement and a positive value is the
/// exclusive subtree end. Otherwise it is the one-based suspension index.
pub type Row = (usize, String, Vec<String>);
pub type Banks = BTreeMap<usize, String>;
#[derive(Default, Debug)]
pub struct Program {
    pub rows: Vec<Row>,
    pub count: usize,
    pub sleeps: Lines,
    pub banks: Lines,
    pub movies: Vec<(usize, String)>,
}

fn symbol(name: &str, head: &str, library: bool) -> bool {
    let bare = name
        .strip_prefix("lib")
        .and_then(|s| s.rsplit_once(&format!("_{head}")))
        .is_some_and(|(lib, key)| !lib.is_empty() && !key.is_empty());
    (bare || (!library && name.strip_prefix(head).is_some_and(|s| !s.is_empty())))
        && name.chars().all(crate::word)
}

fn replayable_query(line: &str) -> bool {
    let Some(value) = line
        .strip_prefix("SoundLengthQuery(")
        .and_then(|s| s.strip_suffix(");"))
    else {
        return false;
    };
    replayable_link(value)
}

pub(super) fn replayable_link(value: &str) -> bool {
    let Ok(syntax) = Syntax::parse(value) else {
        return false;
    };
    let parts = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let simple = |word: &str| word.chars().all(crate::word);
    match parts.as_slice() {
        [name] => simple(name),
        [base, "[", key, "]"] => simple(base) && simple(key),
        ["SoundLink", "(", link, ",", n, ")"] | ["SoundLink", "(", link, ",", "-", n, ")"] => {
            link.starts_with('"')
                && link.len() > 2
                && !link.contains('\\')
                && n.bytes().all(|c| c.is_ascii_digit())
        }
        _ => false,
    }
}

fn barrier(func: &str, args: &[&str]) -> bool {
    match (func, args) {
        ("UnitWaitUntilIdle" | "UnitGroupWaitUntilIdle", _) | ("SoundLengthQueryWait", []) => true,
        ("PortraitWaitForLoad", [name]) => {
            symbol(name, "gv_", false)
                || name
                    .strip_prefix("PortraitGetTriggerControl(uwPortrait47C")
                    .and_then(|s| s.strip_suffix(')'))
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        }
        ("TriggerWaitForTrigger", [trigger, "false" | "true"]) => {
            symbol(trigger, "gt_", false) || symbol(trigger, "gv_", false)
        }
        _ => false,
    }
}

impl Program {
    fn park(&mut self, tag: &str, args: Vec<String>) {
        self.count += 1;
        self.rows.push((self.count, tag.into(), args));
    }

    fn call(
        &mut self,
        name: &str,
        line: &str,
        n: usize,
        blocking: bool,
        banks: &Banks,
    ) -> Result<bool, String> {
        let Some(raw) = line.split_once('(').and_then(|(_, s)| s.strip_suffix(");")) else {
            return Ok(false);
        };
        match name {
            "UMS_FilmCampaign" | "UMSW_EndFilm" => {
                if name == "UMSW_EndFilm" && symbol(raw, "gv_", true) {
                    self.movies.push((self.count + 1, raw.into()))
                }
                self.park("film", vec![line.into()]);
            }
            "TriggerExecute" if blocking => {
                self.sleeps.insert(self.count + 1, n);
                self.park("join", vec![raw.into()]);
            }
            "TransmissionSendForPlayer" | "TransmissionSendForPlayerSelect" if blocking => {
                let mut args = arguments(raw)?;
                if args.len() != if name.ends_with("Select") { 13 } else { 12 } {
                    return Err("unexpected transmission signature".into());
                }
                let delay = format!("UMSW_LineTime(uwSlot,{})", args[8]);
                args[8] = &delay;
                self.park("dialogue", vec![format!("{name}({});", args.join(","))]);
            }
            "Wait" => {
                let Some((delay, clock)) = raw.rsplit_once(',') else {
                    return Ok(false);
                };
                let tag = match clock.trim() {
                    "c_timeReal" => "real",
                    "c_timeAI" => "ai",
                    "c_timeGame" => "game",
                    _ => return Ok(false),
                };
                self.sleeps.insert(self.count + 1, n);
                self.park(tag, vec![delay.into()]);
            }
            "UMSW_Audio" => {
                let args = arguments(raw)?;
                if !(2..=3).contains(&args.len()) {
                    return Err("invalid audio suspension".into());
                }
                self.park("audio", args.into_iter().map(String::from).collect())
            }
            _ => {
                let replay = if line == "SoundWait(uwCue47,0.0,c_soundOffsetEnd);" {
                    format!("if (uwCue47!=null) {{ {line} }}")
                } else if name == "BankWait" {
                    let handle = banks
                        .get(&n)
                        .ok_or_else(|| format!("unbound BankWait at action line {n}"))?;
                    self.banks.insert(self.count + 1, n);
                    format!("if ({handle}!=null) {{ {line} }}")
                } else if barrier(name, &arguments(raw)?) {
                    match self.rows.last() {
                        Some((0, prev, _))
                            if name == "SoundLengthQueryWait" && replayable_query(prev) =>
                        {
                            format!("{prev} {line}")
                        }
                        _ => line.to_owned(),
                    }
                } else {
                    return Ok(false);
                };
                self.park("barrier", vec![line.into(), replay])
            }
        }
        Ok(true)
    }
}

/// Input is already canonicalized. Require one statement per row so the
/// line-based liveness and Recovery proofs remain aligned after lowering.
pub fn lower(body: &str, banks: &Banks, effects: &Effects) -> Result<Program, String> {
    let syntax = Syntax::parse(body)?;
    let mut result = Program::default();
    let mut stack: Vec<usize> = vec![];
    let mut start = 0;
    for (offset, raw) in body.lines().enumerate() {
        let n = offset + 1;
        let line = raw.trim();
        let end = start + syntax.items[start..].partition_point(|t| t.line == n);
        let ts = &syntax.items[start..end];
        let first = start;
        start = end;
        if ts.is_empty() {
            continue;
        }
        let name = ts[0].text;
        if ts.len() == 1 && name == "}" {
            let i = stack.pop().ok_or("unbalanced closing brace")?;
            result.rows[i].0 = result.rows.len();
            continue;
        }
        if ts.last().unwrap().text == "{" {
            if !matches!(name, "if" | "else" | "while" | "for") {
                return Err("nonstandard block".into());
            }
            let mut label = line
                .strip_suffix('{')
                .ok_or("nonstandard block")?
                .trim()
                .to_owned();
            if name == "for" {
                let (head, rest) = label.split_once('(').ok_or("invalid for condition")?;
                let (init, rest) = rest.split_once(';').ok_or("invalid for initializer")?;
                if !init.trim().is_empty() {
                    if ts.len() < 5 || ts[2].kind != Kind::Name || ts[3].text != "=" {
                        return Err("unsupported loop initializer".into());
                    }
                    result.rows.push((0, format!("{};", init.trim()), vec![]));
                    label = format!("{head}(;{rest}");
                }
            }
            stack.push(result.rows.len());
            result.rows.push((0, label, vec![]));
            continue;
        }
        let direct = ts.len() >= 4
            && ts[1].text == "("
            && syntax.closes[first + 1] == end - 2
            && ts.last().unwrap().text == ";";
        if direct && result.call(name, line, n, effects.suspends(&syntax, first), banks)? {
            continue;
        }
        let guard = if name == "if" && ts.len() > 5 && ts[1].text == "(" {
            let after = syntax.closes[first + 1] + 1;
            after < end
                && matches!(
                    syntax.items[after..end]
                        .iter()
                        .map(|t| t.text)
                        .collect::<Vec<_>>()
                        .as_slice(),
                    ["{", "break" | "continue", ";", "}"]
                        | ["{", "return", "true" | "false", ";", "}"]
                )
                && effects.wait_calls(line)?.is_empty()
        } else {
            false
        };
        if !guard
            && (ts.last().unwrap().text != ";"
                || ts.iter().any(|t| matches!(t.text, "{" | "}"))
                || ts
                    .windows(2)
                    .any(|w| w[0].text == "Wait" && w[1].text == "("))
        {
            return Err(format!(
                "non-game wait or multiline statement {}",
                line.chars().take(65).collect::<String>()
            ));
        }
        result.rows.push((0, line.into(), vec![]));
    }
    if !stack.is_empty() || result.count == 0 {
        return Err("incomplete trigger".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frames::allocation::Stores;
    #[test]
    fn waits_match_exact_nodes_and_owners() {
        let src = r#"Print("Wait(1,c_timeGame);");
if (yes) {
    TriggerExecute(child,true,(false));
    Wait(MinI(2,3), c_timeGame);
}
else {
    BankWait(b);
    Wait(1,c_timeReal);
}"#;
        let tree = lower(src, &Banks::from([(7, "b".into())]), &Effects::catalog()).unwrap();
        assert_eq!(tree.sleeps, Lines::from([(1, 4), (3, 8)]));
        assert_eq!(tree.banks, Lines::from([(2, 7)]));
        let result = emit::render(
            &tree.rows,
            &emit::Worker::default(),
            &Stores::default(),
            String::new(),
            false,
        )
        .unwrap()
        .join("\n");
        assert!(result.contains("if (uwPc==0 || (uwPc>=1 && uwPc<=3))"));
        assert!(result.contains("if (b!=null) { BankWait(b); }"));
        assert!(result.contains("uwDelay=MinI(2,3);"));
        assert_eq!(result.matches("TriggerExecute(").count(), 1);
    }
    #[test]
    fn rejects_unknown_barriers_and_invalid_tree_edits() {
        assert!(lower("BankWait(x);", &Banks::new(), &Effects::catalog()).is_err());
        assert!(lower("Wait(1,unknown);", &Banks::new(), &Effects::catalog()).is_err());
        let rows = [(2, "game".into(), vec!["1".into()])];
        assert!(emit::render(
            &rows,
            &emit::Worker::default(),
            &Stores::default(),
            String::new(),
            false
        )
        .is_err());
    }
    #[test]
    fn clock_and_sound_replay() {
        let src =
            "SoundLengthQuery(SoundLink(\"x\", -1));\nSoundLengthQueryWait();\nWait(1,c_timeAI);";
        let tree = lower(src, &Banks::new(), &Effects::catalog()).unwrap();
        assert_eq!(
            tree.rows[1].2[1],
            src.replace('\n', " ").split(" Wait(").next().unwrap()
        );
        assert_eq!(tree.rows[2].1, "ai");
    }
}
