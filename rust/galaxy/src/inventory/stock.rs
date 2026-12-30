//! Match immutable XML layouts and relative children to their unique, proven
//! startup callback. A hole in a roster is expected to stay empty on reload.
pub mod report;
use super::{domains::root, policy::Field, scope::conflicts};
use crate::{
    keys::binding_key,
    transfer::{Names, Routes},
};
use std::collections::{BTreeMap, HashMap, HashSet};

pub mod layouts;

pub type Rule = (Vec<String>, String, String);
pub type Cells = Vec<(usize, String)>;

#[derive(PartialEq, Eq)]
pub struct Roster {
    pub name: String,
    pub width: usize,
    pub sized: bool,
    pub chain: Vec<String>,
}
#[derive(PartialEq, Eq)]
pub struct Child {
    pub name: String,
    pub panel: String,
    pub kind: String,
    pub base: String,
    pub offset: usize,
    pub range: Option<(usize, usize)>,
    pub writes: usize,
    pub chain: Vec<String>,
}
pub struct Slots {
    pub width: usize,
    pub kind: String,
    pub sized: bool,
    pub cells: Cells,
}
pub struct Part {
    pub path: String,
    pub panel: String,
    pub kind: String,
    pub slots: String,
    pub offset: usize,
    pub width: usize,
    pub low: usize,
    pub high: usize,
}
pub struct Change<T> {
    pub row: usize,
    pub message: String,
    pub note: String,
    pub value: T,
}
pub struct Startup {
    limits: HashMap<String, usize>,
    triggers: Routes,
    shared: Names,
    imports: Names,
    report: Vec<String>,
}

fn unique(mut indexes: impl Iterator<Item = usize>) -> Option<usize> {
    let i = indexes.next()?;
    indexes.next().is_none().then_some(i)
}

fn xml_path(layout: &str) -> bool {
    layout
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .is_some_and(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_/$.:@ -".contains(&c))
        })
}

// Group before validating. A second constructor with an unprovable owner
// must invalidate the first one too, independent of AST traversal order.
fn unambiguous<T: Eq>(facts: Vec<T>, key: impl Fn(&T) -> &str) -> impl Iterator<Item = T> {
    let mut first = HashMap::<&str, usize>::new();
    let mut keep = vec![false; facts.len()];
    for (i, fact) in facts.iter().enumerate() {
        let index = *first.entry(key(fact)).or_insert(i);
        if index == i {
            keep[i] = true;
        } else if facts[index] != *fact {
            keep[index] = false;
        }
    }
    facts
        .into_iter()
        .zip(keep)
        .filter_map(|(fact, valid)| valid.then_some(fact))
}

impl Startup {
    pub fn arrays(
        &self,
        facts: Vec<Roster>,
        bindings: &HashMap<String, Vec<Rule>>,
        positioned: &Names,
        excluded: &Names,
    ) -> Vec<Change<(String, Slots)>> {
        unambiguous(facts, |fact| &fact.name)
            .filter_map(|fact| {
                let rules = bindings.get(&format!("{}[i0]", fact.name))?;
                self.roster(fact, rules, positioned, excluded)
            })
            .collect()
    }

    pub fn attachments(
        &self,
        facts: Vec<Child>,
        panels: &Names,
        targets: &HashMap<String, HashSet<usize>>,
    ) -> Vec<Change<Part>> {
        unambiguous(facts, |fact| &fact.name)
            .filter_map(|fact| self.child(fact, panels, targets))
            .collect()
    }

    pub fn new(
        rows: Vec<Field>,
        triggers: Routes,
        shared: Names,
        imports: Names,
        report: Vec<String>,
    ) -> Self {
        let limits = rows
            .into_iter()
            .filter(|row| row.kind == "Control")
            .filter_map(|row| {
                let width = match row.axes.as_slice() {
                    [] => 0,
                    [(axis, size)] if axis == "i0" => size.parse().ok()?,
                    _ => return None,
                };
                Some((row.path, width))
            })
            .collect();
        Self {
            limits,
            triggers,
            shared,
            imports,
            report,
        }
    }

    fn owner(&self, chain: &[String]) -> bool {
        let [callback, handle, ..] = chain else {
            return false;
        };
        if self.triggers.get(handle) != Some(callback)
            || conflicts(chain, &self.shared, &self.imports)
        {
            return false;
        }
        let expected=format!("Supported\ttrigger\t{handle}\tSingle startup binding {callback}, TriggerAddEventMapInit.");
        self.report
            .iter()
            .filter(|r| r.starts_with(&expected))
            .count()
            == 1
    }

