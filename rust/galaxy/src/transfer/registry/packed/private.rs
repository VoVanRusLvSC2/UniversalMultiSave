//! Verify each private window against its own lifetime, child identities,
//! draw order and the actual packed transfer phases.
use super::{
    calls::{endpoints, lex, locate},
    workers::{count, rows_of, Bodies},
    CHECK, RESET, SAVE,
};
use crate::{
    keys::binding_key,
    presentation::{rewrite, Pass},
    transfer::{
        art_order, dialogs,
        selectors::{shape, windows::same_worker},
        Names, Routes,
    },
};
use std::collections::{HashMap, HashSet};
const RESTORE: &str = "UMS_AutoRestore";
type Check<T> = Result<T, String>;

fn exact(words: &[&str], code: &str) -> Check<bool> {
    Ok(count(words, code)? == 1)
}
pub(super) fn dependency(words: &[&str], name: &str, source: &str) -> Check<()> {
    // Packing may rewrite table lookups. Do not double-count templates
    // whose indexed version differs only by comments or whitespace.
    let indexed = rewrite(source, Pass::Table)?;
    let mut total = count(words, source)?;
    if lex(&indexed)? != lex(source)? {
        total += count(words, &indexed)?;
    }
    if total != 1 {
        return Err(format!("Missing or repeated history dependency {name}"));
    }
    Ok(())
}

#[derive(Default)]
struct Inventory<'a> {
    windows: HashMap<&'a str, &'a str>,
    art: HashMap<&'a str, &'a str>,
    ordered: HashSet<&'a str>,
    histories: HashSet<&'a str>,
    images: HashMap<&'a str, (&'a str, &'a str)>,
    bindings: HashMap<&'a str, Vec<(&'a str, &'a str)>>,
}
impl<'a> Inventory<'a> {
    fn parse(rows: &'a [String]) -> Check<Self> {
        let mut plan = Self::default();
        let mut expected = HashSet::new();
        let mut certified = HashSet::new();
        let mut shared = HashSet::new();
        for row in rows {
            let Some((parent, desc)) = row
                .strip_prefix("Supported\tDialog\t")
                .and_then(|r| r.split_once('\t'))
            else {
                continue;
            };
            if let Some(detail) = desc.strip_prefix("Private window with staged child.") {
                if !expected.insert(parent) {
                    return Err(format!("Repeated private owner {parent}"));
                }
                if detail.starts_with(" Ordered private children") {
                    plan.ordered.insert(parent);
                }
                if detail.starts_with(" Shared image slot,") {
                    shared.insert(parent);
                }
            } else if desc.starts_with("Private artwork window.") && !certified.insert(parent) {
                return Err(format!("Repeated artwork owner {parent}"));
            }
        }
        for [kind, parent, members] in rows_of(rows, "PrivateWindow49")? {
            if kind != "Dialog"
                || parent.is_empty()
                || members.is_empty()
                || !expected.remove(parent)
                || plan.windows.insert(parent, members).is_some()
            {
                return Err(format!("Invalid private window {parent}"));
            }
        }
        if !expected.is_empty() {
            return Err("Missing private window".into());
        }
        for [kind, parent, digest] in rows_of(rows, "ArtWindow49")? {
            if kind != "Dialog" || parent.is_empty() || plan.windows.insert(parent, "").is_some() {
                return Err(format!("Invalid artwork lifetime {parent}"));
            }
            plan.art.insert(parent, digest);
        }
        for [kind, parent] in rows_of(rows, "ArtHistory49")? {
            if kind != "Dialog" || !plan.art.contains_key(parent) || !plan.histories.insert(parent)
            {
                return Err(format!("Invalid history ownership {parent}"));
            }
        }
        let mut history_owners = plan.histories.clone();
        for [kind, parent] in rows_of(rows, "ArtFamily50")? {
            if kind != "Dialog"
                || !plan.histories.is_empty()
                || !plan.art.contains_key(parent)
                || !certified.contains(parent)
                || !history_owners.insert(parent)
            {
                return Err(format!("Invalid shared history ownership {parent}"));
            }
        }
        if !certified.is_empty()
            && (certified != history_owners || certified.len() != plan.art.len())
        {
            return Err("Incomplete artwork history coverage".into());
        }
        for [kind, parent, path, cell] in rows_of(rows, "ImageWindow50")? {
            if kind != "Dialog"
                || !shared.remove(parent)
                || !path.ends_with("[i0]")
                || cell.is_empty()
                || !cell.bytes().all(|c| c.is_ascii_digit())
            {
                return Err(format!("Invalid shared slot owner {parent}"));
            }
            plan.images.insert(parent, (path, cell));
        }
        if !shared.is_empty() {
            return Err("Incomplete staged image window inventory".into());
        }
        for [kind, parent, child, source] in rows_of(rows, "SelectorWindow49")? {
            if kind != "Dialog"
                || !plan.windows.contains_key(parent)
                || plan.art.contains_key(parent)
            {
                return Err(format!("Unmatched selector window {parent}"));
            }
            plan.bindings
                .entry(parent)
                .or_default()
                .push((child, source));
        }
        Ok(plan)
    }

