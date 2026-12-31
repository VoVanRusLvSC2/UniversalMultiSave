//! A record can publish several windows in succession. A grid built by the
//! last initializer belongs to the final window even if an earlier button
//! still lives under the displaced one. Prove the loop domains and join each
//! native creation to the immediately following registration.
use super::super::super::{GridCell, Window};
use super::{declaration, offset, rows, BTreeMap, Index, Names};

mod roster;

const PANEL: &str = "c_triggerControlTypePanel";
const LIST: &str = "c_triggerControlTypeListBox";

struct Axis<'a> {
    name: &'a str,
    low: usize,
    high: usize,
}

fn setter(method: &str) -> bool {
    matches!(
        method,
        "DialogControlSetPosition"
            | "DialogControlSetSize"
            | "DialogControlSetVisible"
            | "libNtve_gf_SetDialogItemImage"
            | "libNtve_gf_SetDialogItemImageType"
            | "libNtve_gf_SetDialogItemText"
            | "libNtve_gf_SetDialogItemColor"
    )
}

impl Index<'_> {
    fn grid_axis(&self, begin: usize, at: usize, boundary: usize) -> Option<(Axis<'_>, usize)> {
        let start = at.checked_sub(4)?;
        let name = self.at(start);
        let low = self.at(start + 2).parse::<usize>().ok()?;
        let step = self.at(at + 5);
        let limit = self.at(at + 11);
        let constant = |id: &str| {
            let mut defs = (begin..start).filter(|&j| {
                self.at(j) == id && j >= 2 && self.at(j - 1) == "int" && self.at(j - 2) == "const"
            });
            let j = defs.next()?;
            if defs.next().is_some() || self.at(j + 1) != "=" || self.at(j + 3) != ";" {
                return None;
            }
            self.at(j + 2).parse::<usize>().ok()
        };
        let high = constant(limit)?;
        let body = (at..boundary).find(|&j| self.at(j) == "{")? + 1;
        let header=format!("{name}={low};for(;(({step}>=0&&{name}<={limit})||({step}<0&&{name}>={limit}));{name}+={step}){{");
        let counters = (begin..start)
            .filter(|&j| self.at(j) == name && self.at(j - 1) == "int" && self.at(j + 1) == ";");
        if low > high
            || high >= i32::MAX as usize
            || constant(step)? != 1
            || counters.count() != 1
            || self.span_text(start, body)? != header
        {
            return None;
        }
        // A loop counter may only be read as a subscript in the body.
        Some((Axis { name, low, high }, body))
    }

    // The full declared rectangle must be initialized, including all
    // holes. Join the sentinel loop extents to the schedule before binding.
    fn grid_capacity(&self, family: &str, rank: usize) -> Option<Vec<usize>> {
        let eq = *self
            .writes
            .get(family)?
            .iter()
            .find(|&&j| self.at(j + 1) == "c_invalidDialogControlId")?;
        let mut start = eq.checked_sub(3 + 3 * rank)?;
        let mut capacity = vec![];
        let mut names = std::collections::BTreeSet::new();
        let mut field = family.to_owned();
        for n in 0..rank {
            let axis = self.at(eq - 3 * n - 2);
            if !names.insert(axis) {
                return None;
            }
            let head = (0..start).rev().find(|&j| self.at(j) == "for")?;
            let hi = self.at(head + 8).parse::<usize>().ok()?;
            if hi >= i32::MAX as usize
                || self.span_text(head, start)? != format!("for({axis}=0;{axis}<={hi};{axis}+=1){{")
                || self.at(eq + 3 + n) != "}"
            {
                return None;
            }
            start = head;
            capacity.push(hi + 1);
        }
        capacity.reverse();
        for n in (0..rank).rev() {
            field = field.replacen("[]", &format!("[{}]", self.at(eq - 3 * n - 2)), 1);
        }
        if self.span_text(eq - 3 - 3 * rank, eq)? != field {
            return None;
        }
        Some(capacity)
    }

    fn grid_uses(&self, family: &str, kind: &str, imports: &Names) -> Option<()> {
        let (root, member) = family.split_once('.')?;
        let leaf = member.trim_end_matches("[]");
        let rank = member.matches("[]").count();
        let mut size = false;
        for (i, _) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == root)
        {
            if self.at(i + 1) != "." || self.at(i + 2) != leaf {
                continue;
            }
            let mut end = i + 3;
            for _ in 0..rank {
                if self.at(end) != "[" {
                    return None;
                }
                let mut depth = 1usize;
                end += 1;
                while depth > 0 {
                    match self.terms.get(end)?.text {
                        "[" => depth += 1,
                        "]" => depth -= 1,
                        _ => {}
                    }
                    end += 1;
                }
            }
            if self.at(end) == "=" {
                if !self.writes.get(family)?.contains(&end) {
                    return None;
                }
                continue;
            }
            let method = self.at(i.checked_sub(2)?);
            if self.at(i - 1) != "("
                || self.at(end) != ","
                || !self.stock_action(method, imports)
                || !(setter(method) || kind == PANEL && method == "DialogControlCreateInPanel")
            {
                return None;
            }
            size |= method == "DialogControlSetSize";
        }
        (kind != PANEL || size).then_some(())
    }

    fn grid_constructor(
        &self,
        i: usize,
        parent: &str,
        axes: &[Axis<'_>],
        cells: &BTreeMap<String, GridCell>,
        registration: &[usize],
        imports: &Names,
    ) -> Option<(usize, String, GridCell)> {
        let (root, _) = parent.split_once('.')?;
        let word = self.at(i);
        let call = self.calls.get(&self.terms.get(i)?.start)?;
        if call[4] != 2 || axes.is_empty() || !matches!(self.at(i - 1), ";" | "{" | "}") {
            return None;
        }
        let after = self
            .terms
            .partition_point(|t| t.start < offset(&call[1]).unwrap_or(0));
        let kind = match self.at(after.checked_sub(2)?) {
            PANEL => PANEL,
            LIST => LIST,
            "c_triggerControlTypeLabel" => super::LABEL,
            "c_triggerControlTypeImage" => "c_triggerControlTypeImage",
            _ => return None,
        };
        let nested = word == "DialogControlCreateInPanel";
        let owner = if nested {
            if kind == PANEL
                || axes.len() != 2
                || !rows(self.widgets, "constructors")
                    .any(|r| offset(&r[0]) == Some(self.terms[i].start) && r[1] == word)
            {
                return None;
            }
            format!("{root}.{}[]", self.at(i + 4))
        } else {
            parent.to_owned()
        };
        let actual = owner.replace("[]", &format!("[{}]", axes.first()?.name));
        if self.span_text(i, after + 1)? != format!("{word}({actual},{kind});") {
            return None;
        }
        let eq = (after + 1..self.terms.len()).find(|&j| self.at(j) == "=")?;
        let getter = self.terms.get(eq + 1)?.start;
        let row = rows(self.widgets, "assignmentAxes").find(|r| offset(&r[2]) == Some(getter))?;
        let family = row[0].as_str()?;
        let mut field = family.to_owned();
        let mut path = field.clone();
        let mut bounds = vec![];
        let mut outer = None;
        for (n, item) in row[1].as_array()?.iter().enumerate() {
            let axis = axes.iter().find(|a| item == a.name)?;
            if item == axes[0].name {
                outer = Some(format!("i{n}"));
            }
            bounds.push((axis.low, axis.high));
            field = field.replacen("[]", &format!("[{}]", axis.name), 1);
            path = path.replacen("[]", &format!("[i{n}]"), 1);
        }
        if !(bounds.len() == axes.len() || (kind == LIST && bounds.len() == 1 && outer.is_none()))
            || bounds.is_empty()
            || (bounds.len() == 2 && row[1][0] == row[1][1])
            || (kind == PANEL && axes.len() != 1)
            || self.span_text(after + 1, eq + 5)? != format!("{field}=DialogControlLastCreated();")
            || family != format!("{root}.{}{}", self.at(after + 3), "[]".repeat(bounds.len()))
            || !rows(self.widgets, "widgetOwners")
                .any(|r| r[0] == family && r[1] == "Control" && r[2] == owner)
            || self.calls.get(&getter)?[3] != "DialogControlLastCreated"
            || declaration(&path) != family
        {
            return None;
        }
        // Recovery marks panel handoffs as escaped. Discharge
        // that ambiguity only for a registered, adjacent native
        // constructor after closing every use of the member.
        let (init, sites) = self.assignment_sites(family, "c_invalidDialogControlId", imports)?;
        if init.as_slice() >= registration
            || sites != [getter]
            || (!nested && rows(self.widgets, "escaped").any(|v| v == family))
        {
            return None;
        }
        self.grid_uses(family, kind, imports)?;
        let panel = if nested {
            let key = owner.replace("[]", "[i0]");
            let panel: &GridCell = cells.get(&key)?;
            if panel.kind != PANEL || panel.bounds != [(axes[0].low, axes[0].high)] {
                return None;
            }
            // With the outer index omitted only the last
            // iteration's handle survives in each list slot.
            owner.replace(
                "[]",
                &format!("[{}]", outer.unwrap_or_else(|| axes[0].high.to_string())),
            )
        } else {
            "0".to_owned()
        };

        if kind == PANEL {
            let visible = eq + 5;
            let end = offset(&self.calls.get(&self.terms.get(visible)?.start)?[1])?;
            let visible_end = self.terms.partition_point(|t| t.start < end);
            if !matches!(self.at(visible_end.checked_sub(2)?), "true" | "false")
                || self.span_text(visible, visible_end + 1)?
                    != format!(
                        "DialogControlSetVisible({field},PlayerGroupAll(),{});",
                        self.at(visible_end - 2)
                    )
                || self.span_text(visible_end + 1, visible_end + 10)?
                    != format!("DialogControlSetSize({field},")
            {
                return None;
            }
        }
        let construction =
            format!("UMSX_{word}({actual},{kind});{field}=DialogControlLastCreated();");
        Some((
            getter,
            path,
            GridCell {
                parent: parent.into(),
                kind,
                capacity: self.grid_capacity(family, bounds.len())?,
                bounds,
                panel,
                construction,
            },
        ))
    }

    pub(in super::super::super) fn startup_grid(
        &self,
        parent: &str,
        imports: &Names,
    ) -> Option<(Window, BTreeMap<String, GridCell>)> {
        if parent.contains('[') || rows(self.widgets, "unboundChildren").any(|r| r[0] == parent) {
            return None;
        }
        let parents = self.immutable_parents(parent, imports)?;
        // Both the record and the window may be read only through the
        // checked first-argument positions, including in later callbacks.
        self.closed_reads(parent, None, imports)?;
        let (last, _) = parents.last_key_value()?;
        let origin = *last.last()?;
        let function = self.containing(self.position(origin)?)?;
        let end = offset(&function[1])?;
        let begin = self.position(offset(&function[0])?)?;
        let stop = self.terms.partition_point(|t| t.start < end);
        let mut closures = std::collections::BTreeSet::new();
        for order in parents.keys() {
            let pos = *order.last()?;
            let ctor = self.calls.get(&pos)?;
            let head = self.position(offset(&self.functions.get(offset(&ctor[2])?)?[0])?)?;
            let tail = offset(&self.functions.get(offset(&ctor[2])?)?[1])?;
            let end_call = self
                .terms
                .partition_point(|t| t.start < offset(&ctor[1]).unwrap_or(0));
            let getter = self.terms.get(end_call + 5)?.start;
            if head == 0
                || self.at(head - 1) != "bool"
                || [1, 2, 4, 5, 7, 8].map(|i| self.at(head + i))
                    != ["(", "bool", ",", "bool", ")", "{"]
                || !rows(self.widgets, "widgetOwners")
                    .any(|r| r[0] == parent && r[1] == "Dialog" && r[2] == format!("#{pos}"))
                || !rows(self.widgets, "assignmentAxes")
                    .any(|r| r[0] == parent && r[1].is_null() && offset(&r[2]) == Some(getter))
                || !self.stock_action("DialogCreate", imports)
                || !closures.insert(offset(&ctor[2])?)
            {
                return None;
            }

            for (&p, c) in self.calls.range(getter + 1..tail) {
                if c[3] == "DialogCreate" {
                    return None;
                }
                if c[3] == "DialogLastCreated" {
                    let i = self.position(p)?;
                    if !matches!(
                        self.at(i - 2),
                        "DialogSetVisible" | "DialogSetImageVisible" | "DialogSetImage"
                    ) || self.at(i - 1) != "("
                        || self.at(i + 3) != ","
                        || !self.stock_action(self.at(i - 2), imports)
                    {
                        return None;
                    }
                }
            }
        }
        let mut cells = BTreeMap::new();
        let mut axes: Vec<Axis> = Vec::new();
        let mut i = self
            .terms
            .partition_point(|t| t.start < offset(&self.calls[&origin][1]).unwrap_or(0))
            + 9;
        let mut finished = false;
        let mut getters = std::collections::BTreeSet::new();
        while i < stop {
            let word = self.at(i);
            match word {
                "for" if axes.len() < 2 && !finished => {
                    let (axis, body) = self.grid_axis(begin, i, stop)?;
                    if axes.iter().any(|a| a.name == axis.name) {
                        return None;
                    }
                    axes.push(axis);
                    i = body;
                    continue;
                }
                "}" if !axes.is_empty() => {
                    axes.pop();
                    finished = axes.is_empty();
                }
                "return" if finished && self.span_text(i, i + 4)? == "returntrue;}" => break,
                "{" | "if" | "switch" | "return" | "break" | "continue" | "while" | "do"
                | "for" | "?" | "&&" | "||" => return None,
                _ => {}
            }
            if axes
                .iter()
                .any(|a| word == a.name && !(self.at(i - 1) == "[" && self.at(i + 1) == "]"))
            {
                return None;
            }
            if let Some(call) = self.calls.get(&self.terms[i].start) {
                if !self.stock_action(word, imports) || call[3] != word {
                    return None;
                }
                match word {
                    "DialogControlCreate" | "DialogControlCreateInPanel" => {
                        let (getter, path, cell) = self.grid_constructor(
                            i,
                            parent,
                            &axes,
                            &cells,
                            &last[..last.len() - 1],
                            imports,
                        )?;
                        if !getters.insert(getter) || cells.insert(path, cell).is_some() {
                            return None;
                        }
                    }
                    "DialogControlLastCreated"
                        if getters.contains(&self.terms[i].start)
                            || (setter(self.at(i - 2))
                                && self.at(i - 1) == "("
                                && self.at(i + 3) == ",") => {}
                    "PlayerGroupAll" | "DialogSetImage" => {}
                    "TriggerExecute"
                        if finished && self.detached_action(self.terms[i].start, call) => {}
                    _ if setter(word) => {}
                    _ => return None,
                }
            }
            i += 1;
        }
        if !finished || cells.is_empty() {
            return None;
        }
        Some((
            Window {
                slots: BTreeMap::from([(vec![], self.terms[self.position(origin)?].line)]),
                anchor: None,
            },
            cells,
        ))
    }
}