    pub fn roster(
        &self,
        candidate: Roster,
        rules: &[Rule],
        positioned: &Names,
        excluded: &Names,
    ) -> Option<Change<(String, Slots)>> {
        let Roster {
            name,
            width,
            sized,
            chain,
        } = candidate;
        let path = format!("{name}[i0]");
        if self.limits.get(&path) != Some(&width)
            || excluded.contains(&path)
            || !positioned.contains(&name)
            || rules.len() < 2
            || !self.owner(&chain)
        {
            return None;
        }
        let (callback, handle) = (&chain[0], &chain[1]);
        if [
            root(&name),
            handle,
            callback,
            "DialogControlHookupStandard",
            "DialogControlLastCreated",
            "DialogControlDestroyAll",
            "DialogDestroyAll",
        ]
        .iter()
        .any(|id| self.shared.contains(*id))
        {
            return None;
        }
        let kind = &rules[0].1;
        if !matches!(
            kind.as_str(),
            "c_triggerControlTypePanel" | "c_triggerControlTypeButton"
        ) {
            return None;
        }
        let mut cells = BTreeMap::new();
        let mut paths = HashSet::new();
        for (axes, ty, layout) in rules {
            let [axis] = axes.as_slice() else {
                return None;
            };
            let index = axis.parse::<usize>().ok()?;
            if !axis.bytes().all(|b| b.is_ascii_digit())
                || index >= width
                || ty != kind
                || !xml_path(layout)
                || cells.insert(index, layout.clone()).is_some()
                || !paths.insert(layout.to_ascii_lowercase())
            {
                return None;
            }
        }
        let count = cells.len();
        let prefix = format!("Partial\tControl\t{path}\tStock layout with {count} binding rules.");
        let row = unique(
            self.report
                .iter()
                .enumerate()
                .filter_map(|(i, r)| r.starts_with(&prefix).then_some(i)),
        )?;
        let message=format!("Supported\tControl\t{path}\tStartup layout array. {count} bindings, {} vacant slots. XML paths, types and authored geometry checked. Engine template internals excluded.",width-count);
        let note = format!(
            "LayoutSlots50\tControl\t{path}\t{width}\t{kind}\t{}\t{callback}\t{handle}",
            u8::from(sized)
        );
        Some(Change {
            row,
            message,
            note,
            value: (
                path,
                Slots {
                    width,
                    kind: kind.clone(),
                    sized,
                    cells: cells.into_iter().collect(),
                },
            ),
        })
    }

    pub fn child(
        &self,
        candidate: Child,
        panels: &Names,
        cells: &HashMap<String, HashSet<usize>>,
    ) -> Option<Change<Part>> {
        let Child {
            name,
            panel,
            kind,
            base,
            offset,
            range,
            writes,
            chain,
        } = candidate;
        if !panels.contains(&panel)
            || writes == 0
            || !self.owner(&chain)
            || !matches!(
                kind.as_str(),
                "c_triggerControlTypeImage" | "c_triggerControlTypeLabel"
            )
            || [&name, &panel, &base]
                .iter()
                .any(|id| self.shared.contains(root(id)))
        {
            return None;
        }
        let slots = format!("{base}[i0]");
        let targets = cells.get(&slots)?;
        let path = if range.is_some() {
            format!("{name}[i0]")
        } else {
            name
        };
        let width = *self.limits.get(&path)?;
        let (low, high) = range.unwrap_or((0, 1));
        if (range.is_some() && (low >= high || high > width || width > 512))
            || (range.is_none() && width != 0)
            || !(low.checked_add(offset)?..high.checked_add(offset)?).all(|n| targets.contains(&n))
        {
            return None;
        }
        let expected = format!("Partial\tControl\t{path}\tExisting control");
        let row = unique(
            self.report
                .iter()
                .enumerate()
                .filter_map(|(i, r)| (r == &expected).then_some(i)),
        )?;
        let message=format!("Supported\tControl\t{path}\tStartup panel child. Immutable publication, relative slot, seat state and journal checked. Localized text by presence.");
        let note=format!("StockPart50\tControl\t{path}\t{panel}\t{kind}\t{slots}\t{offset}\t{width}\t{low}\t{high}");
        Some(Change {
            row,
            message,
            note,
            value: Part {
                path,
                panel,
                kind,
                slots,
                offset,
                width,
                low,
                high,
            },
        })
    }
}

fn key(field: &str) -> String {
    binding_key(field, "Control")
}

impl Slots {
    pub fn symbol(field: &str) -> String {
        format!("UMSF50_Layout{}", key(field))
    }

