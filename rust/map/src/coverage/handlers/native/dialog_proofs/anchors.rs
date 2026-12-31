//! Some empty dialogs exist solely to position other windows. A reference
//! passed as the relative parent is safe only when each edge connects two
//! known constructors. Do not treat a control, alias or callback as an edge.
use super::{
    constructor, dialogs, Analysis, Dialogs, Graph, Module, Names, Routes, Schedule, Value,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::{calls::Syntax, keys::binding_key};

type Families = BTreeMap<String, Vec<String>>;

fn single_site(tree: &Value, path: &str) -> Option<usize> {
    let mut rows = tree["widgets"]["dialogPublications"]
        .as_array()?
        .iter()
        .filter(|r| r[0] == path);
    let at = usize::try_from(rows.next()?[1].as_u64()?).ok()?;
    rows.next().is_none().then_some(at)
}

// An apparently straight-line block can suspend inside a helper. Follow
// local calls in the creation interval and reject recursion, unknown calls
// and layout changes. A control factory may not create another window.
fn uninterrupted(syntax: &Syntax<'_>, start: usize, end: usize) -> bool {
    let calls: Vec<_> = syntax.calls("").collect();
    let mut helpers = HashMap::new();
    for call in &calls {
        if call.index > 0
            && syntax.items[call.index - 1].text == "void"
            && syntax.items.get(call.after).is_some_and(|t| t.text == "{")
            && helpers.insert(call.name, call.after).is_some()
        {
            return false;
        }
    }
    let mut seen = HashSet::new();
    let mut spans = vec![(start, end, true)];
    while let Some((lo, hi, outer)) = spans.pop() {
        for c in calls.iter().filter(|c| c.start >= lo && c.start < hi) {
            if let Some(&open) = helpers.get(c.name) {
                if !seen.insert(c.name) {
                    continue;
                }
                let mut depth = 1;
                let mut body = syntax.items[open + 1..].iter();
                let Some(close) = body.find(|t| {
                    match t.text {
                        "{" => depth += 1,
                        "}" => depth -= 1,
                        _ => {}
                    }
                    depth == 0
                }) else {
                    return false;
                };
                // Restrict helper bodies to leaf-level UI operations. This
                // also rules out nested callbacks that can recurse or yield.
                if calls.iter().any(|nested| {
                    nested.start > syntax.items[open].start
                        && nested.start < close.start
                        && helpers.contains_key(nested.name)
                }) {
                    return false;
                }
                spans.push((syntax.items[open].start, close.start, false));
                continue;
            }
            match c.name {
                "DialogCreate" | "DialogLastCreated" | "DialogSetPositionRelative" if outer => (),
                "libNtve_gf_CreateDialogItemLabel"
                | "libNtve_gf_CreateDialogItemButton"
                | "DialogControlSetVisible"
                | "DialogControlLastCreated"
                | "StringExternal"
                | "StringToText"
                | "Color"
                | "ColorWithAlpha"
                | "PlayerGroupAll" => (),
                _ => return false,
            }
        }
    }
    true
}

// The next constructor must replace the cursor immediately. Otherwise an
// anonymous child may exist even when no named control refers to this root.
fn family(root: &str, syntax: &Syntax<'_>, tree: &Value, known: &Names) -> Option<Vec<String>> {
    let t = &syntax.items;
    let at = |i: usize| t.get(i).map_or("", |x| x.text);
    let site = single_site(tree, root)?;
    let mut declared = 0;
    let mut cleared = 0;
    let mut written = 0;
    let mut links = vec![];
    let mut children = HashSet::new();
    for (i, word) in t.iter().enumerate().filter(|(_, token)| token.text == root) {
        let prev = at(i.checked_sub(1)?);
        if prev == "int" && at(i + 1) == ";" {
            declared += 1;
            continue;
        }
        if at(i + 1) == "=" {
            if at(i + 2) == "c_invalidDialogId" && at(i + 3) == ";" {
                cleared += 1;
                continue;
            }
            if t[i + 2].start != site
                || at(i + 2) != "DialogLastCreated"
                || at(i + 3) != "("
                || at(i + 4) != ")"
                || at(i + 5) != ";"
                || at(i + 6) != "DialogCreate"
            {
                return None;
            }
            written += 1;
            continue;
        }
        if prev == "("
            && matches!(
                at(i.checked_sub(2)?),
                "DialogSetVisible" | "DialogIsVisible"
            )
            && at(i + 1) == ","
        {
            continue;
        }
        if word.start <= site
            || prev != ","
            || i < 12
            || at(i - 3) != ","
            || at(i - 5) != "("
            || at(i - 6) != "DialogSetPositionRelative"
            || at(i + 1) != ","
        {
            return None;
        }
        let child = at(i - 4);
        if !known.contains(child)
            || !children.insert(child)
            || child == root
            || at(i - 12) != child
            || at(i - 11) != "="
            || at(i - 10) != "DialogLastCreated"
            || at(i - 9) != "("
            || at(i - 8) != ")"
            || at(i - 7) != ";"
            || single_site(tree, child)? != t[i - 10].start
        {
            return None;
        }
        links.push(child.to_owned());
    }
    if declared != 1 || cleared != 1 || written != 1 || links.is_empty() {
        return None;
    }
    // No yield, branch or early exit can separate the linked publications.
    let start = t.binary_search_by_key(&site, |w| w.start).ok()?;
    let end = single_site(tree, links.last()?)?;
    for token in t[start..].iter().take_while(|w| w.start < end) {
        if matches!(
            token.text,
            "{" | "}"
                | "return"
                | "if"
                | "for"
                | "while"
                | "Wait"
                | "TriggerExecute"
                | "TriggerExecuteWait"
        ) {
            return None;
        }
    }
    if !uninterrupted(syntax, site, end) {
        return None;
    }
    Some(links)
}

pub(super) fn candidates(
    m: &Module,
    ast: &mut Analysis<'_>,
    graph: &Graph,
    existing: &Dialogs,
) -> Result<Families, String> {
    let source = &m.linking.marker_origin;
    if !source.contains("DialogSetPositionRelative")
        || graph.pending.len() < 2
        || [
            "DialogCreate",
            "DialogLastCreated",
            "DialogSetPositionRelative",
            "DialogIsVisible",
            "DialogSetVisible",
        ]
        .iter()
        .any(|name| graph.imports.contains(*name))
    {
        return Ok(Families::new());
    }
    let known: Names = graph
        .pending
        .keys()
        .filter(|p| {
            !p.contains(['[', '.'])
                && graph.builders.contains(*p)
                && !graph.private.contains(*p)
                && !graph.imports.contains(*p)
                && !existing.windows.contains_key(*p)
        })
        .cloned()
        .collect();
    if known.len() < 2 {
        return Ok(Families::new());
    }
    let tree = ast
        .project_tree(source)
        .map_err(|e| format!("Relative window ownership: {e:?}"))?;
    if tree["errors"].as_array().is_none_or(|v| !v.is_empty())
        || tree["functions"].as_array().into_iter().flatten().any(|f| {
            matches!(
                f[2].as_str(),
                Some(
                    "DialogCreate"
                        | "DialogLastCreated"
                        | "DialogSetPositionRelative"
                        | "DialogSetVisible"
                        | "DialogIsVisible"
                )
            )
        })
    {
        return Ok(Families::new());
    }
    let syntax = Syntax::parse(source)?;
    if syntax.calls("").any(|c| {
        matches!(
            c.name,
            "DialogDestroyAll"
                | "DialogControlDestroyAll"
                | "DialogGetRelativeDialog"
                | "DialogControlGetDialog"
        )
    }) {
        return Ok(Families::new());
    }
    let mut result = Families::new();
    for path in &known {
        if let Some(children) = family(path, &syntax, &tree, &known) {
            let code = constructor(&m.inventory.dialogs, path)?;
            if code.iter().filter(|&&t| t == "DialogCreate").count() == 1
                && code
                    .iter()
                    .all(|t| !t.contains("DialogControl") && !t.contains("DialogItem"))
                && code.ends_with(&[path, "=", "DialogLastCreated", "(", ")", ";"])
            {
                result.insert(path.clone(), children);
            }
        }
    }
    Ok(result)
}

impl Dialogs {
    pub(super) fn attach(
        &mut self,
        roots: Families,
        graph: &Graph,
        evidence: &[String],
    ) -> Result<(), String> {
        for (root, children) in roots {
            let Some(window) = self.windows.get_mut(&root) else {
                continue;
            };
            let retirement = dialogs::retirement(
                vec![(root.clone(), vec![])],
                &Names::new(),
                &graph.imports,
                &Routes::new(),
                false,
            );
            if !retirement.owners.contains(&root) {
                return Err(format!("Missing retirement for anchor {root}"));
            }
            self.modules.extend(retirement.code);
            self.notes.extend(retirement.notes);
            let prefix = format!("Supported\tDialog\t{root}\tPrivate artwork window.");
            let i = self
                .notes
                .iter()
                .position(|v| v.starts_with(&prefix))
                .ok_or_else(|| format!("Missing anchor history for {root}"))?;
            self.notes.remove(i);
            self.edits.push((evidence[graph.pending[&root]].clone(),format!("{prefix} Ordered layout root. Lifetime, visibility, panel identities and relative positions checked.")));
            self.notes.push(format!(
                "RelativeRoot71\tDialog\t{root}\t{}",
                children.join(",")
            ));
            window.panels = children;
            self.modules.push(
                include_str!(
                    "../../../../../../../src/ums_scenario/galaxy/RelativeWindows71.galaxy"
                )
                .into(),
            );
        }
        Ok(())
    }

    pub(in super::super) fn order_roots(&self, schedule: &mut Schedule) -> Result<(), String> {
        let mut used = HashSet::new();
        for (root, window) in &self.windows {
            if window.panels.is_empty() {
                continue;
            }
            let ordered = std::iter::once(root).chain(&window.panels);
            let slots: HashMap<_, _> = schedule
                .prepare
                .iter()
                .enumerate()
                .map(|(i, &n)| (&schedule.fields[n].path, (i, n)))
                .collect();
            let mut ids = vec![];
            let mut positions = vec![];
            for name in ordered {
                let Some(&(i, n)) = slots.get(name) else {
                    return Err(format!("No prepare slot for {name}"));
                };
                if !used.insert(i) {
                    return Err(format!("Ambiguous panel order for {name}"));
                }
                positions.push(i);
                ids.push(n);
            }
            positions.sort_unstable();
            for (i, n) in positions.into_iter().zip(ids) {
                schedule.prepare[i] = n;
            }
        }
        Ok(())
    }

    pub(in super::super) fn anchor_signatures(&self) -> impl Iterator<Item = String> + '_ {
        self.windows
            .iter()
            .filter(|(_, d)| !d.panels.is_empty())
            .map(|(r, d)| format!("{} {}", binding_key(r, "Dialog"), d.panels.join(",")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const SOURCE: &str = r#"
int root;
void InitGlobals(){root=c_invalidDialogId;}
void Create(){
    DialogCreate(640,480,c_anchorCenter,0,0,true);
    root=DialogLastCreated();
    DialogCreate(120,480,c_anchorCenter,0,0,true);
    left=DialogLastCreated();
    DialogSetPositionRelative(left,c_anchorLeft,root,c_anchorLeft,0,0);
    DialogCreate(520,480,c_anchorCenter,0,0,true);
    right=DialogLastCreated();
    DialogSetPositionRelative(right,c_anchorRight,root,c_anchorRight,0,0);
}
void Open(){if (!DialogIsVisible(root,1)){DialogSetVisible(root,PlayerGroupAll(),true);} if (DialogIsVisible(root,1)){return;}}
"#;
    fn prove(code: &str, drop_last: bool) -> Option<Vec<String>> {
        let syntax = Syntax::parse(code).unwrap();
        let mut sites: Vec<_> = syntax
            .items
            .windows(3)
            .filter(|w| w[1].text == "=" && w[2].text == "DialogLastCreated")
            .map(|w| json!([w[0].text, w[2].start]))
            .collect();
        if drop_last {
            sites.pop();
        }
        let tree = json!({"widgets":{"dialogPublications":sites}});
        let known = Names::from(["root".into(), "right".into(), "left".into()]);
        family("root", &syntax, &tree, &known)
    }

    #[test]
    fn edges_require_explicit_publications_in_order() {
        assert_eq!(prove(SOURCE, false).unwrap(), ["left", "right"]);
        assert!(prove(SOURCE, true).is_none());
        let helper=format!("void Add(){{DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);}}{}", SOURCE.replace("DialogCreate(520","Add();DialogCreate(520"));
        assert_eq!(prove(&helper, false).unwrap(), ["left", "right"]);
        for body in [
            SOURCE.replace("DialogCreate(120", "SetUnknown(root);DialogCreate(120"),
            SOURCE.replace("DialogCreate(520", "Wait(1.0, c_timeGame);DialogCreate(520"),
            SOURCE.replace(
                "DialogCreate(120",
                "DialogControlCreate(DialogLastCreated(),1); DialogCreate(120",
            ),
            SOURCE.replace("right=DialogLastCreated", "right=SomeOtherDialog"),
            SOURCE.replace("right,c_anchorRight,root", "left,c_anchorRight,root"),
            SOURCE.replace("DialogCreate(520", "ExternalHook();DialogCreate(520"),
            format!(
                "void Pause(){{Wait(1.0, c_timeGame);}}{}",
                SOURCE.replace("DialogCreate(520", "Pause();DialogCreate(520")
            ),
            SOURCE.replace("int root;", "int root; int root;"),
            SOURCE.replace("DialogIsVisible(root", "ExternalVisible(root"),
        ] {
            assert!(prove(&body, false).is_none(), "{body}");
        }
    }
}
