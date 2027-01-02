//! Additional ownership checks for replaceable per-record windows. A site
//! identifies a candidate, never a lifetime or a reason to run the builder.
//! Verify the observed owner and native type before touching the surface.
use super::super::live_windows::destination;
use super::{BTreeMap, Existing, Module, Output, Phase, Row, Syntax};
use std::collections::{BTreeSet, HashMap};
use ums_galaxy::{
    inventory::domains::root, keys::binding_key, transfer::registry::layout::declaration,
};

pub(super) const GUARD: &str =
    include_str!("../../../../../../../src/ums_scenario/galaxy/ExistingOwner52.galaxy");

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Child {
    pub(super) owner: String,
    pub(super) native: &'static str,
    // A single-site sibling is eligible only inside a complete set of
    // variants. It cannot establish a replaceable owner by itself.
    variant_only: bool,
}

fn previous(words: &[&str], at: usize) -> Option<usize> {
    let end = at.checked_sub(1)?;
    if words[end] != ";" {
        return None;
    }
    Some(
        words[..end]
            .iter()
            .rposition(|w| matches!(*w, ";" | "{" | "}"))
            .map_or(0, |i| i + 1),
    )
}

fn native(words: &[&str], at: usize) -> Option<&'static str> {
    let mut at = previous(words, at)?;
    if matches!(
        words[at],
        "libNtve_gf_SetDialogItemStyle" | "DialogControlFadeTransparency"
    ) {
        at = previous(words, at)?;
    }
    if words.get(at + 1..at + 6)? != ["(", "DialogLastCreated", "(", ")", ","] {
        return None;
    }
    match words[at] {
        "libNtve_gf_CreateDialogItemButton" => Some("c_triggerControlTypeButton"),
        "libNtve_gf_CreateDialogItemImage" => Some("c_triggerControlTypeImage"),
        _ => None,
    }
}

// Limit the projection to one direct window publication in a function.
// Its single record axis must also be the child's axis, not merely a slot
// of the same declaration.
fn window<'a>(body: &[&'a str]) -> Option<(&'a str, &'a str, &'a str, usize)> {
    let mut creates = body
        .iter()
        .enumerate()
        .filter(|(_, name)| **name == "DialogCreate");
    let (create, _) = creates.next()?;
    if creates.next().is_some() {
        return None;
    }
    let i = create + body[create..].iter().position(|v| *v == ";")? + 1;
    match body.get(i..)? {
        [root, "[", axis, "]", ".", field, "=", "DialogLastCreated", "(", ")", ";", ..] => {
            Some((root, axis, field, i))
        }
        [root, "[", "EventPlayer", "(", ")", "]", ".", field, "=", "DialogLastCreated", "(", ")", ";", ..] =>
        {
            let seat = ums_galaxy::frames::panel_children::grids::event_seat(&body[..i])?;
            Some((root, seat, field, i))
        }
        _ => None,
    }
}

type Helpers<'a> = HashMap<&'a str, (&'a str, &'a str)>;

// Unknown helpers, waits, reassignments of the seat and independent window
// operations invalidate an implicit DialogLastCreated association. Inspect
// nested calls too, including the arguments of a style or fade setter.
fn uninterrupted(body: &[&str], axis: &str) -> bool {
    body.windows(2).all(|pair| {
        let [word, next] = pair else {
            return false;
        };
        if *word == axis && *next == "=" {
            return false;
        }
        if *next != "(" || !word.starts_with(|c: char| c == '_' || c.is_alphabetic()) {
            return true;
        }
        matches!(
            *word,
            "if" | "while"
                | "for"
                | "Color"
                | "ColorWithAlpha"
                | "IntToText"
                | "EventPlayer"
                | "UnitGroupSelect"
                | "UnitGroupSelected"
                | "UnitSelect"
                | "UnitFromId"
                | "UISetButtonHighlighted"
                | "AbilityCommand"
                | "DialogControlCreate"
                | "DialogControlFadeTransparency"
                | "DialogControlLastCreated"
                | "DialogControlSetEnabled"
                | "DialogControlSetPosition"
                | "DialogControlSetSize"
                | "DialogLastCreated"
                | "PlayerGetColorIndex"
                | "PlayerGroupAll"
                | "PlayerGroupSingle"
                | "StringExternal"
                | "StringToText"
                | "libNtve_gf_ConvertPlayerColorToColor"
                | "libNtve_gf_CreateDialogItemButton"
                | "libNtve_gf_CreateDialogItemImage"
                | "libNtve_gf_CreateDialogItemLabel"
                | "libNtve_gf_SetDialogItemCamera"
                | "libNtve_gf_SetDialogItemColor"
                | "libNtve_gf_SetDialogItemRotation"
                | "libNtve_gf_SetDialogItemRenderPriority"
                | "libNtve_gf_SetDialogItemStyle"
                | "libNtve_gf_SetDialogItemTeamColor"
                | "libNtve_gf_SetDialogItemTooltip"
                | "libNtve_gf_SetDialogItemUnitLink"
        )
    })
}