    pub fn render(&self, field: &str) -> String {
        let method = if self.sized {
            "UMSF50_SizedControl"
        } else {
            "UMSF49_StockState"
        };
        let branches = self
            .cells
            .iter()
            .map(|(i, path)| {
                format!(
                    "    if (slot=={i}) {{ return {method}(key,id,{path},phase,{}); }}",
                    self.kind
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        galaxy!("LayoutSlots50")
            .replace("\r\n", "\n")
            .replace("@symbol", &Self::symbol(field))
            .replace("    // @branches", &branches)
    }

    pub fn guard(&self, field: &str, phase: usize) -> String {
        let target = if phase == 2 { field } else { "0" };
        format!("    i0=0; while (i0<{}) {{ if (!{}(\"{}_\"+IntToString(i0),{target},i0,{phase})) {{ return false; }} i0+=1; }}",
            self.width,Self::symbol(field),key(field))
    }
}

impl Part {
    // Preflight must never dereference a live ID. A vacant child must not even
    // evaluate its relative target, which can fall past the end of the array.
    pub fn guard(&self, before: bool) -> String {
        let mut id = format!("\"{}\"", key(&self.path));
        let index = if self.width > 0 {
            id.push_str("+\"_\"+IntToString(i0)");
            format!("i0+{}", self.offset)
        } else {
            self.offset.to_string()
        };
        let child = if before { "0" } else { &self.path };
        let panel = if before { "0" } else { &self.panel };
        let prefix = format!(
            "UMSF50_StockPart({id},{child},{},\"{}\",{panel},",
            self.kind,
            key(&self.panel)
        );
        let target = if before {
            "0".into()
        } else {
            self.slots.replace("[i0]", &format!("[{index}]"))
        };
        let check = format!(
            "if (!{prefix}\"{}_\"+IntToString({index}),{target},{before})) {{ return false; }}",
            key(&self.slots)
        );
        if self.width == 0 {
            return format!("    {check}");
        }
        let empty = format!("if (!{prefix}\"\",0,{before})) {{ return false; }}");
        format!("    i0=0; while (i0<{}) {{ if (i0>={} && i0<{}) {{ {check} }} else {{ {empty} }} i0+=1; }}",self.width,self.low,self.high)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Startup {
        Startup::new(
            vec![
                Field {
                    path: "buttons[i0]".into(),
                    kind: "Control".into(),
                    axes: vec![("i0".into(), "4".into())],
                },
                Field {
                    path: "icon".into(),
                    kind: "Control".into(),
                    axes: vec![],
                },
            ],
            Routes::from([("ready".into(), "Create".into())]),
            Names::new(),
            Names::new(),
            vec![
                "Supported\ttrigger\tready\tSingle startup binding Create, TriggerAddEventMapInit."
                    .into(),
                "Partial\tControl\tbuttons[i0]\tStock layout with 2 binding rules.".into(),
                "Partial\tControl\ticon\tExisting control".into(),
            ],
        )
    }

    fn chain() -> Vec<String> {
        ["Create", "ready", "InitMap"].map(String::from).to_vec()
    }

    #[test]
    fn accept_distinct_layouts_only() {
        let mut startup = plan();
        let roster = || Roster {
            name: "buttons".into(),
            width: 4,
            sized: true,
            chain: chain(),
        };
        let names = Names::from(["buttons".into()]);
        let rule = |i: &str, path: &str| {
            (
                vec![i.to_owned()],
                "c_triggerControlTypeButton".into(),
                format!("\"{path}\""),
            )
        };
        let rules = [rule("2", "UI/B"), rule("0", "UI/A")];
        let bindings = HashMap::from([("buttons[i0]".into(), rules.to_vec())]);
        let mismatched = Roster {
            sized: false,
            ..roster()
        };
        assert!(startup
            .arrays(
                vec![roster(), mismatched, roster()],
                &bindings,
                &names,
                &Names::new()
            )
            .is_empty());
        assert_eq!(
            startup
                .arrays(vec![roster(), roster()], &bindings, &names, &Names::new())
                .len(),
            1
        );
        let change = startup
            .roster(roster(), &rules, &names, &Names::new())
            .unwrap();
        assert_eq!(change.value.1.cells[0].0, 0);
        for bad in [
            rule("1", "ui/b"),
            rule("2", "UI/C"),
            rule("4", "UI/C"),
            rule("1", "UI\\C"),
        ] {
            assert!(startup
                .roster(roster(), &[rules[0].clone(), bad], &names, &Names::new())
                .is_none());
        }
        startup.report.push(startup.report[0].clone());
        assert!(startup
            .roster(roster(), &rules, &names, &Names::new())
            .is_none());
    }

    #[test]
    fn missing_anchor_and_offset_overflow_are_not_proof() {
        let startup = plan();
        let child = |offset| Child {
            name: "icon".into(),
            panel: "host".into(),
            kind: "c_triggerControlTypeImage".into(),
            base: "buttons".into(),
            offset,
            range: None,
            writes: 1,
            chain: chain(),
        };
        let panels = Names::from(["host".into()]);
        let cells = HashMap::from([("buttons[i0]".into(), HashSet::from([2]))]);
        assert!(startup.child(child(0), &panels, &cells).is_none());
        assert!(startup.child(child(usize::MAX), &panels, &cells).is_none());
        for facts in [vec![child(0), child(2)], vec![child(2), child(0)]] {
            assert!(startup.attachments(facts, &panels, &cells).is_empty());
        }
        assert_eq!(
            startup
                .attachments(vec![child(2), child(2)], &panels, &cells)
                .len(),
            1
        );
        let part = startup.child(child(2), &panels, &cells).unwrap().value;
        assert!(part.guard(false).contains("buttons[2]"));
        assert!(!part.guard(true).contains("buttons[2]"));
    }
}
