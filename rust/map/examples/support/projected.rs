//! The independent handler artifact contains the original window factory.
//! A retained projection adds guards at link time. Require the exact additions
//! without changing the factory, bank address, loop bounds or dispatch order.
use super::{invalid, io};
use std::collections::{HashMap, HashSet};

// The inspection artifact predates linking. An immutable anchored image
// replaces a raw factory with an occupancy proof. Translate only that exact
// factory, including its original owner. The packed persistent verifier also
// checks every slot, native kind, anchor and all three bank phases.
pub(super) fn linked_image(
    path: &str,
    parent: &str,
    kind: Option<&str>,
    guards: &mut [String; 2],
    rows: &[String],
) -> io::Result<bool> {
    let image = "c_triggerControlTypeImage";
    if kind != Some(image) {
        return Ok(false);
    }
    let prefix = format!("PersistentChild50\tControl\t{path}\t");
    let mut witnesses = rows.iter().filter_map(|s| s.strip_prefix(&prefix));
    let Some(witness) = witnesses.next() else {
        return Ok(false);
    };
    let bad = || invalid(format!("Inconsistent persistent image {path}"));
    let (owner, slots) = witness.split_once('\t').ok_or_else(bad)?;
    let anchor = format!("PersistentAnchor51\tControl\t{path}\t");
    let live = format!("LiveOwnerCheck\tControl\t{path}\t{parent}");
    let raw = format!("LiveControl48\tControl\t{path}\t");
    if parent.is_empty()
        || parent != owner
        || witnesses.next().is_some()
        || slots
            .split(',')
            .any(|slot| slot.split_once('=').map(|p| p.1) != Some(image))
        || rows.iter().filter(|s| s.starts_with(&anchor)).count() != 1
        || rows.iter().filter(|s| *s == &live).count() != 1
        || rows.iter().any(|s| s.starts_with(&raw))
    {
        return Err(bad());
    }
    let args = format!("k,{path},{parent}");
    let guard = |call: &str| format!("if (!{call}) {{ return; }} ");
    let save = guard(&format!("UMSF48_LiveOwner({args},true)"));
    let prepare = guard(&format!("UMSF48_LiveOwner({args},false)"));
    let old_save = save.clone() + &guard(&format!("UMSF48_SaveRaw({args},{image})"));
    let old_prepare = prepare.clone()
        + &guard(&format!("UMSF48_CheckRaw({args},{image},false,\"\")"))
        + &format!("{path}=UMSF48_PrepareRaw({args},{image}); ");
    if guards != &[old_save, old_prepare] {
        return Err(bad());
    }
    let key = ums_galaxy::keys::binding_key(path, "Control");
    *guards = [
        guard(&format!(
            "UMSF50_PersistentChild({args},UMSF50_Kind{key}(i0),0)"
        )) + &save,
        prepare,
    ];
    Ok(true)
}

#[test]
fn promotion_requires_an_exact_factory_and_matching_child_evidence() {
    let rows = [
        "LiveOwnerCheck\tControl\tx[i0]\tw[1]",
        "PersistentChild50\tControl\tx[i0]\tw[1]\t2=c_triggerControlTypeImage",
        "PersistentAnchor51\tControl\tx[i0]\ty[i0]\t0",
    ]
    .map(str::to_owned);
    let original = [
        "if (!UMSF48_LiveOwner(k,x[i0],w[1],true)) { return; } if (!UMSF48_SaveRaw(k,x[i0],w[1],c_triggerControlTypeImage)) { return; } ",
        "if (!UMSF48_LiveOwner(k,x[i0],w[1],false)) { return; } if (!UMSF48_CheckRaw(k,x[i0],w[1],c_triggerControlTypeImage,false,\"\")) { return; } x[i0]=UMSF48_PrepareRaw(k,x[i0],w[1],c_triggerControlTypeImage); ",
    ].map(str::to_owned);
    let check = |guards: &mut [String; 2], receipts: &[String]| {
        linked_image(
            "x[i0]",
            "w[1]",
            Some("c_triggerControlTypeImage"),
            guards,
            receipts,
        )
    };
    let mut guards = original.clone();
    assert!(check(&mut guards, &rows).unwrap());
    assert!(guards[0].starts_with("if (!UMSF50_PersistentChild(k,x[i0],w[1],"));
    assert_eq!(
        guards[1],
        "if (!UMSF48_LiveOwner(k,x[i0],w[1],false)) { return; } "
    );
    assert!(check(&mut guards, &rows).is_err());
    assert!(check(&mut original.clone(), &rows[..2]).is_err());
    let mut wrong = rows.clone();
    wrong[1] = wrong[1].replace("w[1]", "w[2]");
    assert!(check(&mut original.clone(), &wrong).is_err());
    assert!(!check(&mut original.clone(), &[]).unwrap());
}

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
    let pages = format!("StartupPages68\tDialog\t{path}\t");
    let indexed = path.contains('[');
    let tag = if indexed {
        "StartupGrid67"
    } else {
        "StartupRelative50"
    };
    let prefix = format!("{tag}\tDialog\t{path}\t");
    let mut anchors = rows.iter().filter_map(|row| row.strip_prefix(&prefix));
    let (capture, verify) = if rows.iter().any(|r| r.starts_with(&pages)) {
        if indexed || mask != "true" || anchors.next().is_some() {
            return Err(invalid("Invalid selected page"));
        }
        let name = ums_galaxy::transfer::window_slots::page_name(path);
        (
            format!(" if (!{name}(k,{path},0)) {{ return; }}"),
            format!("{name}(k,{path},2)"),
        )
    } else if let Some(parent) = anchors.next() {
        if parent == path || (mask == "true") == indexed || anchors.next().is_some() {
            return Err(invalid(format!("Invalid projected relation for {path}")));
        }
        let key = ums_galaxy::keys::binding_key(parent, "Dialog");
        if indexed {
            (
                format!(
                    r#" if (!UMSF67_AnchoredCell(k,{path},"{key}",{parent},0,{mask})) {{ return; }}"#
                ),
                format!(r#"UMSF67_AnchoredCell(k,{path},"{key}",{parent},2,{mask})"#),
            )
        } else {
            (
                format!(r#" if (!UMSF50_Relative(k,{path},"{key}",{parent},0)) {{ return; }}"#),
                format!(r#"UMSF50_Relative(k,{path},"{key}",{parent},2)"#),
            )
        }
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