    fn history(&self, words: &[&str], rows: &[String]) -> Check<()> {
        if self.histories.is_empty() {
            if words.contains(&"UMSF49_ArtHandoff")
                && !rows
                    .iter()
                    .any(|r| r.starts_with("FamilyHistory50\t") || r.starts_with("PairHistory50\t"))
            {
                return Err("Unreported window history".into());
            }
            return Ok(());
        }
        dependency(words, "FixedWindow49", galaxy!("FixedWindow49"))?;
        dependency(
            words,
            "ArtHistory49",
            &art_order::history(self.histories.len(), false),
        )?;
        if self.histories.len() > 1 {
            let members = self
                .histories
                .iter()
                .map(|&p| (p.into(), binding_key(p, "Dialog"), None))
                .collect::<Vec<_>>();
            dependency(words, "ArtOrder49", &art_order::order(&members, false))?;
        }
        Ok(())
    }
}

pub(super) fn retirement(
    words: &[&str],
    rows: &[String],
    parent: &str,
    members: Vec<String>,
    keys: &Routes,
) -> Check<()> {
    let children = members.iter().cloned().collect();
    let out = dialogs::retirement(
        vec![(parent.into(), members)],
        &children,
        &Names::new(),
        keys,
        false,
    );
    let ([note], [code]) = (out.notes.as_slice(), out.code.as_slice()) else {
        return Err(format!("Missing window retirement {parent}"));
    };
    if rows.iter().filter(|r| *r == note).count() != 1 || !exact(words, code)? {
        return Err(format!("Invalid window retirement {parent}"));
    }
    Ok(())
}

fn image(
    words: &[&str],
    rows: &[String],
    parent: &str,
    group: &str,
    path: &str,
    cell: &str,
) -> Check<()> {
    let orders = rows_of::<4>(rows, "ImageOrder50")?;
    let mut order = orders.iter().filter(|r| r[0] == "Dialog" && r[1] == parent);
    let Some(&[_, _, worker, all]) = order.next() else {
        return Err(format!("Missing image order {parent}"));
    };
    let siblings = all.split(',').filter(|m| *m != path).collect::<Vec<_>>();
    let address = format!("ImageCell50\tControl\t{path}\t{cell}\t{parent}\t{worker}\t");
    let array = format!("ImageArray50\tControl\t{path}\t");
    if order.next().is_some()
        || siblings.join(",") != group
        || all.split(',').filter(|m| *m == path).count() != 1
        || rows.iter().filter(|r| r.starts_with(&address)).count() != 1
        || rows.iter().filter(|r| r.starts_with(&array)).count() != 1
    {
        return Err(format!("Incorrect staged window slot {parent}"));
    }
    let target = path.replace("[i0]", &format!("[{cell}]"));
    let members = all
        .split(',')
        .map(|m| {
            if m == path {
                target.clone()
            } else {
                m.to_owned()
            }
        })
        .collect();
    let keys = Routes::from([(target, format!("{}_{cell}", binding_key(path, "Control")))]);
    retirement(words, rows, parent, members, &keys)
}

fn artwork(
    index: &Bodies,
    words: &[&str],
    rows: &[String],
    parent: &str,
    digest: &str,
) -> Check<()> {
    retirement(words, rows, parent, vec![], &Routes::new())?;
    let key = binding_key(parent, "Dialog");
    for name in [format!("UMSX_UI{key}"), format!("UMSX_Retire{key}")] {
        let body = index.get(&name)?;
        let brace = index.ranges[name.as_str()].unwrap().0;
        if brace < 4
            || words[brace - 4..brace] != ["void", &name, "(", ")"]
            || words
                .windows(2)
                .filter(|pair| *pair == ["void", &name])
                .count()
                != 1
        {
            return Err(format!("Unexpected art definition {name}"));
        }
        if name.starts_with("UMSX_UI") && art_order::fingerprint(&body[1..]) != digest {
            return Err(format!("Changed artwork constructor for {parent}"));
        }
    }
    Ok(())
}

