//! Track presentation state only if every mode change has moved into an
//! instrumented worker. An untracked exit could otherwise hide the game UI.
use super::registrations::patch;
use crate::{calls::Syntax, schema::Worker};

const MODE: &str = "libNtve_gf_CinematicMode";

pub fn instrument(
    source: &str,
    residual: &str,
    includes: &[String],
    workers: &mut [Worker],
) -> Result<bool, String> {
    if !source.contains(MODE)
        || residual.contains(MODE)
        || includes.iter().any(|s| s.contains(MODE))
        || source.contains("UMSW_GlobalCinema")
    {
        return Ok(false);
    }
    let mut changes = vec![];
    let mut writes = [0usize; 2];
    for (idx, worker) in workers.iter().enumerate() {
        if !worker.2.contains(MODE) {
            continue;
        }
        let tree = Syntax::parse(&worker.2)?;
        let mut edits = vec![];
        for call in tree.calls(MODE).filter(|c| c.name == MODE) {
            let at = |i: usize| tree.items.get(call.index + i).map_or("", |t| t.text);
            if call.after != call.index + 10
                || at(10) != ";"
                || at(3) != ","
                || at(4) != "PlayerGroupAll"
                || at(5) != "("
                || at(6) != ")"
                || at(7) != ","
                || at(8) != "c_transitionDurationImmediate"
                || !matches!(at(2), "true" | "false")
            {
                return Ok(false);
            }
            writes[usize::from(at(2) == "true")] += 1;
            edits.push((
                call.start,
                call.end,
                format!("UMSW_GlobalCinema({})", at(2)),
            ));
        }
        if edits.len() != worker.2.matches(MODE).count() {
            return Ok(false);
        }
        changes.push((idx, patch(&worker.2, edits)?));
    }
    if writes.contains(&0) || writes.iter().sum::<usize>() != source.matches(MODE).count() {
        return Ok(false);
    }
    for (idx, body) in changes {
        workers[idx].2 = body;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_closed_set_of_global_immediate_calls() {
        let call =
            "libNtve_gf_CinematicMode(true, PlayerGroupAll(), c_transitionDurationImmediate);";
        let s = format!("void f(){{{call}{}}}", call.replace("true", "false"));
        let worker = |s: &str| (1, "f".to_string(), s.to_string(), 1, vec![]);
        let mut ws = [worker(&s)];
        assert!(instrument(&s, "", &[], &mut ws).unwrap());
        assert_eq!(
            ws[0].2,
            "void f(){UMSW_GlobalCinema(true);UMSW_GlobalCinema(false);}"
        );
        for bad in [
            s.replace("All()", "Single(1)"),
            s.replace("Immediate", "Normal"),
            s.replace("false", "true"),
        ] {
            let mut ws = [worker(&bad)];
            assert!(!instrument(&bad, "", &[], &mut ws).unwrap());
            assert_eq!(ws[0].2, bad);
        }
        assert!(!instrument(&s, call, &[], &mut [worker(&s)]).unwrap());
        assert!(!instrument(&s, "", &[call.to_owned()], &mut [worker(&s)]).unwrap());
        assert!(!instrument(&(s.clone() + call), "", &[], &mut [worker(&s)]).unwrap());
    }
}
