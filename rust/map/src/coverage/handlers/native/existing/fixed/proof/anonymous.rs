//! Recover a permanent parent directly from an anonymous DialogCreate site.
//! The native parent remains authoritative. Never replay a MapInit handler.
use super::super::StaticChild;
use super::{offset, rows, Index, Names, Value};

impl Index<'_> {
    // A restart may call the initializer again, provided a monotone boolean
    // excludes the entire constructor. No other invocation may bypass it.
    fn restart(&self, flag: &str, handler: &str, imports: &Names) -> Option<usize> {
        let trigger = *self.init.get(handler)?;
        let [eq] = self.writes.get(flag)?.as_slice() else {
            return None;
        };
        if imports.contains(flag) || self.eat(*eq, "=true;").is_none() {
            return None;
        }
        let mut decl = 0;
        for (i, _) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == flag)
        {
            if i == 0 {
                return None;
            }
            if self.at(i - 1) == "bool" && self.at(i + 1) == ";" && self.containing(i).is_none() {
                decl += 1;
            } else if i + 1 != *eq
                && (self.at(i - 1) != "("
                    || self.at(i + 1) != "=="
                    || !matches!(self.at(i + 2), "true" | "false")
                    || self.at(i + 3) != ")")
            {
                return None;
            }
        }
        let mut runs =
            self.terms.iter().enumerate().filter(|(i, t)| {
                t.text == trigger && *i >= 2 && self.at(i - 2) == "TriggerExecute"
            });
        let (run, _) = runs.next()?;
        if decl != 1
            || runs.next().is_some()
            || run <= *eq
            || self
                .eat(run - 2, &format!("TriggerExecute({trigger},true,false);"))
                .is_none()
            || self.terms[*eq..run].iter().any(|t| {
                matches!(
                    t.text,
                    "{" | "}"
                        | "return"
                        | "if"
                        | "while"
                        | "for"
                        | "switch"
                        | "case"
                        | "?"
                        | "Wait"
                )
            })
        {
            return None;
        }
        Some(run)
    }

    fn once_before_wait(&self, create: usize, imports: &Names, triggers: &Value) -> Option<()> {
        let f = self.containing(create)?;
        let handler = f[2].as_str()?;
        let first = self.position(offset(&f[0])?)?;
        let run = self.at(first + 6);
        let guard = (first..create).find(|i| self.at(*i) == "if")?;
        let start = self.eat(guard, &format!("if(!{run}){{return true;}}"))?;
        let mut open = vec![];
        for i in start..create {
            match self.at(i) {
                "{" => open.push(i),
                "}" => {
                    open.pop()?;
                }
                "return" | "while" | "for" | "do" | "switch" | "break" | "continue" => return None,
                _ => {}
            }
        }
        let retired = match open.as_slice() {
            [] => None,
            [brace] => {
                let at = brace.checked_sub(8)?;
                let flag = self.at(at + 3);
                if self.eat(at, &format!("if(({flag}==false)){{"))? != brace + 1 {
                    return None;
                }
                Some(self.restart(flag, handler, imports)?)
            }
            _ => return None,
        };
        self.init_except(handler, imports, retired)?;
        for (&pos, c) in self.calls.range(offset(&f[0])?..self.terms[create].start) {
            let op = c[3].as_str()?;
            if op == "TriggerExecute" {
                let i = self.position(pos)?;
                let id = self.at(i + 2);
                self.eat(i, &format!("TriggerExecute({id},true,true);"))?;
                let mut entries = rows(triggers, "fixed").filter(|r| r[0] == id);
                let name = entries.next()?[1].as_str()?;
                if entries.next().is_some()
                    || self.suspended.contains(name)
                    || imports.contains(id)
                    || self.functions.iter().filter(|f| f[2] == name).count() != 1
                {
                    return None;
                }
            } else if self.suspended.contains(op) {
                return None;
            }
        }
        Some(())
    }

    pub(in super::super) fn anonymous_button(
        &self,
        path: &str,
        imports: &Names,
        triggers: &Value,
    ) -> Option<StaticChild> {
        if path.contains(['.', '[']) || imports.contains(path) {
            return None;
        }
        let mut owners =
            rows(self.widgets, "widgetOwners").filter(|r| r[0] == path && r[1] == "Control");
        let parent = owners.next()?[2].as_str()?;
        let origin = parent.strip_prefix('#')?.parse::<usize>().ok()?;
        if owners.next().is_some()
            || rows(self.widgets, "widgetRetirements").any(|r| r[0] == path || r[0] == parent)
            || ["invalidWrites", "unsafeScalar", "destroyed"]
                .iter()
                .any(|key| rows(self.widgets, key).any(|p| p == path))
        {
            return None;
        }
        let create = self.position(origin)?;
        let width = self.at(create + 2).parse::<u32>().ok()?;
        let height = self.at(create + 4).parse::<u32>().ok()?;
        if width == 0 || height == 0 || !matches!(self.at(create.checked_sub(1)?), ";" | "{" | "}")
        {
            return None;
        }
        let mut i = self.statement_end(create, "DialogCreate", 6)?;
        self.once_before_wait(create, imports, triggers)?;
        // No cursor escaping through a helper or a second window. The
        // anonymous decoration is created in the same order on every load.
        let mut label = false;
        loop {
            let (arity, receiver) = match self.at(i) {
                "DialogSetImageVisible" if !label => (2, "DialogLastCreated"),
                "DialogSetVisible" if !label => (3, "DialogLastCreated"),
                "libNtve_gf_CreateDialogItemLabel" if !label => {
                    label = true;
                    (10, "DialogLastCreated")
                }
                "libNtve_gf_SetDialogItemStyle"
                | "libNtve_gf_SetDialogItemBackgroundVisible"
                | "DialogControlSetEnabled"
                    if label =>
                {
                    (3, "DialogControlLastCreated")
                }
                "libNtve_gf_CreateDialogItemButton" => break,
                _ => return None,
            };
            self.eat(i + 1, &format!("({receiver}(),"))?;
            i = self.statement_end(i, self.at(i), arity)?;
        }
        self.eat(i + 1, "(DialogLastCreated(),")?;
        let claim = self.statement_end(i, "libNtve_gf_CreateDialogItemButton", 9)?;
        let end = self.eat(claim, &format!("{path}=DialogControlLastCreated();"))?;
        let context = self.containing(create)?;
        let stop = offset(&context[1])?;
        if self.containing(claim)? != context
            || self.terms[end..]
                .iter()
                .take_while(|t| t.start < stop)
                .any(|t| matches!(t.text, "DialogLastCreated" | "DialogControlLastCreated"))
        {
            return None;
        }
        for (&pos, c) in self.calls.range(origin..self.terms[end - 1].end) {
            let op = c[3].as_str()?;
            if imports.contains(op) || self.functions.iter().any(|f| f[2] == op) {
                return None;
            }
            let n = self.position(pos)?;
            if n == create || self.at(n - 1) == ";" || n == claim + 2 {
                continue;
            }
            if matches!(op, "DialogLastCreated" | "DialogControlLastCreated") {
                if self.at(n - 1) != "(" || n < 2 || self.at(n - 2) == "(" {
                    return None;
                }
            } else if !matches!(
                op,
                "PlayerGroupAll" | "StringToText" | "StringExternal" | "Color" | "ColorWithAlpha"
            ) {
                return None;
            }
        }
        let [init, binding] = self.writes.get(path)?.as_slice() else {
            return None;
        };
        if *binding != claim + 1 || self.containing(*init)?[2] != "InitGlobals" {
            return None;
        }
        self.eat(*init, "=c_invalidDialogControlId;")?;
        let mut declaration = 0;
        let mut clicks = 0;
        for (n, _) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == path)
        {
            if n == claim || n + 1 == *init {
                continue;
            }
            if n > 0
                && self.at(n - 1) == "int"
                && self.at(n + 1) == ";"
                && self.containing(n).is_none()
            {
                declaration += 1;
            } else {
                self.eat(
                    n.checked_sub(5)?,
                    &format!("(EventDialogControl()=={path})"),
                )?;
                let callback = self.containing(n)?[2].as_str()?;
                if imports.contains(callback)
                    || imports.contains("EventDialogControl")
                    || self.functions.iter().any(|f| f[2] == "EventDialogControl")
                {
                    return None;
                }
                self.verified_listener(callback, "c_triggerControlEventTypeClick", triggers, true)?;
                clicks += 1;
            }
        }
        (declaration == 1 && clicks > 0).then(|| StaticChild {
            parent: parent.to_owned(),
            kind: "c_triggerControlTypeButton",
            width,
            height,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use ums_galaxy::calls::Syntax;

    const CODE: &str = r#"
int close;
bool replay;
trigger start;
trigger click;
void InitGlobals(){close=c_invalidDialogControlId;}
bool Begin(bool test,bool act){
    if(!act){return true;}
    if((replay==false)){
        DialogCreate(90,60,c_anchorLeft,-3,0,true);
        DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
        libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),70,20,c_anchorLeft,0,0,StringExternal("Info"),Color(1,1,1),false,2.0);
        DialogControlSetEnabled(DialogControlLastCreated(),PlayerGroupAll(),false);
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),70,20,c_anchorLeft,0,30,StringToText(""),StringExternal("Close"),"");
        close=DialogControlLastCreated();
    }
    Wait(1,c_timeGame);
    return true;
}
bool Click(bool test,bool act){
    if((EventDialogControl()==close)){return true;}
    return false;
}
void Register(){
    start=TriggerCreate("Begin");TriggerAddEventMapInit(start);
    click=TriggerCreate("Click");
    TriggerAddEventDialogControl(click,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
    TriggerAddEventDialogControl(click,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeChecked);
}
void Restart(){replay=true;TriggerExecute(start,true,false);}
"#;
    fn proof(s: &str, imports: Names) -> Option<StaticChild> {
        let syntax = Syntax::parse(s).unwrap();
        let mut functions: Vec<Value> = vec![];
        let mut calls = vec![];
        for c in syntax.calls("") {
            if c.index > 0 && matches!(syntax.items[c.index - 1].text, "bool" | "void") {
                if let Some(f) = functions.last_mut() {
                    f[1] = json!(c.start);
                }
                functions.push(json!([c.start, s.len(), c.name]));
            } else if c.name != "if" {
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
            "widgets":{"widgetOwners":[["close","Control",parent]]}});
        let init = json!([["start", "Begin"]]);
        let triggers = json!({"fixed":[["click","Click"]],"report":[
            "Supported\ttrigger\tclick\tSingle startup binding Click, TriggerAddEventDialogControl, TriggerAddEventDialogControl."]});
        Index::new(s, &tree, &init)?.anonymous_button("close", &imports, &triggers)
    }

    #[test]
    fn anonymous_button_survives_only_guarded_reentry() {
        let slot = proof(CODE, Names::new()).unwrap();
        assert_eq!((slot.width, slot.height), (90, 60));
        for name in [
            "replay",
            "close",
            "DialogCreate",
            "EventDialogControl",
            "start",
        ] {
            assert!(proof(CODE, [name.to_owned()].into()).is_none());
        }
        for bad in [
            CODE.replace("replay=true;", "replay=false;"),
            CODE.replace("replay=true;", "replay=true;replay=false;"),
            CODE.replace("replay=true;", "if(flag){replay=true;}"),
            CODE.replace("replay==false", "replay==true"),
            CODE.replace("DialogCreate(", "Wait(1,c_timeGame);DialogCreate("),
            CODE.replace("DialogCreate(", "if(flag){return false;}DialogCreate("),
            CODE.replace(
                "close=DialogControlLastCreated",
                "Other();close=DialogControlLastCreated",
            ),
            CODE.replace("Wait(1,c_timeGame);", "Escape(DialogLastCreated());"),
            CODE.replace("Wait(1,c_timeGame);", "Escape(DialogControlLastCreated());"),
            CODE.replace("StringExternal(\"Info\")", "Dynamic()"),
            CODE.replace("EventDialogControl()", "Unrelated()"),
            CODE.replace(
                "c_triggerControlEventTypeChecked",
                "c_triggerControlEventTypeMouseEnter",
            ),
            CODE.replace(
                "TriggerExecute(start",
                "TriggerExecute(start,true,false);TriggerExecute(start",
            ),
            CODE.replace("return false;", "Escape(close);return false;"),
        ] {
            assert!(proof(&bad, Names::new()).is_none(), "{bad}");
        }
    }
}