fn families(plan: &Inventory, words: &[&str], rows: &[String]) -> Check<()> {
    let mut selectors = HashMap::new();
    for [kind, path, choices, _] in rows_of(rows, "SelectorArray49")? {
        if kind != "Control" || selectors.insert(shape(path), choices).is_some() {
            return Err(format!("Ambiguous selector {path}"));
        }
    }
    let mut stages = HashMap::new();
    for [kind, child, parent, trigger, worker, step, _] in rows_of(rows, "StagedChild49")? {
        let pc = step
            .parse::<usize>()
            .map_err(|_| format!("Invalid stage {child}"))?;
        if kind != "Control"
            || stages
                .insert(child, (parent, trigger, worker, pc))
                .is_some()
        {
            return Err(format!("Invalid child stage {child}"));
        }
    }
    for (&parent, &group) in &plan.windows {
        if group.is_empty() {
            continue;
        }
        if let Some(&(path, cell)) = plan.images.get(parent) {
            image(words, rows, parent, group, path, cell)?;
            continue;
        }
        let children = group.split(',').map(str::to_owned).collect::<Vec<_>>();
        let bindings = plan.bindings.get(parent);
        let local = plan.ordered.contains(parent);
        if local && bindings.is_some() {
            return Err(format!("Unexpected borrowed child {parent}"));
        }
        if local && children.len() == 1 {
            let proof = format!("StagedDefault49\tControl\t{group}\t{parent}");
            let claim = format!("Supported\tControl\t{group}\t");
            let factory = format!(
                "BuilderControl49\tControl\t{group}\t{parent}\tc_triggerControlTypeImage\tChild\t"
            );
            if rows.iter().filter(|r| **r == proof).count() != 1
                || !rows.iter().any(|r| r.starts_with(&claim))
                || !rows.iter().any(|r| r.starts_with(&factory))
            {
                return Err(format!("Missing stock window child {parent}"));
            }
        }
        if local || bindings.is_some() {
            let mut used = HashSet::new();
            for &(child, source) in bindings.into_iter().flatten() {
                if !used.insert((child, source))
                    || !children.iter().any(|c| c == child)
                    || !selectors
                        .get(source)
                        .is_some_and(|targets| targets.split(',').any(|t| t == child))
                {
                    return Err(format!("Invalid selector window binding {parent}"));
                }
            }
            if !same_worker(&children, parent, &stages) {
                return Err(format!("Broken staged selector family {parent}"));
            }
            retirement(words, rows, parent, children, &Routes::new())?;
        } else if !rows.contains(&format!("StagedInheritance49\tControl\t{group}\t{parent}")) {
            return Err(format!("Unmatched window child {parent}"));
        }
    }
    Ok(())
}

fn sequence(words: &[&str], index: &Bodies) -> Check<()> {
    let name = "UMSF49_ArtOrder";
    if words.iter().filter(|&&w| w == name).count() != 5 {
        return Err("Missing or repeated art order transfer".into());
    }
    for (phase, num, ret) in [
        (SAVE, 0, "return;"),
        (CHECK, 1, "return false;"),
        (RESTORE, 2, "return;"),
        (RESET, 3, "return;"),
    ] {
        let body = index.get(phase)?;
        let at = locate(body, &format!("if(!{name}({num})){{{ret}}}"))?
            .ok_or_else(|| format!("Missing art transfer in {phase}"))?;
        if phase == RESET
            && body[..at]
                .iter()
                .any(|w| w.starts_with("UMSF49_ArtPrepare"))
        {
            return Err("Artwork sequence applied after a local window".into());
        }
    }
    Ok(())
}

