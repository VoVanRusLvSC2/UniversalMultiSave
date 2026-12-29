//! Check startup array identity, sparse cell routes and animation ownership
//! against the executable, without concatenating adjacent Galaxy tokens.
use super::{
    calls::{endpoints, lex},
    owners::phases::local,
    workers::{count, rows_of, Bodies},
    CHECK, PREP, RESET, SAVE,
};
use crate::{
    packed::{positions, Words},
    presentation::{rewrite, Pass},
    transfer::owners::{grid_key, indexed},
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
mod history;

type Check<T> = Result<T, String>;
type Paths = BTreeSet<String>;
const HISTORY: &str = "UMSF50_GridHistory";
const CELL: &str = "UMSF50_GridCell";

fn template(words: Words, original: &str) -> Check<bool> {
    let linked = rewrite(original, Pass::Table)?;
    let normal = lex(original)?;
    let packed = lex(&linked)?;
    let mut n = positions(words, &normal).count();
    if normal != packed {
        n += positions(words, &packed).count();
    }
    Ok(n == 1)
}

fn paired(words: Words, ends: &[usize]) -> Check<Paths> {
    let mut save = Paths::new();
    let mut load = Paths::new();
    let mut prior_end = 0;
    for (i, pair) in words.windows(2).enumerate() {
        if pair == [HISTORY, "("] {
            let begin = ends[i + 1] + 1;
            if words.get(begin) == Some(&"{") {
                prior_end = ends[begin];
            }
        }
        if i < prior_end || pair != ["UMSL_Grid", "("] || words.get(i + 2) == Some(&"string") {
            continue;
        }
        let end = ends[i + 1];
        if end < i + 7 || words[i + 3] != "," || words[end - 2] != "," {
            return Err("Invalid grid fade call".into());
        }
        let target = match words[end - 1] {
            "true" => &mut save,
            "false" => &mut load,
            _ => return Err("Invalid grid fade call".into()),
        };
        let path = words[i + 4..end - 2]
            .iter()
            .map(|t| local(t))
            .collect::<Vec<_>>();
        let name = path.concat();
        if lex(&name)? != path || !target.insert(name) {
            return Err("Unpaired or repeated grid fade route".into());
        }
    }
    if save != load {
        return Err("Unpaired or repeated grid fade route".into());
    }
    Ok(save)
}

fn startup(words: Words, ends: &[usize], grids: &Paths, rows: &[String]) -> Check<()> {
    let records = rows_of::<4>(rows, "StartupGrid50")?;
    let mut types = BTreeMap::new();
    for [role, path, kind, _] in &records {
        if *role != "Control" || !grids.contains(*path) || types.insert(*path, *kind).is_some() {
            return Err(format!("Unknown startup grid {path}"));
        }
    }
    let history = history::verify(words, ends, rows, &records, &types)?;
    let cells = words.iter().filter(|w| **w == CELL).count();
    if cells == 0 && records.is_empty() {
        return Ok(());
    }
    if records.is_empty()
        || cells != 1 + 3 * (records.len() - history.len()) + 2 * usize::from(!history.is_empty())
    {
        return Err("Incomplete startup grid inventory".into());
    }
    if !template(words, galaxy!("StartupGrid50"))? {
        return Err("Changed startup grid validator".into());
    }
    let bodies = Bodies::new(words, ends);
    for (phase, name) in [SAVE, CHECK, PREP, RESET].iter().enumerate() {
        if phase == 3 && history.is_empty() {
            continue;
        }
        let body = bodies
            .get(name)
            .map_err(|_| format!("Missing or repeated startup grid phase {name}"))?;
        let body = body.iter().map(|t| local(t)).collect::<Vec<_>>();
        for (&path, kind) in &types {
            if phase == 3 && !history.contains(path) {
                continue;
            }
            let key = grid_key(path)?;
            let helper = if history.contains(path) {
                HISTORY
            } else {
                CELL
            };
            let exit = if matches!(phase, 1 | 2) {
                "return false;"
            } else {
                "return;"
            };
            let mut guard = format!("k={key};if(!{helper}(k,{path},{kind},{phase})){{{exit}}}");
            if phase == 0 {
                guard.push_str(&format!("if({path}>0){{UMSL_Grid(k,{path},true);}}"));
            }
            if count(&body, &guard)? != 1 {
                return Err(format!("Invalid startup grid phase {name} {path}"));
            }
        }
    }
    Ok(())
}

#[derive(Default)]
struct Fades<'a> {
    plan: Option<(usize, &'a str)>,
    owned: Paths,
    fades: Paths,
    parents: HashMap<&'a str, &'a str>,
}
impl<'a> Fades<'a> {
    fn parse(rows: &'a [String]) -> Check<Self> {
        let mut result = Self::default();
        for row in rows {
            let mut parts = row.split('\t');
            if row.starts_with("WidgetFadePlan\t") {
                let [_, "Control", n, stamp]: [&str; 4] = row
                    .split('\t')
                    .collect::<Vec<_>>()
                    .try_into()
                    .map_err(|_| "Malformed fade plan")?
                else {
                    return Err("Invalid fade plan kind".into());
                };
                let n = n.parse::<usize>().map_err(|_| "Invalid fade count")?;
                if n == 0 || result.plan.replace((n, stamp)).is_some() {
                    return Err("Empty or repeated fade plan".into());
                }
                continue;
            }
            let Some(
                tag @ ("WidgetFactory"
                | "ScalarWidgetFactory"
                | "WidgetFadeHold"
                | "DirectClaim48"
                | "GuardedClaim48"
                | "BorrowedSlot48"
                | "BranchClaim48"),
            ) = parts.next()
            else {
                continue;
            };
            if parts.next() != Some("Control") {
                continue;
            }
            let path = parts.next().ok_or("Missing fade control")?;
            if tag == "GuardedClaim48" {
                result
                    .parents
                    .insert(path, parts.next().ok_or("Missing fade parent")?);
            }
            if tag == "WidgetFadeHold" {
                if !result.fades.insert(path.into()) {
                    return Err(format!("Duplicate fade route for {path}"));
                }
            } else {
                result.owned.insert(path.into());
            }
        }
        Ok(result)
    }
    fn check(&self, words: Words, ends: &[usize], grids: &Paths) -> Check<usize> {
        let targets = self.owned.union(grids);
        if let Some(path) = targets.clone().find(|f| !self.fades.contains(*f)) {
            return Err(format!("Missing fade route for {path}"));
        }
        let expected = targets.count();
        if expected == 0 && self.fades.is_empty() && self.plan.is_none() {
            return Ok(0);
        }
        let functions = Bodies::new(words, ends);
        let body = |name: &str| -> Check<Vec<&str>> {
            let def = functions
                .get(name)
                .map_err(|_| format!("Missing or duplicate fade callback {name}"))?;
            // Bodies includes the opening brace and excludes the closing one.
            Ok(def[1..]
                .iter()
                .map(|t| {
                    let token = local(t);
                    match token
                        .strip_prefix("umsLocal_")
                        .map(|s| s.trim_end_matches('_'))
                    {
                        Some(short @ ("id" | "pause" | "runActions")) => short,
                        _ => token,
                    }
                })
                .collect())
        };
        for (phase, flag) in [("Pause", "true"), ("Resume", "false")] {
            let expected = format!("if(runActions){{UMSF48_WidgetFades({flag});}}return true;");
            if body(&format!("UMSF48_{phase}Fades"))? != lex(&expected)? {
                return Err(format!("Invalid {phase} fade callback"));
            }
        }
        let dispatch = body("UMSF48_WidgetFades")?;
        if positions(&dispatch, &["UMSX_HoldControl", "("]).count() != self.fades.len() {
            return Err("Missing or repeated animation dispatch".into());
        }
        let guard = |path: &str| {
            format!(
                r#"id={path};if(id>0&&DataTableValueExists(true,"UMS.fadeEnd."+IntToString(id))"#
            )
        };
        const END: &str = "){UMSX_HoldControl(id,pause);}";
        for path in grids {
            let head = guard(path);
            let external = r#"&&!DataTableValueExists(true,"UMS47.ExternalUIRetired")"#;
            if count(&dispatch, &format!("{head}{END}"))?
                + count(&dispatch, &format!("{head}{external}{END}"))?
                != 1
            {
                return Err(format!("Wrong animation grid slot for {path}"));
            }
        }
        for path in &self.owned {
            let axes = path
                .split('[')
                .skip(1)
                .filter_map(|s| s.split_once(']').map(|x| x.0))
                .filter(|s| {
                    s.strip_prefix('i')
                        .is_some_and(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()))
                })
                .map(str::to_string)
                .collect::<Vec<_>>();
            let key = indexed(path, "Control", &axes);
            let owner = if let Some(parent) = self.parents.get(path.as_str()) {
                format!("UMSL48_OwnsChild({key},id,{parent})")
            } else {
                format!("UMSL47_Owns({key},true,id)")
            };
            if count(&dispatch, &format!("{}&&{owner}{END}", guard(path)))? != 1 {
                return Err(format!("Wrong animation owner or slot for {path}"));
            }
        }
        if let Some((n, stamp)) = self.plan {
            if n != self.fades.len()
                || crate::transfer::registered::fades::fingerprint(dispatch.iter().copied())
                    != stamp
            {
                return Err("Changed animation slot, guard or loop bounds".into());
            }
        }
        Ok(expected)
    }
}
pub fn verify(words: Words, rows: &[String]) -> Check<usize> {
    if rows.is_empty() {
        return Ok(0);
    }
    let ends = endpoints(words)?;
    let grids = paired(words, &ends)?;
    startup(words, &ends, &grids, rows)?;
    Fades::parse(rows)?.check(words, &ends, &grids)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verify_animation_loops_even_without_a_factory() {
        let path = "widgets[i0].icons[i1]";
        let mut plan = crate::transfer::registered::fades::Fades::default();
        plan.isolated.insert(path.into(), "owner[i0]".into());
        let axes = vec![("i0".into(), "4".into()), ("i1".into(), "9".into())];
        let rows = vec![(path.into(), "Control".into(), axes)];
        let (source, ledger) = plan.emit(&rows).unwrap().unwrap();
        let run = |s: &str| verify(&lex(s).unwrap(), &ledger);
        assert!(run(&source).is_ok());
        assert!(run(&source.replace("i1<9", "i1<8")).is_err());
        assert!(run(&source.replace("owner[i0]", "owner[i1]")).is_err());
        assert!(run(&source.replace("i1", "umsLocal_i1_")).is_ok());
        plan.gaps.insert(path.into());
        assert!(plan.emit(&rows).unwrap().is_none());
    }

    #[test]
    fn verify_whole_callbacks_including_the_final_semicolon() {
        let script=galaxy!("WidgetFadeHold").replace("@dispatch",galaxy!("WidgetFadeDispatch")).replace("@locals","").replace("@fields",
            r#"id=cell;if(id>0&&DataTableValueExists(true,"UMS.fadeEnd."+IntToString(id))){UMSX_HoldControl(id,pause);}"#);
        let source =
            format!("{script}\nvoid run(){{UMSL_Grid(k,cell,true);UMSL_Grid(k,cell,false);}}");
        let run = |s: &str| {
            verify(
                &lex(s).unwrap(),
                &["WidgetFadeHold\tControl\tcell".to_string()],
            )
        };
        assert_eq!(run(&source), Ok(1));
        for change in ["return true", "return tr ue;", "returntrue;"] {
            assert!(run(&source.replacen("return true;", change, 1)).is_err());
        }
    }
}
