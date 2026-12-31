//! Independent readback for startup-only windows. The order of overlapping
//! children affects click dispatch, so membership alone is not sufficient.
use super::{
    super::{
        calls::{endpoints, lex, locate},
        workers::{count, rows_of, Bodies},
        CHECK, RESET, SAVE,
    },
    phases::local,
    slots,
};
use crate::{
    keys::binding_key,
    transfer::{startup_rosters as roster, Names},
};
use std::collections::{HashMap, HashSet};
mod families;

pub(super) fn grid_mask(path: &str, mask: &str) -> bool {
    crate::transfer::window_slots::grid_slots(path, mask).is_some()
}

type Words<'a> = &'a [&'a str];
type Result<T> = std::result::Result<T, String>;
const RESTORE: &str = "UMS_AutoRestore";
const SURFACE: &str = "UMSF49_FixedSurface";
const CELL: &str = "UMSF49_FixedCell";

fn once(words: Words, expr: &str, context: &str) -> Result<usize> {
    if count(words, expr)? != 1 {
        return Err(format!(
            "Missing or duplicate startup operation for {context}: {expr}"
        ));
    }
    locate(words, expr)?.ok_or_else(|| format!("Missing startup operation for {context}"))
}

fn binding(rows: &[String], callback: &str, handle: &str, event: &str) -> bool {
    let prefix =
        format!("Supported\ttrigger\t{handle}\tSingle startup binding {callback}, {event}.");
    rows.iter().any(|r| r.starts_with(&prefix))
}

struct Script<'a> {
    words: Words<'a>,
    rows: &'a [String],
    bodies: Bodies<'a>,
    packed: bool,
}