fn view<'a>(body: &[&'a str], at: usize, helpers: &Helpers<'a>) -> Option<Child> {
    let [base, "[", axis, "]", ".", _] = body.get(at..at + 6)? else {
        return None;
    };
    let native = native(body, at)?;
    let owner = if let Some((r, index, field, pos)) = window(body) {
        if pos >= at || r != *base || index != *axis || !uninterrupted(&body[pos..at], axis) {
            return None;
        }
        field
    } else {
        // A guarded dialog helper can return without creating anything.
        // Match only the caller that immediately retires a child in the
        // same record. Runtime ownership remains mandatory on both paths.
        if body.contains(&"DialogCreate") {
            return None;
        }
        let mut sites = body[..at]
            .iter()
            .enumerate()
            .filter_map(|(i, f)| helpers.get(f).map(|p| (i, p)));
        let (i, &(r, field)) = sites.next()?;
        if sites.next().is_some() || r != *base || body.get(i + 1) != Some(&"(") {
            return None;
        }
        let args = body.get(i + 2..at)?;
        if !matches!(args, [arg, "," | ")", ..] if arg == axis) {
            if !matches!(args, ["EventPlayer", "(", ")", "," | ")", ..]) {
                return None;
            }
            let mut assignments = body[..at]
                .windows(2)
                .enumerate()
                .filter(|(_, w)| w == &[*axis, "="]);
            let (j, _) = assignments.next()?;
            if j >= i
                || assignments.next().is_some()
                || body.get(j + 2..j + 6)? != ["EventPlayer", "(", ")", ";"]
            {
                return None;
            }
        }
        let next = i + body[i..at].iter().position(|s| *s == ";")? + 1;
        let ["DialogControlDestroy", "(", x, "[", idx, "]", ".", _, ")", ";", tail @ ..] =
            body.get(next..at)?
        else {
            return None;
        };
        if x != base || idx != axis || !uninterrupted(tail, axis) {
            return None;
        }
        field
    };
    Some(Child {
        owner: format!("{base}[i0].{owner}"),
        native,
        variant_only: false,
    })
}

// Reject the entire child family on any other writer, including a helper
// result, mixed native types, differing owner axes or an unindexed alias.
fn project(source: &str, candidates: &BTreeMap<String, String>) -> BTreeMap<String, Child> {
    let Ok(syntax) = Syntax::parse(source) else {
        return BTreeMap::new();
    };
    let ts = &syntax.items;
    let words: Vec<_> = ts.iter().map(|t| t.text).collect();
    let mut funcs = BTreeMap::new();
    let mut helpers = Helpers::new();
    for call in syntax.calls("").filter(|c| {
        c.index > 0
            && matches!(words[c.index - 1], "void" | "bool" | "int")
            && words.get(c.after) == Some(&"{")
    }) {
        let start = call.after + 1;
        let mut depth = 1;
        let mut end = start;
        while depth > 0 && end < words.len() {
            match words[end] {
                "{" => depth += 1,
                "}" => depth -= 1,
                _ => {}
            }
            end += 1;
        }
        let body = &words[start..end];
        funcs.insert(start, body);
        if let Some((r, index, field, _)) = window(body) {
            if matches!(words.get(call.index+2..call.index+4), Some(["int", arg]) if *arg == index)
            {
                helpers.insert(call.name, (r, field));
            }
        }
    }
    let retired = syntax
        .calls("DialogDestroy")
        .filter(|c| c.name == "DialogDestroy" && c.spans.len() == 1)
        .filter_map(|c| destination(ts, c.after - 1))
        .collect::<BTreeSet<_>>();
    let mut found = BTreeMap::<String, Child>::new();
    let mut blocked = BTreeSet::new();
    let mut counts = BTreeMap::<String, usize>::new();
    for (eq, word) in words.iter().enumerate() {
        if *word != "=" {
            continue;
        }
        let Some(family) = destination(ts, eq) else {
            continue;
        };
        let Some(path) = candidates.get(&family) else {
            continue;
        };
        if matches!(
            words.get(eq + 1..eq + 3),
            Some(["c_invalidDialogControlId" | "0", ";"])
        ) {
            continue;
        }
        let observed = (|| {
            if words.get(eq + 1..eq + 5)? != ["DialogControlLastCreated", "(", ")", ";"] {
                return None;
            }
            let (&start, body) = funcs.range(..eq).next_back()?;
            let at = body
                .get(..eq - start)?
                .iter()
                .rposition(|t| matches!(*t, ";" | "{" | "}"))
                .map_or(0, |i| i + 1);
            let edge = view(body, at, &helpers)?;
            if !retired.contains(&declaration(&edge.owner)) {
                return None;
            }
            Some(edge)
        })();
        if let Some(child) = observed {
            *counts.entry(path.clone()).or_default() += 1;
            if found.get(path).is_none_or(|old| *old == child) {
                found.insert(path.clone(), child);
                continue;
            }
        }
        blocked.insert(path.clone());
    }
    found.retain(|p, _| !blocked.contains(p));
    found.retain(|p, c| {
        c.variant_only = counts[p] == 1;
        !c.variant_only || (c.native == "c_triggerControlTypeButton" && !p.ends_with("[i1]"))
    });
    found
}

