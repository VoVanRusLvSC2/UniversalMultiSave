//! The independent handler artifact contains the original window factory.
//! A retained projection adds guards at link time. Require the exact additions
//! without changing the factory, bank address, loop bounds or dispatch order.
use super::{invalid, io};
use std::collections::{HashMap, HashSet};

pub(super) fn masks(rows: &[String]) -> io::Result<HashMap<&str, &str>> {
    let mut roots = HashSet::new();
    let mut masks = HashMap::new();
    for row in rows {
        if let Some(path) = row.strip_prefix("StartupRoot50\tDialog\t") {
            if path.is_empty() || path.contains('\t') || !roots.insert(path) {
                return Err(invalid(format!("Invalid projected root {path}")));
            }
        }
        if let Some(tail) = row.strip_prefix("StartupPresence50\tDialog\t") {
            let (path, mask) = tail
                .split_once('\t')
                .ok_or_else(|| invalid("Missing startup mask"))?;
            if mask.is_empty() || mask.contains('\t') || masks.insert(path, mask).is_some() {
                return Err(invalid(format!("Invalid startup mask for {path}")));
            }
        }
    }
    masks.retain(|p, _| roots.contains(p));
    if masks.len() != roots.len() {
        return Err(invalid("Unpaired startup root"));
    }
    Ok(masks)
}

#[cfg(test)]
pub(super) fn require(steps: &mut [String; 3], path: &str, mask: &str) -> io::Result<()> {
    linked_window(steps, path, mask, &[])
}

pub(super) fn linked_window(
    steps: &mut [String; 3],
    path: &str,
    mask: &str,
    rows: &[String],
) -> io::Result<()> {
    let live = format!(r#"UMS_SaveBool(k+"Live",{path}>0);"#);
    let readback = format!("!UMSF49_VerifyWindow(k,{path})");
    if steps[0].matches(&live).count() != 1 || steps[2].matches(&readback).count() != 1 {
        return Err(invalid(format!("Missing projected transfer for {path}")));
    }
    let prefix = format!("StartupRelative50\tDialog\t{path}\t");
    let mut anchors = rows.iter().filter_map(|row| row.strip_prefix(&prefix));
    let (capture, verify) = if let Some(parent) = anchors.next() {
        if parent == path || mask != "true" || anchors.next().is_some() {
            return Err(invalid(format!("Invalid projected relation for {path}")));
        }
        let key = ums_galaxy::keys::binding_key(parent, "Dialog");
        (
            format!(r#" if (!UMSF50_Relative(k,{path},"{key}",{parent},0)) {{ return; }}"#),
            format!(r#"UMSF50_Relative(k,{path},"{key}",{parent},2)"#),
        )
    } else {
        (
            String::new(),
            format!("UMSF49_FixedCell(k,{path},{mask},false)"),
        )
    };
    steps[0] = steps[0].replace(
        &live,
        &format!("if (!UMSF50_StartupPresence(k,{path},{mask})) {{ return; }} {live}{capture}"),
    );
    steps[2] = steps[2].replace(&readback, &format!("{readback} || !{verify}"));
    Ok(())
}

#[test]
fn paired_projection_keeps_the_factory_and_both_loop_checks() {
    let mut rows = vec!["StartupRoot50\tDialog\tp[i0]".to_string()];
    assert!(masks(&rows).is_err());
    rows.push("StartupPresence50\tDialog\tp[i0]\t(i0==1)".to_string());
    let mut steps = [
        r#"UMS_SaveBool(k+"Live",p[i0]>0);"#.into(),
        "factory".into(),
        "if (!UMSF49_VerifyWindow(k,p[i0])) { return; }".into(),
    ];
    assert!(require(&mut steps, "q[i0]", "true").is_err());
    require(&mut steps, "p[i0]", masks(&rows).unwrap()["p[i0]"]).unwrap();
    assert!(steps[0].contains("UMSF50_StartupPresence(k,p[i0],(i0==1))"));
    assert_eq!(steps[1], "factory");
    assert!(steps[2].contains("UMSF49_FixedCell(k,p[i0],(i0==1),false)"));
    rows.push(rows[1].clone());
    assert!(masks(&rows).is_err());
}