impl<'a> Script<'a> {
    fn body(&self, name: &str) -> Result<Words<'a>> {
        let &(start, end) = self
            .bodies
            .ranges
            .get(name)
            .and_then(Option::as_ref)
            .ok_or_else(|| format!("Missing or duplicate startup function {name}"))?;
        if start < 3 || self.words[start - 3..start] != [name, "(", ")"] {
            return Err(format!("Changed startup parameters {name}"));
        }
        Ok(&self.words[start + 1..end])
    }

    fn phase(&self, name: &str) -> Result<Vec<&'a str>> {
        Ok(self.bodies.get(name)?.iter().map(|t| local(t)).collect())
    }

    fn order(&self, owner: &str, factory: &str, body: Words, members: &[&str]) -> Result<()> {
        let err = || format!("Changed startup child order {owner}");
        let mut created = Vec::new();
        for (i, pair) in body.windows(2).enumerate() {
            if pair != ["=", "DialogControlLastCreated"] {
                continue;
            }
            if i == 0 || !body[i + 2..].starts_with(&["(", ")", ";"]) {
                return Err(err());
            }
            let mut start = i - 1;
            while start >= 2 && body[start - 1] == "." {
                start -= 2;
            }
            created.push(body[start..i].concat());
        }
        let prefix = format!("WindowPreset\t{owner}\t");
        let mut presets = self.rows.iter().filter_map(|s| s.strip_prefix(&prefix));
        if let Some(record) = presets.next() {
            if !created.is_empty()
                || presets.next().is_some()
                || record.split('\t').nth(1) != Some(&members.join(","))
            {
                return Err(err());
            }
            let prepare = self.body(RESET)?;
            let mut pos = once(prepare, &format!("{factory}();"), owner)?;
            for member in members {
                let name = format!("UMSX_Child{}", binding_key(member, "Control"));
                let at = once(prepare, &format!("{name}("), member)?;
                if at <= pos {
                    return Err(err());
                }
                pos = at;
            }
        } else if created != members {
            return Err(err());
        }
        Ok(())
    }

    fn builders(&self, roots: &Names) -> Result<Names> {
        let mut recipes = HashMap::new();
        let mut supported = HashSet::new();
        for row in self.rows {
            if let Some(tail) = row.strip_prefix("Supported\tControl\t") {
                if let Some((field, _)) = tail.split_once('\t') {
                    supported.insert(field);
                }
            } else if row.starts_with("FixedBounded50\t") || row.starts_with("FixedProjection50\t")
            {
                let parent = row.split('\t').nth(2).ok_or("Malformed startup recipe")?;
                if recipes.insert(parent, row).is_some() {
                    return Err(format!("Duplicate startup recipe {parent}"));
                }
            }
        }
        let mut eager = Names::new();
        for [kind, parent, csv] in rows_of(self.rows, "FixedBuilder50")? {
            let fail = || format!("Invalid fixed builder family {parent}");
            let members = csv.split(',').collect::<Vec<_>>();
            let recipe = recipes.remove(parent);
            let mode = match recipe {
                Some(r) if r.starts_with("FixedBounded50\t") => None,
                Some(_) => Some("Raw48"),
                None => Some("Child"),
            };
            let bound = roster::bindings(parent, self.rows).ok_or_else(fail)?;
            let expected: HashSet<_> = bound
                .iter()
                .filter_map(|(&p, &(_, m))| mode.is_none_or(|v| v == m).then_some(p))
                .collect();
            if kind != "Dialog"
                || parent.contains('[')
                || roots.contains(parent)
                || !eager.insert(parent.into())
                || expected.len() != members.len()
                || members.iter().copied().collect::<HashSet<_>>() != expected
                || !expected.is_subset(&supported)
            {
                return Err(fail());
            }
            let factory = format!("UMSX_UI{}", binding_key(parent, "Dialog"));
            let body = self.body(&factory)?;
            match recipe {
                Some(r) if mode.is_none() => {
                    roster::verify_bounded(r, &members, body, self.rows, self.packed)?
                }
                Some(r) => roster::verify_projection(parent, r, &members, body, self.rows)?,
                None => self.order(parent, &factory, body, &members)?,
            }
        }
        if !recipes.is_empty() {
            return Err("Unbound projected family".into());
        }
        Ok(eager)
    }

    fn template(&self, name: &str, templates: &[&str], expected: usize) -> Result<()> {
        let fail = || format!("Missing or altered startup helper {name}");
        let &(brace, end) = self
            .bodies
            .ranges
            .get(name)
            .and_then(Option::as_ref)
            .ok_or_else(fail)?;
        let start = (1..brace)
            .rev()
            .find(|&i| self.words[i] == name)
            .ok_or_else(fail)?;
        if self.words.iter().filter(|&&w| w == name).count() != expected {
            return Err(fail());
        }
        for source in templates {
            if self.words[start - 1..=end] == lex(source)? {
                return Ok(());
            }
        }
        Err(fail())
    }

    /// One active dialog may have many aliases but only the leading seat
    /// checks its surface. Each group contributes two cell guards and one
    /// call into the common readback helper, whose body is shared by all.
    fn active_windows(&self) -> Result<usize> {
        let mut paths = HashSet::new();
        for row in self.rows {
            let Some(tail) = row.strip_prefix("ActiveGroup51\tDialog\t") else {
                continue;
            };
            let mut columns = tail.split('\t');
            let path = columns.next().unwrap_or_default();
            if path.strip_suffix("[i0]") != columns.next()
                || !path.ends_with("[i0]")
                || !paths.insert(path)
            {
                return Err("Invalid shared startup window inventory".into());
            }
        }
        let wrappers = self
            .words
            .iter()
            .filter(|&&w| w == "UMSF51_CheckActiveWindow")
            .count();
        if wrappers != paths.len() + usize::from(!paths.is_empty()) {
            return Err("Unexpected shared window readback count".into());
        }
        if paths.is_empty() {
            return Ok(0);
        }
        let words = self.words.iter().map(|t| local(t)).collect::<Vec<_>>();
        let source = galaxy!("ActiveChild51").replace("\r\n", "\n");
        let (wrapper, _) = source
            .split_once("\n\n")
            .ok_or("Missing shared window helper")?;
        once(&words, wrapper, "active window readback")?;
        for path in &paths {
            let lead = format!("UMSF51_Lead{}", binding_key(path, "Dialog"));
            for before in [true, false] {
                once(&words, &format!("if(i0=={lead}()){{if(!UMSF49_FixedCell(k,{path},true,{before})){{return false;}}}}"), path)?;
            }
            once(
                &words,
                &format!("if(i0=={lead}()){{if(!UMSF51_CheckActiveWindow(k,{path})){{return;}}}}"),
                path,
            )?;
        }
        Ok(paths.len())
    }

    // Each group has separate save, prepare and readback calls. There is
    // exactly one shared window helper, with one surface and one cell call.
    fn conditional_windows(&self) -> Result<usize> {
        let mut owners = HashSet::new();
        let mut buttons = HashSet::new();
        let mut claims = HashMap::new();
        for [kind, path, owner, button, lo, hi, width, handler] in
            rows_of::<8>(self.rows, "Roster60")?
        {
            let mask = match kind {
                "Dialog" if path == owner && owners.insert(owner) => 1,
                "Control" if path == format!("{button}[i0]") && buttons.insert(button) => 2,
                _ => return Err("Invalid conditional button group".into()),
            };
            let parse = |s: &str| {
                s.parse::<usize>()
                    .map_err(|_| "Invalid button group extent")
            };
            let (low, high, size) = (parse(lo)?, parse(hi)?, parse(width)?);
            if low == 0
                || low > high
                || high > 15
                || high >= size
                || size > 64
                || handler.is_empty()
            {
                return Err("Invalid conditional button bounds".into());
            }
            *claims
                .entry((owner, button, low, high, size, handler))
                .or_insert(0) |= mask;
        }
        let count = owners.len();
        if claims.values().any(|&v| v != 3)
            || self.words.iter().filter(|&&w| w == "UMSF60_Window").count()
                != 3 * count + usize::from(count > 0)
            || self.words.iter().filter(|&&w| w == "UMSF60_Cell").count()
                != 3 * count + usize::from(count > 0)
        {
            return Err("Incomplete conditional button inventory".into());
        }
        if count == 0 {
            return Ok(0);
        }
        let raw = galaxy!("RosterCheck60");
        let packed = crate::presentation::rewrite(raw, crate::presentation::Pass::Table)?;
        if once(self.words, raw, "button group").is_err() {
            once(self.words, &packed, "packed button group")?;
        }
        let check = self.phase(CHECK)?;
        let restore = self.phase(RESTORE)?;
        for owner in owners {
            once(
                &check,
                &format!("if(!UMSF60_Window(k,{owner},true)){{return false;}}"),
                owner,
            )?;
            once(
                &restore,
                &format!("if(!UMSF60_Window(k,{owner},false)){{return;}}"),
                owner,
            )?;
        }
        Ok(1)
    }

    fn surfaces(&self, fixed: usize, cells: usize, atomic: usize) -> Result<()> {
        let histories: HashSet<_> = self
            .rows
            .iter()
            .filter_map(|s| s.split_once('\t').map(|r| r.0))
            // A standalone artwork dispatcher conflicts with a family
            // dispatcher. All typed family records share one implementation
            // whose complete roster is independently checked by journals.
            .filter_map(|s| match s {
                "ArtHistory49" => Some("standalone"),
                "FamilyHistory50" | "PairHistory50" | "ArtFamily50" => Some("family"),
                _ => None,
            })
            .collect();
        if histories.len() > 1 {
            return Err("Conflicting window history modes".into());
        }
        let active = self.active_windows()?;
        let conditional = self.conditional_windows()?;
        let indexed = cells + atomic + active;
        let expected = 2 * (fixed - cells)
            + 1
            + usize::from(indexed + conditional != 0)
            + conditional
            + 2 * histories.len()
            // The relative panel verifier shares one fixed-root readback.
            // private::verify separately checks the exact helper and edges.
            + usize::from(self.rows.iter().any(|r| r.starts_with("RelativeRoot71\t")));
        let source = galaxy!("FixedWindow49");
        let packed = source.replace(
            "DataTableSetString(true,error,",
            "DataTableSetString(true,UMSX_TableKey(error),",
        );
        self.template(SURFACE, &[source, &packed], expected)?;
        if indexed + conditional != 0 {
            self.template(
                CELL,
                &[galaxy!("FixedCell49")],
                2 * indexed + 1 + usize::from(active != 0) + conditional,
            )?;
        } else if self.words.contains(&CELL) {
            return Err("Unreported fixed cell guard".into());
        }
        Ok(())
    }

    fn fixed(
        &self,
        records: &[Vec<&str>],
        eager: &Names,
        cells: &HashMap<&str, (&str, &str)>,
    ) -> Result<()> {
        let check = self.phase(CHECK)?;
        let restore = self.phase(RESTORE)?;
        let prepare = self.phase(RESET)?;
        if !cells.is_empty() && locate(&check, "int i0;")?.is_none() {
            return Err("Missing fixed cell index".into());
        }
        for row in self
            .rows
            .iter()
            .filter(|r| r.starts_with("FixedBounded50\t"))
        {
            for guard in roster::guards(row, self.rows)? {
                let parent = row.split('\t').nth(2).unwrap_or_default();
                if count(&check, &guard)? != 1 {
                    return Err(format!("Missing startup control preflight {parent}"));
                }
            }
        }
        for r in records {
            let ["FixedWindow49", "Dialog", path, creator, callback, handle, chain @ ..] =
                r.as_slice()
            else {
                return Err("Malformed fixed window".into());
            };
            if creator.is_empty()
                || chain.last() != Some(&"InitMap")
                || !binding(self.rows, callback, handle, "TriggerAddEventMapInit")
            {
                return Err(format!("Invalid fixed window binding {path}"));
            }
            let key = binding_key(path, "Dialog");
            if eager.contains(*path) {
                once(
                    &prepare,
                    &format!(r#"if(UMS_LoadBool(k+"Live")&&{path}<=0){{UMSX_UI{key}();}}"#),
                    path,
                )?;
            }
            let (before, after) = if let Some((slot, width)) = cells.get(*path) {
                (
                    format!(
                        r#"i0=0;while(i0<{width}){{if(!{CELL}("{key}_"+IntToString(i0),{path},i0=={slot},true)){{return false;}}i0+=1;}}"#
                    ),
                    format!("{CELL}(k,{path},i0=={slot},false)"),
                )
            } else {
                (
                    format!(r#"if(!{SURFACE}("{key}",0,true)){{return false;}}"#),
                    format!("{SURFACE}(k,{path},false)"),
                )
            };
            once(&check, &before, path)?;
            once(
                &restore,
                &format!("if(!UMSF49_VerifyWindow(k,{path})){{return;}}if(!{after}){{return;}}"),
                path,
            )?;
        }
        Ok(())
    }
}

pub fn verify(words: Words, rows: &[String], mut roots: Names, packed: bool) -> Result<()> {
    let mut fixed = Names::new();
    let mut atomic = Names::new();
    let mut records = vec![];
    let mut families = vec![];
    for row in rows {
        if let Some(tail) = row.strip_prefix("Supported\tDialog\t") {
            if let Some((path, reason)) = tail.split_once('\t') {
                if reason.starts_with("Fixed startup window.") {
                    fixed.insert(path.into());
                }
                if reason.starts_with("Atomic startup family.") {
                    atomic.insert(path.into());
                }
            }
        } else if row.starts_with("FixedWindow49\t") {
            records.push(row.split('\t').collect::<Vec<_>>());
        } else if row.starts_with("AtomicWindow50\t") {
            families.push(row.split('\t').collect::<Vec<_>>());
        }
    }
    let ends = endpoints(words)?;
    let script = Script {
        words,
        rows,
        bodies: Bodies::new(words, &ends),
        packed,
    };
    let eager = script.builders(&roots)?;
    if !eager.is_subset(&fixed) || !fixed.is_disjoint(&atomic) {
        return Err("Unverified fixed builder surface".into());
    }
    roots.extend(eager.iter().cloned());
    slots::verify(words, rows, &roots, &fixed, &ends, &script.bodies)?;
    for (claims, paths) in [(&records, &fixed), (&families, &atomic)] {
        let mut pending = paths.clone();
        if claims.len() != paths.len()
            || !paths.is_subset(&roots)
            || claims
                .iter()
                .any(|r| !r.get(2).is_some_and(|p| pending.remove(*p)))
        {
            return Err("Incomplete startup window inventory".into());
        }
    }
    if atomic.is_empty() && rows.iter().any(|r| r.starts_with("OnceWindow50\t")) {
        return Err("Delayed window missing its family".into());
    }
    let mut cells = HashMap::new();
    for [role, path, slot, width] in rows_of(rows, "FixedCell49")? {
        if role != "Dialog"
            || !fixed.contains(path)
            || !path.ends_with("[i0]")
            || cells.insert(path, (slot, width)).is_some()
            || !slot
                .parse::<u32>()
                .ok()
                .zip(width.parse::<u32>().ok())
                .is_some_and(|(s, w)| s < w)
            || !rows.contains(&format!("WindowSlots50\tDialog\t{path}\t{width}"))
        {
            return Err(format!("Invalid startup grid cell {path}"));
        }
    }
    let mut projected = super::retained_roots(rows)?;
    let persistent = rows_of::<3>(rows, "StartupPresence50")?;
    let mut anchors = HashMap::new();
    for [kind, child, parent] in rows_of::<3>(rows, "StartupRelative50")? {
        if kind != "Dialog"
            || !projected.contains(child)
            || child == parent
            || !persistent.contains(&["Dialog", parent, "true"])
            || !persistent.contains(&["Dialog", child, "true"])
            || anchors.insert(child, parent).is_some()
        {
            return Err(format!("Unverified startup anchor for {child}"));
        }
    }
    let grids = rows_of::<3>(rows, "StartupGrid67")?;
    for &[kind, child, parent] in &grids {
        if kind != "Dialog"
            || !projected.contains(child)
            || child == parent
            || parent.contains('[')
            || !persistent.contains(&["Dialog", parent, "true"])
            || !persistent
                .iter()
                .any(|[k, p, m]| *k == "Dialog" && *p == child && grid_mask(child, m))
            || anchors.insert(child, parent).is_some()
        {
            return Err(format!("Unverified startup grid {child}"));
        }
    }
    if !grids.is_empty() {
        let source = galaxy!("StartupGrid67");
        let packed = source.replace(
            "DataTableSetString(true,error,",
            "DataTableSetString(true,UMSX_TableKey(error),",
        );
        script.template(
            "UMSF67_AnchoredCell",
            &[source, &packed],
            1 + grids.len() * 3,
        )?;
    } else if words.contains(&"UMSF67_AnchoredCell") {
        return Err("Unreported startup grid".into());
    }
    if !anchors.is_empty() {
        let source = galaxy!("StartupRelative50");
        let packed = source.replace(
            "DataTableSetString(true,error,",
            "DataTableSetString(true,UMSX_TableKey(error),",
        );
        script.template(
            "UMSF50_Relative",
            &[source, &packed],
            1 + (anchors.len() - grids.len()) * 3 + usize::from(!grids.is_empty()),
        )?;
    } else if words.contains(&"UMSF50_Relative") {
        return Err("Unreported relative startup guard".into());
    }
    for [kind, child, parent] in rows_of::<3>(rows, "StartupPages68")? {
        if kind != "Dialog"
            || !projected.contains(child)
            || !persistent.contains(&["Dialog", child, "true"])
            || !grids.iter().any(|r| r[1] == parent)
            || anchors.insert(child, parent).is_some()
        {
            return Err(format!("Invalid page target for {child}"));
        }
        let slots = persistent
            .iter()
            .find(|r| r[1] == parent)
            .and_then(|r| crate::transfer::window_slots::grid_slots(parent, r[2]))
            .ok_or("Missing page slots")?;
        let source = crate::transfer::window_slots::page_template(child, parent, &slots);
        let packed = source.replace(
            "DataTableSetString(true,error,",
            "DataTableSetString(true,UMSX_TableKey(error),",
        );
        script.template(
            &crate::transfer::window_slots::page_name(child),
            &[&source, &packed],
            4,
        )?;
    }
    if !persistent.is_empty() {
        let save = script.phase(SAVE)?;
        let check = script.phase(CHECK)?;
        script.template(
            "UMSF50_StartupPresence",
            &[galaxy!("StartupPresence50")],
            1 + persistent.len(),
        )?;
        for [kind, path, mask] in &persistent {
            if *kind != "Dialog"
                || roots.contains(*path) != projected.remove(*path)
                || fixed.contains(*path)
                || atomic.contains(*path)
            {
                return Err(format!("Conflicting persistent dialog {path}"));
            }
            let key = super::phases::address(&super::key(path, "Dialog"), path, false);
            once(
                &save,
                &format!("k={key};if(!UMSF50_StartupPresence(k,{path},{mask})){{return;}}"),
                path,
            )?;
            if let Some(parent) = anchors.get(path) {
                let addr = super::key(parent, "Dialog");
                if path.contains('[') || parent.contains('[') {
                    let call = |phase: u8| {
                        if parent.contains('[') {
                            let name = crate::transfer::window_slots::page_name(path);
                            format!("{name}(k,{path},{phase})")
                        } else {
                            format!("UMSF67_AnchoredCell(k,{path},{addr},{parent},{phase},{mask})")
                        }
                    };
                    once(
                        &save,
                        &format!(
                            r#"k={key};if(!UMSF50_StartupPresence(k,{path},{mask})){{return;}}UMS_SaveBool(k+"Live",{path}>0);if(!{}){{return;}}"#,
                            call(0)
                        ),
                        path,
                    )?;
                    once(
                        &check,
                        &format!("k={key};if(!{}){{return false;}}", call(1)),
                        path,
                    )?;
                    once(
                        &script.phase(RESTORE)?,
                        &format!(
                            "k={key};if(!UMSF49_VerifyWindow(k,{path})||!{}){{return;}}",
                            call(2)
                        ),
                        path,
                    )?;
                    continue;
                }
                once(
                    &script.phase(RESTORE)?,
                    &format!("k={key};if(!UMSF49_VerifyWindow(k,{path})||!UMSF50_Relative(k,{path},{addr},{parent},2)){{return;}}"),
                    path,
                )?;
                once(
                    &save,
                    &format!(
                        r#"k={key};if(!UMSF50_StartupPresence(k,{path},true)){{return;}}UMS_SaveBool(k+"Live",{path}>0);if(!UMSF50_Relative(k,{path},{addr},{parent},0)){{return;}}"#
                    ),
                    path,
                )?;
                once(
                    &check,
                    &format!(
                        "k={key};if(!UMSF50_Relative(k,{path},{addr},{parent},1)){{return false;}}"
                    ),
                    path,
                )?;
            } else {
                once(
                    &check,
                    &format!(
                        "k={key};if(!UMSF49_FixedCell(k,{path},{mask},true)){{return false;}}"
                    ),
                    path,
                )?;
            }
        }
    }
    if !projected.is_empty() {
        return Err("Incomplete persistent roots".into());
    }
    if records.is_empty()
        && families.is_empty()
        && persistent.is_empty()
        && !rows
            .iter()
            .any(|r| r.starts_with("ActiveGroup51\tDialog\t") || r.starts_with("Roster60\t"))
    {
        return Ok(());
    }
    script.surfaces(
        fixed.len(),
        cells.len(),
        atomic.len() + persistent.len() - anchors.len(),
    )?;
    if !records.is_empty() {
        script.fixed(&records, &eager, &cells)?;
    }
    if !families.is_empty() {
        script.atomic(&families, &atomic)?;
    }
    Ok(())
}