impl Existing {
    pub(super) fn project_owners(&mut self, m: &Module) {
        let candidates = self
            .handles
            .iter()
            .filter(|(p, kind)| {
                **kind == "Control"
                    && p.split_once("[i0].").is_some_and(|(r, f)| {
                        !r.contains(['.', '[']) && !f.trim_end_matches("[i1]").contains(['.', '['])
                    })
                    && !m
                        .linking
                        .originals
                        .iter()
                        .any(|(_, body)| body.contains(root(p)))
            })
            .map(|(p, _)| (declaration(p), p.clone()))
            .collect::<BTreeMap<_, _>>();
        if candidates.is_empty() || !m.entry.source.contains("DialogDestroy") {
            return;
        }
        let axes = |path: &str| {
            m.inventory
                .domains
                .fields
                .iter()
                .find(|f| f.path == path)
                .map(|f| f.axes.as_slice())
        };
        for (path, child) in project(&m.entry.source, &candidates) {
            let (Some(a), Some(b)) = (axes(&path), axes(&child.owner)) else {
                continue;
            };
            if self.kind(&child.owner) == Some("Dialog")
                && b.len() == 1
                && b[0].0 == "i0"
                && a.starts_with(b)
            {
                self.checked_children.insert(path, child);
            }
        }
    }
    pub(super) fn checked_child(&self, path: &str) -> Option<&Child> {
        self.eligible_child(path).filter(|c| !c.variant_only)
    }
    pub(super) fn eligible_child(&self, path: &str) -> Option<&Child> {
        let edge = self.checked_children.get(path)?;
        if [path, edge.owner.as_str()].iter().any(|p| {
            self.active.contains_key(*p)
                || self.grid.contains_key(*p)
                || self.static_children.contains_key(*p)
                || self.fixed.contains_key(*p)
                || self.builders.contains(*p)
                || !self.handles.contains_key(*p)
        }) {
            return None;
        }
        Some(edge)
    }
}

