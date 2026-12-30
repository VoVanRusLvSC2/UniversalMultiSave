//! One detached MapInit worker publishes an entire table without yielding.
//! A declaration can also occur in unused editor helpers. Discard such a
//! helper only if every occurrence of its name is a void prototype or body.
use super::{offset, rows, Index, Names, Value};
use crate::coverage::handlers::native::projected::PlayerRows;
use std::collections::BTreeSet;

const LABEL: &str = "libNtve_gf_CreateDialogItemLabel";
impl Index<'_> {
    fn unused_table_writer(&self, func: &Value) -> bool {
        let Some(name) = func[2].as_str() else {
            return false;
        };
        let quoted = format!("\"{name}\"");
        self.functions.iter().filter(|r| r[2] == name).count() == 1
            && self.terms.iter().enumerate().all(|(i, t)| {
                t.text != quoted
                    && (t.text != name
                        || i > 0 && self.at(i - 1) == "void" && self.at(i + 1) == "(")
            })
    }

    fn table_worker(
        &self,
        callback: &str,
        triggers: &Value,
        workers: &[(u32, String, u32)],
    ) -> Option<u32> {
        let mut fixed = rows(triggers, "fixed").filter(|r| r[1] == callback);
        let handle = fixed.next()?[0].as_str()?;
        let approval = format!(
            "Supported\ttrigger\t{handle}\tSingle startup binding {callback}, no subscriptions."
        );
        if fixed.next().is_some()
            || !rows(triggers, "report")
                .any(|r| r.as_str().is_some_and(|s| s.starts_with(&approval)))
        {
            return None;
        }
        let mut launch = None;
        let mut registered = None;
        let quote = format!("\"{callback}\"");
        for (i, t) in self.terms.iter().enumerate() {
            if t.text == callback && (i == 0 || self.at(i - 1) != "bool") {
                return None;
            }
            if t.text != handle {
                continue;
            }
            if i > 0 && self.at(i - 1) == "trigger" && self.at(i + 1) == ";" {
                continue;
            }
            if self
                .eat(i, &format!("{handle}=TriggerCreate({quote});"))
                .is_some()
            {
                if registered
                    .replace(self.ancestry(i, &Names::new())?)
                    .is_some()
                {
                    return None;
                }
            } else {
                let call = i.checked_sub(2)?;
                self.eat(
                    call,
                    &format!("TriggerExecute({handle},true,false);return true;}}"),
                )?;
                if launch.replace(call).is_some() {
                    return None;
                }
            }
        }
        if self.terms.iter().filter(|t| t.text == quote).count() != 1 {
            return None;
        }
        let call = launch?;
        let f = self.containing(call)?;
        let name = f[2].as_str()?;
        let start = self.position(offset(&f[0])?)?;
        let run = self.at(start + 6);
        let wait = self.eat(start + 8, &format!("{{if(!{run}){{return true;}}"))?;
        if self.statement_end(wait, "Wait", 2)? != call
            || self.at(wait + 2).parse::<f64>().ok()? <= 0.0
            || self.span_text(wait + 3, call)? != ",c_timeGame);"
        {
            return None;
        }
        let imports = Names::new();
        self.init_handler(name, &imports)?;
        if registered? >= self.startup_event(name, false, &imports)? {
            return None;
        }
        let trigger = *self.init.get(name)?;
        let mut selected = workers.iter().filter(|r| r.1 == trigger);
        let (id, _, steps) = selected.next()?;
        (*id > 0 && *steps == 1 && selected.next().is_none()).then_some(*id)
    }

    pub(in super::super) fn player_rows(
        &self,
        owner: &str,
        triggers: &Value,
        workers: &[(u32, String, u32)],
    ) -> Option<PlayerRows> {
        if owner.contains(['.', '['])
            || ["all", "unknownRetirement", "opaqueRetirement"]
                .iter()
                .any(|key| self.widgets[*key] != false)
            || self
                .functions
                .iter()
                .any(|f| f[2] == "Wait" || f[2] == "TriggerExecute")
        {
            return None;
        }
        let mut writer = None;
        let mut dead = BTreeSet::new();
        for &eq in self.writes.get(owner)? {
            if self.at(eq + 1) == "c_invalidDialogId" {
                continue;
            }
            let f = self.containing(eq)?;
            if self.unused_table_writer(f) {
                dead.insert(offset(&f[0])?);
                continue;
            }
            if writer.replace((eq, f)).is_some() {
                return None;
            }
        }
        let (eq, f) = writer?;
        let worker = self.table_worker(f[2].as_str()?, triggers, workers)?;
        let start = offset(&f[0])?;
        let stop = offset(&f[1])?;
        let from = self.position(start)?;
        let limit = self.terms.partition_point(|t| t.start < stop);
        let mut i = from + 9;
        let mut locals = BTreeSet::new();
        while matches!(self.at(i), "int" | "playergroup") && self.at(i + 2) == ";" {
            if !locals.insert(self.at(i + 1)) {
                return None;
            }
            i += 3;
        }
        i = self.eat(i, &format!("if(!{}){{return true;}}", self.at(from + 6)))?;
        let (_, seat, body) = self.active_loop(i)?;
        let inc = self.eat(
            body,
            &format!("if((PlayerStatus({seat})==c_playerStatusActive)){{"),
        )?;
        let count = self.at(inc);
        i = self.eat(inc, &format!("{count}+=1;}}}}"))?;
        let maker = i;
        i = self.statement_end(i, "DialogCreate", 6)?;
        if i + 1 != eq {
            return None;
        }
        i = self.eat(i, &format!("{owner}=DialogLastCreated();"))?;
        let row = self.at(i);
        if !locals.contains(row) || self.at(i + 2).parse::<i32>().is_err() {
            return None;
        }
        i = self.eat(i, &format!("{row}={};", self.at(i + 2)))?;
        let mut titles = 0;
        while self.at(i) == LABEL {
            i = self.table_label(i, owner)?;
            titles += 1;
        }
        let group = self.at(i);
        i = self.eat(i, &format!("{group}=PlayerGroupAll();"))?;
        let axis = self.at(i);
        if group == axis || axis == row || !locals.contains(group) || !locals.contains(axis) {
            return None;
        }
        i=self.eat(i,&format!("{axis}=-1;while(true){{{axis}=PlayerGroupNextPlayer({group},{axis});if({axis}<0){{break;}}if((PlayerStatus({axis})==c_playerStatusActive)){{"))?;
        // An unnamed label leads each row, then one or more named columns.
        i = self.table_label(i, owner)?;
        let mut columns = vec![];
        let mut updates = BTreeSet::new();
        let mut width = None;
        while self.at(i) == LABEL {
            i = self.table_label(i, owner)?;
            let child = self.at(i);
            let path = format!("{child}[i0]");
            if columns.contains(&path) {
                return None;
            }
            let (n, updated) = self.column_uses(child, i, &dead)?;
            if updated {
                updates.insert(path.clone());
            }
            if width.replace(n).is_some_and(|old| old != n) {
                return None;
            }
            columns.push(path);
            i = self.eat(i, &format!("{child}[{axis}]=DialogControlLastCreated();"))?;
        }
        if self.at(i + 3).parse::<usize>().ok()? == 0 {
            return None;
        }
        i = self.eat(i, &format!("{row}+={};}}}}", self.at(i + 3)))?;
        let end = i;
        // An unrelated scratch window may follow. Its cursor cannot be
        // used to attach further children to the published window.
        let scratch_window =
            self.at(i + 1) == "=" && self.at(i + 2) == row && self.at(i + 3) == ";";
        if scratch_window {
            let scratch = self.at(i);
            i = self.statement_end(i + 4, "DialogCreate", 6)?;
            i = self.eat(
                i,
                &format!("DialogSetImageVisible({owner},false);{count}=0;{scratch}=0;"),
            )?;
        }
        if self.eat(i, "return true;}")? != limit || titles == 0 || columns.is_empty() {
            return None;
        }
        for (name, expected) in [
            ("DialogCreate", 1 + usize::from(scratch_window)),
            ("DialogLastCreated", 1),
            ("DialogControlLastCreated", columns.len()),
            (LABEL, titles + 1 + columns.len()),
        ] {
            if self
                .calls
                .range(start..stop)
                .filter(|(_, call)| call[3] == name)
                .count()
                != expected
            {
                return None;
            }
        }
        for (_, call) in self.calls.range(start..stop) {
            let name = call[3].as_str()?;
            if !matches!(
                name,
                LABEL
                    | "DialogCreate"
                    | "DialogLastCreated"
                    | "DialogControlLastCreated"
                    | "PlayerGroupActive"
                    | "PlayerGroupAll"
                    | "PlayerGroupNextPlayer"
                    | "PlayerStatus"
                    | "PlayerName"
                    | "PlayerGetColorIndex"
                    | "libNtve_gf_ConvertPlayerColorToColor"
                    | "StringExternal"
                    | "Color"
                    | "IntToText"
                    | "DialogSetImageVisible"
            ) || self.functions.iter().any(|r| r[2] == name)
            {
                return None;
            }
        }
        let mut initialized = false;
        for (j, _) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == owner)
        {
            if j < 2 {
                return None;
            }
            if self.at(j - 1) == "int" && self.at(j + 1) == ";" && self.containing(j).is_none() {
                continue;
            }
            let function = self.containing(j)?;
            if dead.contains(&offset(&function[0])?) || j + 1 == eq {
                continue;
            }
            if self.span_text(j + 1, j + 4)? == "=c_invalidDialogId;"
                && function[2] == "InitGlobals"
                && !initialized
            {
                self.sentinel(j, &Names::new())?;
                initialized = true;
                continue;
            }
            if self.at(j - 1) != "(" || self.at(j + 1) != "," {
                return None;
            }
            let action = self.at(j - 2);
            if !(matches!(action, "DialogSetImageVisible" | "DialogSetVisible")
                || action == LABEL && function == f)
                || self.functions.iter().any(|r| r[2] == action)
            {
                return None;
            }
        }
        if !initialized {
            return None;
        }
        let signature = self.terms[maker..end]
            .iter()
            .map(|t| t.text.to_owned())
            .collect();
        Some(PlayerRows {
            owner: owner.into(),
            worker,
            width: width?,
            titles,
            axis: axis.into(),
            columns,
            updates,
            signature,
            markers: vec![],
        })
    }

    fn table_label(&self, i: usize, owner: &str) -> Option<usize> {
        if self.at(i + 2) != owner || self.at(i + 3) != "," {
            return None;
        }
        self.statement_end(i, LABEL, 10)
    }

    fn column_uses(
        &self,
        field: &str,
        assignment: usize,
        dead: &BTreeSet<usize>,
    ) -> Option<(usize, bool)> {
        let mut updated = false;
        let mut width = None;
        let mut init = None;
        for (i, _) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == field)
        {
            if i == assignment {
                continue;
            }
            if i < 4 || self.at(i - 1) == "." {
                return None;
            }
            if self.at(i + 1) == ";" && self.containing(i).is_none() {
                let size = self.at(i - 2).parse::<usize>().ok()?;
                if !(2..=30).contains(&size)
                    || self.eat(i - 4, &format!("int[{size}]{field};")).is_none()
                    || width.replace(size).is_some()
                {
                    return None;
                }
                continue;
            }
            let f = self.containing(i)?;
            if dead.contains(&offset(&f[0])?) {
                continue;
            }
            if self.at(i + 1) != "[" {
                return None;
            }
            let close = (i + 2..self.terms.len()).find(|&j| self.at(j) == "]")?;
            if f[2] == "InitGlobals" {
                let index = self.at(i + 2);
                let from = (self.position(offset(&f[0])?)?..i).rfind(|&j| self.at(j) == "for")?;
                self.eat(from,&format!("for({index}=0;{index}<={};{index}+=1){{{field}[{index}]=c_invalidDialogControlId;}}",width?-1))?;
                if init.replace(self.sentinel(i, &Names::new())?).is_some() {
                    return None;
                }
            } else if self.at(i - 2) != "libNtve_gf_SetDialogItemText"
                || self.at(i - 1) != "("
                || self.at(close + 1) != ","
                || !self.stock_action(self.at(i - 2), &Names::new())
                || self.calls.get(&self.terms[i - 2].start)?[4] != 3
            {
                return None;
            } else {
                updated = true;
            }
        }
        Some((init.and(width)?, updated))
    }
}
