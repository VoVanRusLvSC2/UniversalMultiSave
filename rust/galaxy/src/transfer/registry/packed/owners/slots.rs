//! Compare the actual save loop and the preflight loop with the reported
//! rank, bounds and UMS12 key. A different owner cannot supply either half.
use super::{
    super::{
        calls::lex,
        workers::{count, rows_of, Bodies},
        CHECK, SAVE,
    },
    phases::local,
};
use crate::{keys::binding_key, transfer::Names};
use std::collections::HashSet;
use std::fmt::Write;

type Words<'a> = &'a [&'a str];
type Result<T> = std::result::Result<T, String>;

fn retained(words: Words, ends: &[usize], rows: &[String], paths: &Names) -> Result<()> {
    let helper = "UMSL47_HideDialog";
    let claims = rows_of::<2>(rows, "FixedHide50")?;
    let mut observed = HashSet::new();
    let mut definitions = vec![];
    for (i, pair) in words.windows(2).enumerate() {
        if pair != [helper, "("] {
            continue;
        }
        let close = ends[i + 1];
        if words.get(close + 1) == Some(&"{") {
            definitions.push(&words[i.saturating_sub(1)..=ends[close + 1]]);
        } else if i == 0 || words[i - 1] != "void" {
            let args = &words[i + 2..close];
            let path = args.concat();
            if paths.contains(&path) {
                if lex(&path)? != args {
                    return Err(format!("Malformed retained dialog {path}"));
                }
                observed.insert(path);
            }
        }
    }
    if claims.len() != observed.len()
        || !claims.is_empty()
            && (definitions.len() != 1 || definitions[0] != lex(galaxy!("RetainDialog"))?)
        || claims
            .iter()
            .any(|[role, path]| *role != "Dialog" || !observed.remove(*path))
    {
        return Err("Invalid retained startup dialog helper or owner".into());
    }
    Ok(())
}

fn scan(
    save: Words,
    check: Words,
    path: &str,
    shape: &str,
    presence: Option<&str>,
    mirrors: &std::collections::BTreeSet<usize>,
) -> Result<()> {
    let sizes = if shape == "-" {
        vec![]
    } else {
        shape.split(',').collect()
    };
    let mut prefix = String::new();
    let mut suffix = String::new();
    let key = binding_key(path, "Dialog");
    let mut address = format!(r#"k="{key}""#);
    if path.matches('[').count() != sizes.len() {
        return Err(format!("Invalid dialog dimensions {path}"));
    }
    for (i, &size) in sizes.iter().enumerate() {
        if !size.bytes().all(|c| c.is_ascii_digit()) || size.parse::<i32>().unwrap_or(0) <= 0 {
            return Err(format!("Invalid dialog dimensions {path}"));
        }
        write!(prefix, "i{i}=0;while(i{i}<{size}){{").unwrap();
        write!(address, r#"+"_"+IntToString(i{i})"#).unwrap();
    }
    for i in (0..sizes.len()).rev() {
        write!(suffix, "i{i}+=1;}}").unwrap();
    }
    if !mirrors.is_empty()
        && (sizes.len() != 1
            || mirrors
                .last()
                .is_some_and(|&s| s >= sizes[0].parse::<usize>().unwrap_or(0)))
    {
        return Err(format!("Invalid menu slots {path}"));
    }
    let skip = crate::transfer::window_slots::skip_mirrors(mirrors);
    let head = format!("{prefix}{skip}{address};");
    if let Some(mask) = presence.filter(|_| !mirrors.is_empty()) {
        let fixed =
            format!("{head}if(!UMSF49_FixedCell(k,{path},{mask},true)){{return false;}}{suffix}");
        if count(check, &fixed)? != 1 {
            return Err(format!("Missing permanent menu preflight {path}"));
        }
    }
    let preflight = format!("{head}{}{suffix}", galaxy!("WindowSlot50"));
    // A projected startup window has two independent contracts. The
    // permanent-slot guard and Live bit must be on the very same loop key.
    let guard = presence
        .map(|mask| format!("if(!UMSF50_StartupPresence(k,{path},{mask})){{return;}}"))
        .unwrap_or_default();
    let capture = format!(r#"{head}{guard}UMS_SaveBool(k+"Live",{path}>0);"#);
    if count(check, &preflight)? != 1 || count(save, &capture)? != 1 {
        return Err(format!("Missing or misbound dialog preflight {path}"));
    }
    Ok(())
}

pub(super) fn verify(
    words: Words,
    rows: &[String],
    roots: &Names,
    paths: &Names,
    ends: &[usize],
    bodies: &Bodies,
) -> Result<()> {
    let records = rows_of::<3>(rows, "WindowSlots50")?;
    let mut required = roots.clone();
    if records.len() != roots.len()
        || records
            .iter()
            .any(|[kind, path, _]| *kind != "Dialog" || !required.remove(*path))
    {
        return Err("Incomplete dialog preflight inventory".into());
    }
    if records.is_empty()
        && !words.contains(&"UMSL47_HideDialog")
        && !rows.iter().any(|r| r.starts_with("FixedHide50\t"))
    {
        return Ok(());
    }
    retained(words, ends, rows, paths)?;
    if records.is_empty() {
        return Ok(());
    }
    let normalize = |name: &str| -> Result<Vec<&str>> {
        Ok(bodies.get(name)?.iter().map(|s| local(s)).collect())
    };
    let save = normalize(SAVE)?;
    let check = normalize(CHECK)?;
    let projected = super::retained_roots(rows)?;
    let persistent = rows_of::<3>(rows, "StartupPresence50")?;
    let mut aliases = std::collections::BTreeMap::<_, std::collections::BTreeSet<usize>>::new();
    for [_, _, path, index, _, _] in rows_of::<6>(rows, "Roster101")? {
        let slot = index.parse::<usize>().map_err(|_| "Invalid menu index")?;
        if !aliases.entry(path).or_default().insert(slot) {
            return Err(format!("Duplicate menu alias {path}"));
        }
    }
    for [_, path, shape] in records {
        let mask = if projected.contains(path) {
            let mut matching = persistent
                .iter()
                .filter(|r| r[0] == "Dialog" && r[1] == path);
            let value = matching
                .next()
                .ok_or_else(|| format!("Missing occupancy for {path}"))?[2];
            if value.is_empty() || matching.next().is_some() {
                return Err(format!("Ambiguous occupancy for {path}"));
            }
            Some(value)
        } else {
            None
        };
        let slots = aliases.remove(path).unwrap_or_default();
        if let Some(mask) = mask.filter(|_| !slots.is_empty()) {
            let cells = crate::transfer::window_slots::grid_slots(path, mask)
                .ok_or_else(|| format!("Invalid menu occupancy {path}"))?;
            let width = shape.parse::<usize>().unwrap_or_default();
            if cells
                .iter()
                .any(|cell| cell.len() != 1 || cell[0] >= width || slots.contains(&cell[0]))
                || !crate::transfer::window_slots::menu_edges(rows, path, cells.iter())
            {
                return Err(format!("Conflicting menu ownership {path}"));
            }
        }
        scan(&save, &check, path, shape, mask, &slots)?;
    }
    if !aliases.is_empty() {
        return Err("Missing menu preflight".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::window_slots::emit;

    #[test]
    fn projected_mask_must_precede_live_on_the_same_key() {
        let key = binding_key("page", "Dialog");
        let guard = "if(!UMSF50_StartupPresence(k,page,true)){return;}";
        let op = format!(r#"k="{key}";"#);
        let save = format!(r#"{op}{guard}UMS_SaveBool(k+"Live",page>0);"#);
        let check = format!("{op}{}", galaxy!("WindowSlot50"));
        let verify = |body: &str, presence| {
            scan(
                &lex(body).unwrap(),
                &lex(&check).unwrap(),
                "page",
                "-",
                presence,
                &Default::default(),
            )
        };
        verify(&save, Some("true")).unwrap();
        assert!(verify(&save, None).is_err());
        assert!(verify(&save, Some("false")).is_err());
        for bad in [
            save.replace(guard, ""),
            save.replace("page,true", "other,true"),
            save.replace("k+", "j+"),
            save.replace(guard, &format!("{guard}{op}")),
            save.replace("page>0", "other>0"),
        ] {
            assert!(verify(&bad, Some("true")).is_err());
        }
    }

    #[test]
    fn loop_indices_do_not_alias_in_multidimensional_dialog_banks() {
        let path = "pages[i0][i1]".to_owned();
        let roots = Names::from([path.clone()]);
        let fields = vec![(
            path.clone(),
            "Dialog".to_owned(),
            vec![("i0".to_owned(), "2".into()), ("i1".to_owned(), "3".into())],
        )];
        let (guards, rows) = emit(&fields, &roots);
        let key = binding_key(&path, "Dialog");
        let save = format!(
            r#"void UMS_AutoSave(){{
            i0=0;while(i0<2){{i1=0;while(i1<3){{
                k="{key}"+"_"+IntToString(i0)+"_"+IntToString(i1);
                UMS_SaveBool(k+"Live",pages[i0][i1]>0);
                i1+=1;}}i0+=1;}}
        }}"#
        );
        let check = guards.join("\n");
        let validate = |save: &str, check: &str, rows: &[String]| {
            let script = format!("{save} bool UMS_AutoCheckFields(){{ {check} return true; }}");
            super::super::startup::verify(&lex(&script).unwrap(), rows, roots.clone(), false)
        };
        validate(&save, &check, &rows).unwrap();
        validate(
            &save.replace("i0", "umsLocal_i0_"),
            &check.replace("i0", "umsLocal_i0_"),
            &rows,
        )
        .unwrap();
        for bad in [
            save.replace("i1<3", "i1<2"),
            save.replace("ToString(i1)", "ToString(i0)"),
            save.replace("[i0][i1]", "[i1][i0]"),
        ] {
            assert!(validate(&bad, &check, &rows).is_err());
        }
        assert!(validate(&save, &check.repeat(2), &rows).is_err());
        assert!(validate(&save, &check, &[rows[0].clone(), rows[0].clone()]).is_err());
    }
}
