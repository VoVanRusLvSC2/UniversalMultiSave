//! Retain a single, private startup menu when its only retirement is a
//! global dialog clear. Other windows or an observable ID invalidate this
//! transformation. The ordinary startup proof still has to verify the parent.
use super::{active, children, identity, local, wrapper, Scope};
use crate::gui::transaction::splice;
use crate::gui::walk;
use roxmltree::Document;
use std::collections::{BTreeSet, HashSet};
use ums_galaxy::{calls::Syntax, effects::Effects, frames::registrations::patch};

pub struct Menu {
    pub window: String,
    pub handler: String,
    pub width: u32,
    pub height: u32,
    pub buttons: BTreeSet<String>,
}

pub struct Plan {
    pub menu: Menu,
    pub xml: String,
    pub code: String,
}

fn private(tree: &Syntax<'_>, effects: &Effects) -> Option<Menu> {
    let ts = &tree.items;
    let words: Vec<_> = ts.iter().map(|t| t.text).collect();
    let w = |i: usize| words.get(i).copied().unwrap_or("");
    let count = |name: &str| words.iter().filter(|v| **v == name).count();
    let injected = words
        .windows(4)
        .any(|s| s == ["TriggerAddEventMapInit", "(", "gt_UMSStart", ")"]);
    if count("DialogCreate") != 1
        || count("TriggerAddEventMapInit") != 1 + usize::from(injected)
        || count("DialogSetVisible") != 1
        || count("TriggerFind") != 0
    {
        return None;
    }
    let ctor = tree
        .calls("DialogCreate")
        .find(|s| s.name == "DialogCreate")?;
    let i = ctor.index;
    if ctor.spans.len() != 6
        || ctor.after != i + 14
        || !w(i + 6).starts_with("c_anchor")
        || !matches!(w(i + 12), "true" | "false")
    {
        return None;
    }
    let width = w(i + 2).parse::<u32>().ok()?;
    let height = w(i + 4).parse::<u32>().ok()?;
    w(i + 8).parse::<u32>().ok()?;
    w(i + 10).parse::<u32>().ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    let mut at = ctor.after + 1;
    let window = w(at);
    if !window.starts_with("gv_")
        || words.get(at + 1..at + 6)? != ["=", "DialogLastCreated", "(", ")", ";"]
        || words.get(at + 6..at + 18)?
            != [
                "DialogSetVisible",
                "(",
                "DialogLastCreated",
                "(",
                ")",
                ",",
                "PlayerGroupAll",
                "(",
                ")",
                ",",
                "true",
                ")",
            ]
        || w(at + 18) != ";"
    {
        return None;
    }
    at += 19;
    let functions = effects.fragments(tree).ok()?;
    let owner = functions
        .iter()
        .find(|f| f.body.0 <= ctor.start && ctor.end <= f.body.1)?;
    if functions.iter().any(|f| {
        f.name.starts_with("lib")
            || f.name.starts_with("Dialog")
            || f.name.starts_with("Trigger")
            || f.name == "PlayerGroupAll"
    }) {
        return None;
    }
    let handle = owner.name.strip_suffix("_Func")?;
    let init = format!("{handle}_Init");
    let quoted = format!("\"{}\"", owner.name);
    if !handle.starts_with("gt_")
        || handle == "gt_UMSStart"
        || !owner.waits.is_empty()
        || count(&owner.name) != 1
        || count(&init) != 2
        || count("InitGlobals") > 2
        || count(&format!("\"{}\"", owner.name)) != 1
        || !words
            .windows(4)
            .any(|s| s == ["TriggerAddEventMapInit", "(", handle, ")"])
    {
        return None;
    }
    let mut buttons = BTreeSet::new();
    let mut stock = 0;
    for site in tree.calls("") {
        let n = site.name;
        if n == "TriggerCreate" && !w(site.index + 2).starts_with('"') {
            return None;
        }
        if n == "DialogControlSetEnabled"
            && (site.spans.len() != 3
                || !buttons.contains(w(site.index + 2))
                || w(site.index + 3) != ",")
        {
            return None;
        }
        if n.starts_with("lib")
            && !matches!(
                n,
                "libA55E0401_gf_LoadUMS"
                    | "libA55E0401_InitLib"
                    | "libNtve_InitLib"
                    | "libNtve_gf_CinematicMode"
                    | "libNtve_gf_ConvertPlayerColorToColor"
                    | "libNtve_gf_CreatePingFacingAngle"
                    | "libNtve_gf_MainActorofUnit"
                    | "libNtve_gf_PlayAnimation"
                    | "libNtve_gf_SetAlliance"
                    | "libNtve_gf_UnitMoverExists"
                    | "libNtve_gf_CreateDialogItemButton"
                    | "libNtve_gf_CreateDialogItemLabel"
            )
        {
            return None;
        }
        if n.contains("Dialog")
            && !matches!(
                n,
                "DialogCreate"
                    | "DialogLastCreated"
                    | "DialogDestroyAll"
                    | "DialogSetVisible"
                    | "DialogControlLastCreated"
                    | "DialogControlSetEnabled"
                    | "EventDialogControl"
                    | "TriggerAddEventDialogControl"
                    | "libNtve_gf_CreateDialogItemLabel"
                    | "libNtve_gf_CreateDialogItemButton"
            )
        {
            return None;
        }
        if n == "DialogDestroyAll"
            && (!site.spans.is_empty()
                || site.start <= owner.body.1
                || w(site.after) != ";"
                || site.index == 0
                || !matches!(w(site.index - 1), ";" | "{" | "}"))
        {
            return None;
        }
        if n == "TriggerAddEventDialogControl"
            && (site.spans.len() != 4
                || w(site.index + 6) != "c_invalidDialogControlId"
                || w(site.index + 8) != "c_triggerControlEventTypeClick")
        {
            return None;
        }
        if !matches!(
            n,
            "libNtve_gf_CreateDialogItemLabel" | "libNtve_gf_CreateDialogItemButton"
        ) {
            continue;
        }
        if site.index != at
            || site.end >= owner.body.1
            || w(site.after) != ";"
            || words.get(at + 2..at + 6)? != ["DialogLastCreated", "(", ")", ","]
        {
            return None;
        }
        stock += 1;
        at = site.after + 1;
        if n == "libNtve_gf_CreateDialogItemButton" {
            if !w(at).starts_with("gv_")
                || !buttons.insert(w(at).to_string())
                || words.get(at + 1..at + 6)? != ["=", "DialogControlLastCreated", "(", ")", ";"]
            {
                return None;
            }
            at += 6;
        }
    }
    if buttons.is_empty()
        || count("DialogLastCreated") != 2 + stock
        || count("DialogControlLastCreated") != buttons.len()
        || words.get(at..at + 4)? != ["return", "true", ";", "}"]
        || ts[at + 3].start != owner.body.1
    {
        return None;
    }
    let mut declared = HashSet::new();
    for (i, &word) in words.iter().enumerate() {
        let before = |n: usize| i.checked_sub(n).map_or("", w);
        if word == handle {
            if before(1) == "trigger" && w(i + 1) == ";" {
                continue;
            }
            if words.get(i + 1..i + 7)
                == Some(&["=", "TriggerCreate", "(", quoted.as_str(), ")", ";"][..])
                || (before(2) == "TriggerAddEventMapInit" && before(1) == "(" && w(i + 1) == ")")
            {
                continue;
            }
            if before(2) != "TriggerEnable"
                || before(1) != "("
                || words.get(i + 1..i + 5)? != [",", "false", ")", ";"]
                || ts[i].start <= owner.body.1
            {
                return None;
            }
        }
        if word != window && !buttons.contains(word) {
            continue;
        }
        if before(1) == "int" && w(i + 1) == ";" && declared.insert(word) {
            continue;
        }
        if w(i + 1) == "=" {
            let (empty, getter) = if word == window {
                ("c_invalidDialogId", "DialogLastCreated")
            } else {
                ("c_invalidDialogControlId", "DialogControlLastCreated")
            };
            if (w(i + 2) == getter && owner.body.0 <= ts[i].start && ts[i].start < owner.body.1)
                || (w(i + 2) == empty
                    && w(i + 3) == ";"
                    && functions.iter().any(|f| {
                        f.name == "InitGlobals" && f.body.0 <= ts[i].start && f.body.1 > ts[i].start
                    }))
            {
                continue;
            }
        }
        if word != window
            && ((before(2) == "DialogControlSetEnabled" && before(1) == "(" && w(i + 1) == ",")
                || (before(4) == "EventDialogControl"
                    && before(3) == "("
                    && before(2) == ")"
                    && before(1) == "=="
                    && w(i + 1) == ")"))
        {
            continue;
        }
        return None;
    }
    (declared.len() == buttons.len() + 1).then(|| Menu {
        window: window.into(),
        handler: owner.name.clone(),
        width,
        height,
        buttons,
    })
}

