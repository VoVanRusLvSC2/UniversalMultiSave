//! Only extract the contiguous construction block. The trigger may have
//! unrelated effects both before and after the roster, and must never be run
//! a second time to reconstruct it.
use super::super::super::super::roster::Roster;
use super::{offset, Index, Names};
use ums_galaxy::Kind;

const GRID: &str = "libCamp_gf_CreateDialogItemInGrid";

impl Index<'_> {
    fn roster_calls(&self, begin: usize, end: usize, imports: &Names) -> Option<()> {
        for (_, c) in self
            .calls
            .range(self.terms[begin].start..self.terms[end].start)
        {
            let name = c[3].as_str()?;
            if self.functions.iter().any(|f| f[2] == name)
                || imports.contains(name)
                || self.suspended.contains(name)
            {
                return None;
            }
        }
        Some(())
    }

    // Only wildcard clicks compare the published control IDs. No listener
    // may capture a particular row and survive the destruction of its owner.
    fn roster_reads(&self, id: &str, is_button: bool, imports: &Names) -> Option<()> {
        let mut declared = false;
        for (i, _) in self.terms.iter().enumerate().filter(|(_, t)| t.text == id) {
            let mut end = i + 1;
            let prev = self.at(i.checked_sub(1)?);
            if self.at(end) == ";" && !declared && self.containing(i).is_none() {
                if prev != "int" && !(is_button && prev == "]") {
                    return None;
                }
                declared = true;
                continue;
            }
            if is_button {
                if self.at(end) != "["
                    || self.at(end + 2) != "]"
                    || !matches!(self.terms.get(end + 1)?.kind, Kind::Number | Kind::Name)
                {
                    return None;
                }
                end += 3;
            }
            if self.at(end) == "=" {
                continue;
            }
            if is_button && prev == "==" && self.at(end) == ")" {
                if i >= 4 && self.eat(i - 4, "EventDialogControl()==") == Some(i) {
                    continue;
                }
                let alias = self.at(i.checked_sub(2)?);
                let body = self.containing(i)?;
                let start = self.position(offset(&body[0])?)?;
                let writes = self.terms[start..i]
                    .iter()
                    .enumerate()
                    .filter(|(j, a)| a.text == alias && self.at(start + j + 1) == "=")
                    .map(|(j, _)| start + j)
                    .collect::<Vec<_>>();
                let [assignment] = writes.as_slice() else {
                    return None;
                };
                self.eat(*assignment, &format!("{alias}=EventDialogControl();"))?;
                continue;
            }
            let at = i.checked_sub(2)?;
            let method = self.at(at);
            let accepted = if is_button {
                matches!(
                    method,
                    "DialogControlSetVisible"
                        | "UMSX_DialogControlSetVisible"
                        | "DialogControlSetEnabled"
                        | "UMSX_DialogControlSetEnabled"
                )
            } else {
                matches!(method, "DialogSetVisible" | "DialogIsVisible")
            };
            if !accepted
                || prev != "("
                || self.at(end) != ","
                || imports.contains(method)
                || self.functions.iter().any(|f| f[2] == method)
                || self.calls.get(&self.terms[at].start)?[3] != method
            {
                return None;
            }
        }
        declared.then_some(())
    }

    pub(in crate::coverage::handlers::native::existing::fixed) fn roster(
        &self,
        owner: &str,
        imports: &Names,
    ) -> Option<Roster> {
        if owner.contains(['[', '.']) || imports.contains(owner) {
            return None;
        }
        let writes = self.writes.get(owner)?;
        let &[init, publication] = writes.as_slice() else {
            return None;
        };
        if self.at(init + 1) != "c_invalidDialogId" || self.containing(init)?[2] != "InitGlobals" {
            return None;
        }
        self.eat(publication, "=DialogLastCreated();")?;
        let body = self.containing(publication)?;
        let handler = body[2].as_str()?;
        self.init_handler(handler, imports)?;
        let start = self.position(offset(&body[0])?)?;
        let stop = self
            .terms
            .partition_point(|t| t.start < offset(&body[1]).unwrap_or_default());
        let open = (start..publication)
            .rev()
            .find(|&j| self.at(j) == "DialogCreate")?;
        if !matches!(self.at(open.checked_sub(1)?), ";" | "{" | "}") {
            return None;
        }
        let next = self.statement_end(open, "DialogCreate", 6)?;
        let arguments = self.terms.get(open + 2..next - 2)?;
        if !arguments.iter().all(|t| {
            t.kind == Kind::Number
                || t.text.starts_with("c_anchor")
                || matches!(t.text, "," | "-" | "true" | "false")
        }) {
            return None;
        }
        let claim = publication - 1;
        let mut image = String::new();
        if next != claim {
            let after = self.statement_end(next, "DialogSetImageVisible", 2)?;
            if after != claim
                || !(self.eat(next, "DialogSetImageVisible(DialogLastCreated(),true);")
                    == Some(claim)
                    || self.eat(next, "DialogSetImageVisible(DialogLastCreated(),false);")
                        == Some(claim))
            {
                return None;
            }
            image = self.span_text(next, after)?;
        }
        let (axis, first) = self.grid_axis(start, publication + 9, stop)?;
        if axis.low == 0 || axis.high > 15 {
            return None;
        }
        let counter = axis.name;
        let next = self.statement_end(first, GRID, 8)?;
        let front = self.eat(
            first,
            &format!("{GRID}(DialogLastCreated(),c_triggerControlTypeButton,"),
        )?;
        let anchor = self.at(front);
        if !anchor.starts_with("c_anchor") || self.at(front + 1) != "," {
            return None;
        }
        let mut at = front + 2;
        let mut increment = None;
        let mut init_local = String::new();
        let mut step = String::new();
        for _ in 0..4 {
            if self.at(at) == "-" {
                at += 1;
            }
            let token = self.terms.get(at)?;
            if token.kind == Kind::Name {
                let v = token.text;
                if v == counter || increment.is_some() || imports.contains(v) {
                    return None;
                }
                let mut refs = (start..first).filter(|&j| self.at(j) == v);
                let decl = refs.next()?;
                let set = refs.next()?;
                if refs.next().is_some()
                    || self.at(decl - 1) != "fixed"
                    || self.at(decl + 1) != ";"
                    || self.at(set - 1) != ";"
                    || (decl..set).any(|p| {
                        matches!(
                            self.at(p),
                            "if" | "switch" | "while" | "for" | "do" | "{" | "}"
                        )
                    })
                    || self.at(set + 1) != "="
                    || self.terms.get(set + 2)?.kind != Kind::Number
                    || self.at(set + 3) != ";"
                {
                    return None;
                }
                init_local = format!("fixed {v}={};", self.at(set + 2));
                increment = Some(v);
            } else if token.kind != Kind::Number {
                return None;
            }
            at = self.eat(at + 1, ",")?;
        }
        let label = self.span_text(at, next - 2)?;
        if label!=format!("PlayerName({counter})") &&
           label!=format!("TextWithColor(PlayerName({counter}),libNtve_gf_ConvertPlayerColorToColor(PlayerGetColorIndex({counter},false)))") {return None;}
        let create = self.span_text(first, next)?;
        let mut next = next;
        let mut style = String::new();
        loop {
            let name = self.at(next);
            let setter = name.strip_prefix("UMSX_").unwrap_or(name);
            if !matches!(
                setter,
                "libNtve_gf_SetDialogItemImage"
                    | "libNtve_gf_SetDialogItemImage2"
                    | "libNtve_gf_SetDialogItemImageType"
            ) {
                break;
            }
            let end = self.statement_end(next, name, 3)?;
            let value = self.eat(next, &format!("{name}(DialogControlLastCreated(),"))?;
            if !self.at(value).starts_with('"') && !self.at(value).starts_with("c_triggerImageType")
            {
                return None;
            }
            if self.eat(value + 1, ",PlayerGroupAll());") != Some(end) {
                return None;
            }
            if !name.starts_with("UMSX_") {
                style += "UMSX_";
            }
            style += &self.span_text(next, end)?;
            next = end;
        }
        let button = self.at(next);
        if imports.contains(button) || button == owner {
            return None;
        }
        let assignment = format!("{button}[{counter}]=DialogControlLastCreated();");
        at = self.eat(next, &assignment)?;
        let family = format!("{button}[]");
        let &[zero, write] = self.writes.get(&family)?.as_slice() else {
            return None;
        };
        if write != next + 4
            || self.containing(zero)?[2] != "InitGlobals"
            || self.at(zero + 1) != "c_invalidDialogControlId"
        {
            return None;
        }
        let j = self.at(zero - 2);
        let width = (0..zero).rev().find(|&n| self.at(n) == "for")?;
        let limit = self.at(width + 8).parse::<usize>().ok()?;
        if limit < axis.high || limit >= 64 {
            return None;
        }
        self.eat(
            width,
            &format!("for({j}=0;{j}<={limit};{j}+=1){{{button}[{j}]=c_invalidDialogControlId;}}"),
        )?;
        if let Some(v) = increment {
            let value = self.eat(at, &format!("{v}+="))?;
            if self.terms.get(value)?.kind != Kind::Number {
                return None;
            }
            step = format!("{v}+={};", self.at(value));
            at = self.eat(at, &step)?;
        }
        // Per-seat enabled flags are captured and replayed. Never replay a
        // player predicate or grant this exception to a different setter.
        if self.at(at) == "if" {
            let value = self.eat(at, &format!("if((PlayerHandle({counter})=="))?;
            if !self.at(value).starts_with('"') {
                return None;
            }
            let setter = self.eat(value + 1, ")){")?;
            let method = self.at(setter);
            if !matches!(
                method,
                "DialogControlSetEnabled" | "UMSX_DialogControlSetEnabled"
            ) {
                return None;
            }
            at = self.eat(
                setter,
                &format!("{method}(DialogControlLastCreated(),PlayerGroupAll(),false);}}"),
            )?;
        }
        if self.at(at) != "}"
            || at + 1 >= stop
            || !(self.at(at + 1) == "DialogCreate" || self.eat(at + 1, "return true;}").is_some())
        {
            return None;
        }
        self.roster_calls(open, at + 1, imports)?;
        self.roster_reads(owner, false, imports)?;
        self.roster_reads(button, true, imports)?;
        Some(Roster {
            owner: owner.into(),
            button: button.into(),
            width: limit + 1,
            low: axis.low,
            high: axis.high,
            dialog: self.span_text(open, self.statement_end(open, "DialogCreate", 6)?)?,
            image,
            init_local,
            counter: counter.into(),
            create,
            style,
            step,
            assignment,
            label,
            handler: handler.into(),
        })
    }
}