impl Child {
    pub(super) fn bind(&self, row: &Row, out: &mut Output) -> Result<(), String> {
        let global = if row.field.starts_with("@global@") {
            "@global@"
        } else {
            ""
        };
        let owner = &self.owner;
        let key = binding_key(owner, "Dialog");
        let guard = |phase, fail: &str| {
            let field = &row.field;
            let native = self.native;
            format!("if (!UMSF52_ExistingOwner(k,{field},{global}{owner},\"{key}_\"+IntToString(i0),{native},{phase})) {{ {fail} }} ")
        };
        match row.phase {
            Phase::Save => {
                out.code.insert_str(0, &guard(0, "return;"));
                for (phase, dest) in [(1, &mut out.checks), (2, &mut out.readback)] {
                    dest.extend(row.begin());
                    let mut check = guard(phase, "return false;");
                    if phase == 2 {
                        check.insert_str(
                            0,
                            &format!(
                                "if (!UMSF50_Existing(k,{},true,2)) {{ return false; }} ",
                                row.field
                            ),
                        );
                    }
                    dest.extend(row.finish(&check)?);
                }
                out.report.push(format!(
                    "ExistingOwner52\tControl\t{}\t{owner}\t{}",
                    row.path, self.native
                ));
            }
            Phase::Prepare => out.code.insert_str(0, &guard(2, "return;")),
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_galaxy::transfer::Plan;

    const CHILD: &str = "users[i0].button";
    const OWNER: &str = "users[i0].window";
    const TALK: &str = r#"
void Open(int p,text message) {
    if(users[p].window==c_invalidDialogId){
        DialogCreate(300,600,c_anchorLeft,0,0,true);
        users[p].window=DialogLastCreated();
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),80,30,anchor,0,0,message,message,"");
        users[p].button=DialogControlLastCreated();
    }
}
void Exchange(){
    int seat;
    seat=EventPlayer();
    Open(EventPlayer(),StringToText("now"));
    DialogControlDestroy(users[seat].button);
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),100,55,anchor,0,15,t,t,"");
    users[seat].button=DialogControlLastCreated();
}
void Close(int p){ DialogDestroy(users[p].window); users[p].window=c_invalidDialogId; }
"#;
    fn discover(src: &str, child: &str) -> BTreeMap<String, Child> {
        project(
            src,
            &BTreeMap::from([(declaration(child), child.to_string())]),
        )
    }
    #[test]
    fn replacement_after_guarded_helper_needs_a_consistent_player_and_type() {
        let found = discover(TALK, CHILD);
        assert_eq!(found[CHILD].owner, OWNER);
        assert_eq!(found[CHILD].native, "c_triggerControlTypeButton");
        for (old, new) in [
            ("Open(EventPlayer(),", "Open(OtherPlayer(),"),
            (
                "users[p].window=DialogLastCreated();",
                "users[p].window=DialogLastCreated(); Wait(1,c_timeGame);",
            ),
            (
                "users[p].window=DialogLastCreated();",
                "users[p].window=DialogLastCreated(); BuildOther();",
            ),
            (
                "users[p].window=DialogLastCreated();",
                "users[p].window=DialogLastCreated(); p=q;",
            ),
            ("seat=EventPlayer();", "seat=EventPlayer();seat=p;"),
            ("users[seat].button=Dialog", "users[q].button=Dialog"),
            (
                "DialogControlDestroy(users[seat]",
                "DialogControlDestroy(users[q]",
            ),
            (
                "Button(DialogLastCreated(),100",
                "Image(DialogLastCreated(),100",
            ),
            (
                "users[seat].button=Dialog",
                "Wait(1,c_timeGame); users[seat].button=Dialog",
            ),
            (
                "DialogDestroy(users[p].window)",
                "DialogDestroy(users[p].other)",
            ),
            ("users[p].window=Dialog", "users[q].window=Dialog"),
            (
                "users[seat].button=DialogControlLastCreated()",
                "users[seat].button=EventDialogControl()",
            ),
        ] {
            assert!(discover(&TALK.replace(old, new), CHILD).is_empty(), "{new}");
        }
    }

    #[test]
    fn projected_slots_keep_the_existing_witness_and_remain_partial() {
        let path = "users[i0].choice[i1]";
        let draw = r#"void Build(int p){
            DialogCreate(500,200,anchor,0,0,true);
            users[p].window=DialogLastCreated();
            libNtve_gf_CreateDialogItemButton(DialogLastCreated(),120,35,anchor,0,0,t,t,"");
            libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"MenuOption",PlayerGroupAll());
            users[p].choice[0]=DialogControlLastCreated();
            while(j<3) {
                libNtve_gf_CreateDialogItemButton(DialogLastCreated(),120,35,anchor,0,j,t,t,"");
                DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0);
                users[p].choice[2+j]=DialogControlLastCreated();
                j+=1;
            }
        }
        void Close(int p){DialogDestroy(users[p].window);}"#;
        let mut existing = Existing {
            handles: BTreeMap::from([(path.into(), "Control"), (OWNER.into(), "Dialog")]),
            checked_children: discover(draw, path),
            ..Default::default()
        };
        assert_eq!(existing.checked_child(path).unwrap().owner, OWNER);
        let mut plan = Plan {
            expanded: true,
            ..Default::default()
        };
        plan.conflicts.insert("users".into());
        let row = |phase| {
            plan.row(
                path,
                "Control",
                vec![("i0".into(), "3".into()), ("i1".into(), "6".into())],
                phase,
            )
            .unwrap()
        };
        let capture = existing.step(&plan, &row(Phase::Save), false).unwrap();
        assert!(capture.code.contains(
            "UMSF52_ExistingOwner(k,@global@users[i0].choice[i1],@global@users[i0].window,"
        ));
        assert!(
            capture.code.find("UMSF50_Existing(").unwrap()
                < capture.code.find("UMSF52_ExistingOwner(").unwrap()
        );
        assert!(capture
            .report
            .iter()
            .any(|r| r == &format!("Partial\tControl\t{path}\tExisting control")));
        assert!(capture
            .checks
            .join("\n")
            .contains("c_triggerControlTypeButton,1)"));
        assert!(capture
            .readback
            .join("\n")
            .contains("c_triggerControlTypeButton,2)"));
        let prepare = existing.step(&plan, &row(Phase::Prepare), false).unwrap();
        assert!(
            prepare.code.find("UMSF52_ExistingOwner(").unwrap()
                < prepare.code.find("UMSX_Control").unwrap()
        );
        assert!(!prepare.code.contains("Destroy"));
        Syntax::parse(GUARD).unwrap();
        existing.handles.remove(OWNER);
        assert!(existing.checked_child(path).is_none());
    }
}