pub fn prepare(
    xml: &str,
    code: &str,
    includes: &[String],
    effects: &Effects,
) -> Result<Option<Plan>, String> {
    if !includes.is_empty()
        || !code.contains("DialogDestroyAll")
        || !xml.contains("A87DDC9C")
        || !code.contains("libNtve_gf_CreateDialogItemButton")
    {
        return Ok(None);
    }
    let tree = Syntax::parse(code)?;
    let Some(menu) = private(&tree, effects) else {
        return Ok(None);
    };
    let body = format!(
        "DialogSetVisible({}, PlayerGroupAll(), false);",
        menu.window
    );
    let edits = tree
        .calls("DialogDestroyAll")
        .filter(|c| c.name == "DialogDestroyAll")
        .map(|c| (c.start, tree.items[c.after].end, body.clone()))
        .collect::<Vec<_>>();
    let doc = Document::parse(xml).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    if root.descendants().any(|n| {
        n.has_tag_name("Library")
            || n.attribute("Type") == Some("CustomScript")
            || n.has_tag_name("ScriptCode")
    }) {
        return Ok(None);
    }
    let scope = Scope::new(root);
    let order = walk(&scope.tree.0, scope.tree.1, &scope.tree.2, &HashSet::new())?;
    let functions = effects.fragments(&tree)?;
    let mut matched = HashSet::new();
    let mut patches = vec![];
    for n in children(root)
        .filter(|n| n.has_tag_name("Element") && n.attribute("Type") == Some("FunctionCall"))
    {
        let mut parts = children(n);
        let Some(f) = parts.next() else { continue };
        if !f.has_tag_name("FunctionDef")
            || f.attribute("Id") != Some("A87DDC9C")
            || f.attribute("Library") != Some("Ntve")
        {
            continue;
        }
        let id = identity(n).1;
        if parts.next().is_some() || id.is_empty() || !local(n) {
            return Ok(None);
        }
        let mut refs = root.descendants().filter(|r| {
            *r != n
                && local(*r)
                && r.attribute("Id") == Some(id.as_str())
                && r.attribute("Type") == Some("FunctionCall")
        });
        let Some(action) = refs.next() else {
            return Ok(None);
        };
        if refs.next().is_some() || !action.has_tag_name("Action") || !active(action) {
            return Ok(None);
        }
        let Some(trigger) = action.parent_element() else {
            return Ok(None);
        };
        if !order
            .triggers
            .iter()
            .any(|j| scope.nodes[scope.definitions[*j]] == trigger)
        {
            return Ok(None);
        }
        let Some(name) = children(trigger)
            .find(|r| r.has_tag_name("Identifier"))
            .and_then(|r| r.text())
        else {
            return Ok(None);
        };
        let callback = format!("gt_{name}_Func");
        let Some(f) = functions.iter().find(|f| f.name == callback) else {
            return Ok(None);
        };
        let Some((start, _, _)) = edits
            .iter()
            .find(|(a, b, _)| f.body.0 <= *a && *b <= f.body.1 && !matched.contains(a))
        else {
            return Ok(None);
        };
        matched.insert(*start);
        patches.push((n.range(), wrapper(&id, &body)));
    }
    if patches.is_empty() || patches.len() != edits.len() {
        return Ok(None);
    }
    Ok(Some(Plan {
        menu,
        xml: splice(xml, patches)?,
        code: patch(code, edits)?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const CODE: &str = r#"
int gv_D; int gv_B; trigger gt_Start;
bool gt_Start_Func(bool testConds,bool runActions){
    if (!runActions){return true;}
    DialogCreate(300,220,c_anchorCenter,0,0,true);
    gv_D=DialogLastCreated();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),40,30,c_anchorCenter,0,0,StringExternal("a"),StringExternal("b"),"");
    gv_B=DialogControlLastCreated();
    return true;
}
void gt_Start_Init(){
    gt_Start=TriggerCreate("gt_Start_Func");
    TriggerAddEventMapInit(gt_Start);
}
bool gt_Close_Func(bool testConds,bool runActions){
    TriggerEnable(gt_Start,false);
    DialogControlSetEnabled(gv_B,PlayerGroupAll(),false);
    DialogDestroyAll();
    return true;
}
void InitMap(){gt_Start_Init();}"#;
    const XML: &str = r#"<TriggerData>
    <Root><Item Type="Trigger" Id="A"/></Root>
    <Element Type="Trigger" Id="A"><Identifier>Close</Identifier><Action Type="FunctionCall" Id="B"/></Element>
    <Element Type="FunctionCall" Id="B"><FunctionDef Type="FunctionDef" Library="Ntve" Id="A87DDC9C"/></Element>
    </TriggerData>"#;
    #[test]
    fn only_a_private_startup_menu_can_survive_global_retirement() {
        let effects = Effects::catalog();
        let plan = prepare(XML, CODE, &[], &effects).unwrap().unwrap();
        assert_eq!(plan.menu.window, "gv_D");
        assert_eq!(plan.menu.buttons, BTreeSet::from(["gv_B".into()]));
        for text in [plan.xml, plan.code] {
            assert!(text.contains("DialogSetVisible(gv_D, PlayerGroupAll(), false);"));
            assert!(!text.contains("DialogDestroyAll") && !text.contains("A87DDC9C"));
        }
        for s in [
            "DialogCreate(1,1,c_anchorCenter,0,0,true);",
            "DialogControlSetVisible(gv_B,PlayerGroupAll(),true);",
            "int x=gv_B;",
            "int y=DialogLastCreated();",
            "TriggerExecute(gt_Start,true,true);",
            "TriggerEnable(gt_Start,true);",
            "TriggerAddEventMapInit(gt_Another);",
            "DialogControlSetEnabled(1,PlayerGroupAll(),true);",
            "libOpaque_gf_Start();",
        ] {
            assert!(
                prepare(XML, &format!("{CODE} void Extra(){{{s}}}"), &[], &effects)
                    .unwrap()
                    .is_none(),
                "{s}"
            );
        }
        for x in [
            XML.replace(">Close<", ">Other<"),
            XML.replace("<Action", "<Event"),
            XML.replace("Ntve", "Local"),
            XML.replace("<Action", "<Disabled/><Action"),
            XML.replace("<Action", r#"<Action Type="FunctionCall" Id="B"/><Action"#),
        ] {
            assert!(prepare(&x, CODE, &[], &effects).unwrap().is_none());
        }
        assert!(prepare(XML, CODE, &["void Custom(){}".into()], &effects)
            .unwrap()
            .is_none());
    }
}
