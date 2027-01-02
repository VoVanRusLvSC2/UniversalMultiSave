//! A scalar image at the end of a startup factory has an immutable parent.
//! Reuse that image, preserving draw order and the native mouse target.
use super::super::StaticChild;
use super::{rows, Index, Names, Window};
use std::collections::BTreeMap;

const CREATE: &str = "libNtve_gf_CreateDialogItemImage";
const MOUSE: &str = "libNtve_gf_SetDialogItemAcceptMouse";
const FADE: &str = "DialogControlFadeTransparency";

impl Index<'_> {
    pub(in super::super) fn startup_image(
        &self,
        path: &str,
        fixed: &BTreeMap<String, Window>,
        imports: &Names,
    ) -> Option<StaticChild> {
        if path.contains(['.', '['])
            || imports.contains(path)
            || ["invalidWrites", "unsafeScalar", "destroyed"]
                .iter()
                .any(|k| rows(self.widgets, k).any(|p| p == path))
            || ["widgetRetirements", "unprovenGetters"]
                .iter()
                .any(|k| rows(self.widgets, k).any(|r| r[0] == path))
        {
            return None;
        }
        let mut records = rows(self.widgets, "controlEffects").filter(|r| r[0] == path);
        let rec = records.next()?;
        if records.next().is_some()
            || rec[1].as_array()?.as_slice() != [CREATE]
            || rec[2].as_array()?.iter().any(|v| v != FADE && v != MOUSE)
            || !rec[3].as_array()?.is_empty()
            || !rec[4].as_array()?.is_empty()
            || rec[5].as_array()?.as_slice() != [MOUSE]
        {
            return None;
        }
        let owners = || rows(self.widgets, "widgetOwners");
        let mut children = owners().filter(|r| r[0] == path);
        let r = children.next()?;
        let cursor = r[2].as_str()?;
        let origin = cursor.strip_prefix('#')?.parse::<usize>().ok()?;
        let mut parents = owners().filter(|r| r[1] == "Dialog" && r[2] == cursor);
        let parent = parents.next()?[0].as_str()?;
        let root = fixed.get(parent)?;
        let create = self.position(origin)?;
        if r[1] != "Control"
            || children.next().is_some()
            || parents.next().is_some()
            || root.anchored()
            || parent.contains(['.', '['])
            || root.slots.len() != 1
            || *root.slots.get(&vec![])? != self.terms[create].line
        {
            return None;
        }
        let width = self.at(create + 2).parse::<u32>().ok()?;
        let height = self.at(create + 4).parse::<u32>().ok()?;
        if width == 0 || height == 0 || self.at(create + 3) != "," || self.at(create + 5) != "," {
            return None;
        }
        let mut i = self.statement_end(create, "DialogCreate", 6)?;
        i = self.eat(i, &format!("{parent}=DialogLastCreated();"))?;
        if self.at(i) == "DialogSetImageVisible" {
            i = self.eat(i, "DialogSetImageVisible(DialogLastCreated(),false);")?;
        }
        self.eat(i + 1, "(DialogLastCreated(),")?;
        i = self.statement_end(i, CREATE, 12)?;
        i = self.eat(
            i,
            &format!("{MOUSE}(DialogControlLastCreated(),false,PlayerGroupAll());"),
        )?;
        let end = self.eat(i, &format!("{path}=DialogControlLastCreated();"))?;
        let [init, binding] = self.writes.get(path)?.as_slice() else {
            return None;
        };
        if *binding != i + 1
            || self.containing(*init)?[2] != "InitGlobals"
            || self.at(end) != "}"
            || self.containing(i)? != self.containing(create)?
        {
            return None;
        }
        self.eat(*init, "=c_invalidDialogControlId;")?;
        let native = |op: &str| !imports.contains(op) && !self.functions.iter().any(|f| f[2] == op);
        for (_, call) in self.calls.range(origin..self.terms[end].start) {
            let op = call[3].as_str()?;
            if !native(op)
                || !matches!(
                    op,
                    "DialogCreate"
                        | "DialogLastCreated"
                        | "DialogSetImageVisible"
                        | CREATE
                        | MOUSE
                        | "DialogControlLastCreated"
                        | "PlayerGroupAll"
                        | "StringToText"
                        | "StringExternal"
                        | "Color"
                        | "ColorWithAlpha"
                )
            {
                return None;
            }
        }
        // Every other mention must be a journalled fade on this handle.
        let mut declarations = 0;
        for (n, _) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == path)
        {
            if n == i || n + 1 == *init {
                continue;
            }
            if n > 0
                && self.at(n - 1) == "int"
                && self.at(n + 1) == ";"
                && self.containing(n).is_none()
            {
                declarations += 1;
                continue;
            }
            let start = n.checked_sub(2)?;
            self.eat(start, &format!("{FADE}({path},"))?;
            self.statement_end(start, FADE, 4)?;
            if !native(FADE) || self.containing(n).is_none() {
                return None;
            }
        }
        (declarations == 1).then(|| StaticChild {
            parent: parent.to_owned(),
            kind: "c_triggerControlTypeImage",
            width,
            height,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use ums_galaxy::calls::Syntax;

    const CODE: &str = r#"int modal;
int shade;
void InitGlobals(){shade=c_invalidDialogControlId;}
void Make(){
    DialogCreate(90,60,c_anchorLeft,-3,0,true);
    modal=DialogLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),90,60,c_anchorCenter,0,0,StringToText(""),"blank.dds",c_triggerImageTypeNormal,false,Color(1,1,1),c_triggerBlendModeNormal);
    libNtve_gf_SetDialogItemAcceptMouse(DialogControlLastCreated(),false,PlayerGroupAll());
    shade=DialogControlLastCreated();
}
void Show(){DialogControlFadeTransparency(shade,PlayerGroupAll(),1.0,100.0);}"#;

    fn proof(s: &str, imports: Names) -> Option<StaticChild> {
        let syntax = Syntax::parse(s).unwrap();
        let mut functions: Vec<Value> = Vec::new();
        let mut calls = vec![];
        for c in syntax.calls("") {
            if c.index > 0 && syntax.items[c.index - 1].text == "void" {
                if let Some(f) = functions.last_mut() {
                    f[1] = json!(c.start);
                }
                functions.push(json!([c.start, s.len(), c.name]));
            } else {
                calls.push(json!([
                    c.start,
                    c.end,
                    functions.len() - 1,
                    c.name,
                    c.spans.len()
                ]));
            }
        }
        let parent = format!("#{}", s.find("DialogCreate(")?);
        let tree = json!({"errors":[],"calls":calls,"functions":functions,
           "widgets":{"widgetOwners":[["shade","Control",parent],["modal","Dialog",parent]],
           "controlEffects":[["shade",[CREATE],[MOUSE,FADE],[],[],[MOUSE]]]}});
        let init = json!([]);
        let facts = Index::new(s, &tree, &init)?;
        let line = facts.terms[facts.position(s.find("DialogCreate(")?)?].line;
        let window = Window {
            anchor: None,
            slots: BTreeMap::from([(vec![], line)]),
        };
        facts.startup_image(
            "shade",
            &BTreeMap::from([("modal".into(), window)]),
            &imports,
        )
    }

    #[test]
    fn retained_image_requires_a_direct_parent_and_closed_cursor() {
        let slot = proof(CODE, Names::new()).unwrap();
        assert_eq!(
            (slot.width, slot.height, slot.parent.as_str()),
            (90, 60, "modal")
        );
        for name in [MOUSE, FADE, CREATE, "PlayerGroupAll", "shade"] {
            assert!(proof(CODE, Names::from([name.into()])).is_none());
        }
        for (old, new) in [
            ("modal=Dialog", "wrong=Dialog"),
            ("shade=Dialog", "Wait(0.1,c_timeGame);shade=Dialog"),
            ("false,PlayerGroupAll()", "false,PlayerGroupSingle(2)"),
            ("Color(1", "Other(1"),
            ("DialogControlFadeTransparency", "Other"),
            (
                "shade=Dialog",
                "Opaque(DialogControlLastCreated());shade=Dialog",
            ),
            ("void Show(){", "void Show(){Other(shade);"),
            (
                "void Show(){",
                "void Show(){shade=c_invalidDialogControlId;",
            ),
        ] {
            assert_ne!(CODE, CODE.replace(old, new));
            assert!(
                proof(&CODE.replace(old, new), Names::new()).is_none(),
                "{new}"
            );
        }
    }
}