fn phases(
    index: &Bodies,
    words: &[&str],
    parent: &str,
    group: &str,
    image: bool,
    history: bool,
    panels: &[&str],
) -> Check<()> {
    let k = binding_key(parent, "Dialog");
    let mut checks = String::new();
    let mut prev = None;
    if group.is_empty() {
        checks = format!(r#"if(!UMSF49_ArtRecord("{k}")){{return false;}}"#);
    } else {
        for child in group.split(',') {
            let slot = binding_key(child, "Control");
            checks += &format!(r#"if(!UMSF49_PrivateRecord("{k}","{slot}")){{return false;}}"#);
            if let Some(last) = prev {
                checks +=
                    &format!(r#"if(!UMSF49_PrivateOrder("{last}","{slot}")){{return false;}}"#);
            }
            prev = Some(slot);
        }
    }
    let addr = format!("k=\"{k}\";");
    let mut save = format!(
        r#"{addr}UMS_SaveBool(k+"Live",{parent}>0);if({parent}<=0){{UMS_SaveInt(k+"Life",1);}}else{{UMS_SaveInt(k+"Life",2);}}"#
    );
    let mut prep = addr.clone();
    for panel in panels.iter().rev() {
        prep += &format!("UMSF71_Detach(k,{panel});");
    }
    let mut restore = format!("{addr}if(!UMSF49_PrivateWindow(k,{parent})){{return;}}");
    if history {
        let recipe = galaxy!("ArtPrepare49")
            .replace("@key", &k)
            .replace("@owner", parent);
        let assignment =
            format!(r#"{parent}=UMSF49_ArtHandoff("{k}",{parent},DialogLastCreated());"#);
        if !exact(words, &recipe)? || !exact(words, &assignment)? {
            return Err(format!("Broken window history {parent}"));
        }
        prep += &format!("if(!UMSF49_ArtPrepare{k}()){{return;}}");
        save += "if(!UMSF49_ArtHistory(k,0,0)){return;}";
        checks += &format!(r#"if(!UMSF49_ArtHistory("{k}",1,0)){{return false;}}"#);
        restore += &format!("if(!UMSF49_ArtHistory(k,2,{parent})){{return;}}");
    }
    let make = if image {
        format!("{parent}=UMSF50_ImageWindow(k,{parent});")
    } else {
        format!("UMSX_UI{k}();")
    };
    prep += &format!(
        r#"if(UMS_LoadBool(k+"Live")&&{parent}<=0){{{make}}}else if(!UMS_LoadBool(k+"Live")&&UMS_LoadInt(k+"Life")==1&&{parent}>0){{UMSX_Retire{k}();}}"#
    );
    for (phase, code) in [
        (SAVE, save),
        (CHECK, checks),
        (RESET, prep),
        (RESTORE, restore),
    ] {
        if !exact(index.get(phase)?, &code)? {
            return Err(format!("Wrong private window transfer {parent} in {phase}"));
        }
    }
    Ok(())
}

pub fn verify(words: &[&str], rows: &[String]) -> Check<()> {
    let plan = Inventory::parse(rows)?;
    plan.history(words, rows)?;
    if plan.images.is_empty() {
        if words.contains(&"UMSF50_ImageWindow") {
            return Err("Unreported staged window factory".into());
        }
    } else if !exact(words, galaxy!("ImageWindow50"))? {
        return Err("Missing staged window factory".into());
    }
    let edges = rows_of::<3>(rows, "RelativeRoot71")?;
    let links = words.iter().filter(|&&w| w == "UMSF71_Link").count();
    let detach = words.iter().filter(|&&w| w == "UMSF71_Detach").count();
    if edges.is_empty() && (links != 0 || detach != 0) {
        return Err("Unreported relative panels".into());
    }
    if plan.windows.is_empty() {
        if !edges.is_empty() {
            return Err("Relative panels without a private owner".into());
        }
        if words.contains(&"UMSF49_PrivateRecord") || words.contains(&"UMSF49_PrivateWindow") {
            return Err("Unreported private window".into());
        }
        return Ok(());
    }
    let index = Bodies::new(words, &endpoints(words)?);
    if !exact(words, galaxy!("PrivateWindow49"))? {
        return Err("Incomplete private window transfer".into());
    }
    if plan.histories.len() > 1 {
        sequence(words, &index)?;
    }
    families(&plan, words, rows)?;
    let mut roots = HashMap::new();
    let mut members = HashSet::new();
    for [kind, parent, names] in edges {
        let panels: Vec<_> = names.split(',').collect();
        if kind != "Dialog"
            || !plan.art.contains_key(parent)
            || panels
                .iter()
                .any(|&p| p.is_empty() || p == parent || !members.insert(p))
        {
            return Err(format!("Invalid anchor group {parent}"));
        }
        let key = binding_key(parent, "Dialog");
        let prep = index.get(RESET)?;
        let mut last = locate(prep, &format!("UMSX_UI{key}();"))?.ok_or("Missing root creation")?;
        for panel in &panels {
            let item = binding_key(panel, "Dialog");
            let at = locate(prep, &format!("UMSX_UI{item}();"))?.ok_or("Missing attached panel")?;
            if at <= last
                || !exact(
                    index.get(CHECK)?,
                    &format!(r#"if(!UMSF71_Link("{key}",0,"{item}",0,true)){{return false;}}"#),
                )?
                || !exact(
                    index.get(RESTORE)?,
                    &format!(r#"if(!UMSF71_Link(k,{parent},"{item}",{panel},false)){{return;}}"#),
                )?
            {
                return Err(format!("Invalid layout edge {parent} -> {panel}"));
            }
            last = at;
        }
        if roots.insert(parent, panels).is_some() {
            return Err(format!("Duplicate anchor {parent}"));
        }
    }
    if !roots.is_empty() {
        dependency(words, "RelativeWindows71", galaxy!("RelativeWindows71"))?;
        // Each panel has one detach and two link checks, plus the helper definitions.
        if links != 1 + 2 * members.len() || detach != 1 + members.len() {
            return Err("Incorrect relative panel transfer count".into());
        }
    }
    for (&parent, &group) in &plan.windows {
        if let Some(digest) = plan.art.get(parent) {
            artwork(&index, words, rows, parent, digest)?;
        }
        phases(
            &index,
            words,
            parent,
            group,
            plan.images.contains_key(parent),
            plan.histories.contains(parent),
            roots.get(parent).map_or(&[], Vec::as_slice),
        )?;
    }
    Ok(())
}
