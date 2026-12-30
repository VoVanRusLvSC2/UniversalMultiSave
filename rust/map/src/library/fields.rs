//! Match Recovery declarations, GUI semantics and lifetime proofs before
//! allowing an external field into the bank. Emit declaration indices to
//! preserve original type bodies, array expressions and dependency order.
use super::{
    folded,
    widgets::{ByName, Names},
    Members, Records, Types,
};
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Row = (String, String, usize); // name, storage type, array rank
pub type Hooks = BTreeMap<String, Vec<(bool, String)>>; // indexed, control class

fn aligned(record: &[Row], gui: &Members) -> bool {
    if record.is_empty() || record.len() != gui.len() {
        return false;
    }
    let mut labels = HashSet::new();
    record.iter().zip(gui).all(|((name, _, _), (label, _))| {
        let key = folded(&label.replace(['(', ')'], ""));
        name.strip_prefix("lv_")
            .is_some_and(|field| folded(field) == key)
            && labels.insert(key)
    })
}

pub fn values(record: &[Row], gui: &Members) -> bool {
    aligned(record, gui)
        && record
            .iter()
            .zip(gui)
            .all(|((_, kind, _), (_, semantic))| match semantic.as_deref() {
                Some("preset") => kind == "int",
                Some(
                    ty @ ("int" | "bool" | "text" | "string" | "fixed" | "point" | "playergroup"),
                ) => kind == ty,
                _ => false,
            })
}

pub fn mixed(root: &str, record: &[Row], gui: &Members, layouts: &Hooks) -> Vec<String> {
    if !aligned(record, gui) {
        return vec![];
    }
    let mut fields = Vec::new();
    for ((field, kind, rank), (_, semantic)) in record.iter().zip(gui) {
        if kind != "int" || *rank != 0 || semantic.as_deref() != Some("control") {
            continue;
        }
        let path = format!("{root}.{field}");
        if let Some([(false, ty)]) = layouts.get(&path).map(Vec::as_slice) {
            if matches!(
                ty.as_str(),
                "c_triggerControlTypePanel"
                    | "c_triggerControlTypeLabel"
                    | "c_triggerControlTypeButton"
                    | "c_triggerControlTypeImage"
            ) {
                fields.push(path);
            }
        }
    }
    fields
}

#[derive(Default)]
pub struct Evidence {
    pub library: String,
    pub provider: String,
    pub rows: Vec<Row>,
    pub names: Names,
    pub known: Names,
    pub types: Types,
    pub members: Records,
    pub declarations: ByName,
    pub records: BTreeMap<String, Vec<Row>>,
    pub handlers: Names,
    pub callbacks: ByName,
    pub durable: ByName,
    pub retired: ByName,
    pub hooks: Hooks,
    pub targets: Names,
    pub vision: Names,
    pub private: Names,
    pub blocked_records: Names,
    pub profiles: bool,
    pub project: bool,
    pub header_lines: usize,
    pub clock_sites: BTreeMap<String, Vec<(String, usize)>>,
}

#[derive(Default)]
pub struct Plan {
    pub declarations: Vec<usize>,
    pub known: Names,
    pub reports: Vec<String>,
    pub callbacks: ByName,
    pub widgets: ByName,
    pub layouts: Vec<String>,
    pub projected: Vec<String>,
    pub references: Vec<String>,
    pub clocks: Vec<String>,
    pub vision: Vec<String>,
    pub private: Vec<String>,
}

fn role(gui: &str) -> Option<&'static str> {
    match gui {
        "control" => Some("Control"),
        "dialog" => Some("Dialog"),
        _ => None,
    }
}

enum RecordPlan {
    Widgets(Vec<(String, String)>),
    Layout(Vec<String>),
    Value,
    Project(Vec<String>),
    Skip,
}

/// Project immutable size expressions from the selected provider. Imported
/// mutable globals still need their own type and lifetime evidence.
pub fn constants(
    library: &str,
    source: &str,
) -> Result<Vec<ums_galaxy::inventory::Constant>, String> {
    use ums_galaxy::declarations::{declarations, Detail};
    let mut facts = Evidence {
        library: library.to_owned(),
        ..Default::default()
    };
    let mut rows = Vec::new();
    for declaration in declarations(source)? {
        if let Detail::Constant(tokens) = declaration.detail {
            facts
                .rows
                .push((declaration.name.into(), "const".into(), 0));
            rows.push((
                declaration.name.to_owned(),
                tokens.into_iter().map(String::from).collect(),
            ));
        }
    }
    let indices = facts.plan().declarations;
    let mut selected = indices.into_iter().peekable();
    Ok(rows
        .into_iter()
        .enumerate()
        .filter_map(|(i, row)| selected.next_if_eq(&i).map(|_| row))
        .collect())
}

impl Evidence {
    fn record_plan(
        &self,
        name: &str,
        key: &str,
        kind: &str,
        rank: usize,
        declared: bool,
    ) -> RecordPlan {
        let Some(record) = self.records.get(kind).filter(|r| !r.is_empty()) else {
            return RecordPlan::Skip;
        };
        let gui = self.members.get(key);
        if declared && rank == 0 {
            if let Some(fields) = gui.filter(|g| g.len() == record.len()) {
                let widgets: Option<Vec<_>> = record
                    .iter()
                    .zip(fields)
                    .map(|((field, storage, dims), (label, ty))| {
                        let expected = role(ty.as_deref()?)?;
                        let path = format!("{name}.{field}");
                        (storage == "int"
                            && *dims == 0
                            && field.strip_prefix("lv_") == Some(label.as_str())
                            && self.durable.get(&path).is_some_and(|k| k == expected))
                        .then(|| (path, expected.into()))
                    })
                    .collect();
                if let Some(entries) = widgets {
                    return RecordPlan::Widgets(entries);
                }
            }
            let paths: Option<Vec<_>> = record
                .iter()
                .map(|(field, storage, dims)| {
                    let path = format!("{name}.{field}");
                    (storage == "int" && *dims == 0 && self.hooks.contains_key(&path))
                        .then_some(path)
                })
                .collect();
            if let Some(paths) = paths {
                return RecordPlan::Layout(paths);
            }
        }
        if let Some(gui) = gui {
            if declared && values(record, gui) {
                return RecordPlan::Value;
            }
            if self.project && rank == 0 && !self.blocked_records.contains(name) {
                let projected = mixed(name, record, gui, &self.hooks);
                if !projected.is_empty() {
                    return RecordPlan::Project(projected);
                }
            }
        }
        RecordPlan::Skip
    }

    fn clock(&self, plan: &mut Plan, name: &str) {
        let Some(sites) = self.clock_sites.get(name) else {
            return;
        };
        if sites.is_empty() {
            plan.clocks.push(name.into());
        }
        for (function, line) in sites {
            let (suffix, n) = if *line <= self.header_lines {
                ("_h", *line)
            } else {
                ("", line - self.header_lines)
            };
            plan.reports.push(format!("ExternalClockAccess\t{function}\t{name}\t{}{suffix}.galaxy:{n} native access outside UMS",self.library));
        }
    }

    pub fn plan(&self) -> Plan {
        let mut plan = Plan {
            known: self.known.clone(),
            ..Plan::default()
        };
        let lib = format!(
            "lib{}_",
            self.library.strip_prefix("Lib").unwrap_or(&self.library)
        );
        let prefix = format!("{lib}gv_");
        let provider = &self.provider;
        let structs: HashMap<_, _> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.1 == "struct")
            .map(|(i, r)| (&r.0, i))
            .collect();
        let mut bound = HashSet::new();
        for (i, (name, kind, rank)) in self.rows.iter().enumerate() {
            if plan.known.contains(name) {
                continue;
            }
            if kind == "const" && name.starts_with(&lib) {
                plan.known.insert(name.clone());
                plan.declarations.push(i);
                continue;
            }
            if self.handlers.contains(name) && kind == "trigger" && *rank == 0 {
                plan.known.insert(name.clone());
                if let Some(callback) = self.callbacks.get(name) {
                    plan.declarations.push(i);
                    plan.callbacks.insert(name.clone(), callback.clone());
                    plan.reports.push(format!("ExternalBinding\ttrigger\t{name}\tLive library callback {callback}, enabled state and logical counters. Lifetime reported separately"));
                } else {
                    plan.reports.push(format!(
                        "ExternalSkipped\ttrigger\t{name}\tAmbiguous callback lifetime or alias"
                    ));
                }
                continue;
            }
            let Some(label) = name.strip_prefix(&prefix) else {
                continue;
            };
            plan.known.insert(name.clone());
            let used = self.names.contains(name);
            if !used && !matches!(kind.as_str(), "unit" | "unitgroup") {
                continue;
            }
            let key = folded(label);
            let semantic = self
                .types
                .get(&key)
                .and_then(|v| v.as_deref())
                .unwrap_or("");
            let path = format!("{}{}", name, "[]".repeat(*rank));
            let exact = self.declarations.get(name) == Some(kind);
            let mut reason = None;
            let mut record = false;
            if self.private.contains(name) && kind == "string" && *rank == 0 {
                plan.private.push(name.clone());
            }
            if kind == "revealer"
                && *rank == 1
                && exact
                && semantic == "revealer"
                && self.vision.contains(name)
            {
                plan.vision.push(name.clone());
                reason = Some(format!("{provider} player array and placed region"));
            } else if matches!(
                kind.as_str(),
                "unit" | "unitgroup" | "bool" | "fixed" | "point" | "string"
            ) {
                reason = Some(provider.clone());
            } else if matches!(kind.as_str(), "playergroup" | "datetime")
                || kind == "int" && semantic == "int"
            {
                reason = Some(format!("{provider} verified value"));
            } else if exact {
                match kind.as_str() {
                    "int"
                        if role(semantic)
                            .is_some_and(|ty| self.durable.get(&path).is_some_and(|k| k == ty)) =>
                    {
                        plan.widgets
                            .insert(path.clone(), self.durable[&path].clone());
                        reason = Some(format!("Verified external {semantic} constructor"));
                    }
                    "bank" if self.profiles && semantic == "bank" => {
                        plan.declarations.push(i);
                        plan.reports.push(format!("ExternalBank\t{kind}\t{name}\tVerified reference via BankList.xml. External profile contents remain live"));
                        continue;
                    }
                    _ if self.targets.contains(name) => {
                        plan.references.push(name.clone());
                        reason = Some(format!("{provider} validated references"));
                    }
                    "timer" | "text" | "int" if kind != "int" || semantic == "preset" => {
                        let ty = if semantic.is_empty() {
                            kind.as_str()
                        } else {
                            semantic
                        };
                        reason = Some(format!("{provider} AST {ty}"));
                    }
                    _ if semantic == "struct" => {
                        match self.record_plan(name, &key, kind, *rank, structs.contains_key(kind))
                        {
                            RecordPlan::Widgets(fields) => {
                                plan.widgets.extend(fields);
                                reason = Some("Verified external UI record".into());
                            }
                            RecordPlan::Layout(fields) => {
                                plan.layouts.extend(fields);
                                reason = Some(format!("{provider} direct layout hooks"));
                            }
                            RecordPlan::Value => {
                                reason = Some(format!("{provider} verified record"))
                            }
                            RecordPlan::Project(fields) => {
                                for path in &fields {
                                    plan.reports.push(format!("ExternalBinding\tcontrol\t{path}\t{provider} verified mixed layout member"));
                                }
                                for (member, ty, _) in &self.records[kind] {
                                    let path = format!("{name}.{member}");
                                    if !fields.contains(&path) {
                                        plan.reports.push(format!("ExternalUnboundMember\t{ty}\t{path}\tLive library owns this field"));
                                    }
                                }
                                plan.projected.extend(fields);
                            }
                            RecordPlan::Skip => {}
                        }
                        record = reason.is_some();
                    }
                    _ => {}
                }
            }
            if let Some(reason) = reason {
                if record && bound.insert(kind) {
                    plan.declarations.push(structs[kind]);
                }
                plan.declarations.push(i);
                plan.reports
                    .push(format!("ExternalBinding\t{kind}\t{name}\t{reason}"));
                if kind == "timer" {
                    self.clock(&mut plan, name);
                }
            } else {
                let why = self
                    .retired
                    .get(&path)
                    .map_or("Unverified library state", String::as_str);
                plan.reports
                    .push(format!("ExternalSkipped\t{kind}\t{name}\t{why}"));
            }
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_bounds_use_provider_order_and_respect_local_ownership() {
        use ums_galaxy::inventory::project::{collect, Declarations};
        let constants = constants(
            "LibA",
            "
            const int libA_N=4;
            const int libB_N=12;
            const int libA_N=10;
            const int libA_Count=libA_N+1;
            int libA_gv_value;
        ",
        )
        .unwrap();
        assert_eq!(constants.len(), 2);
        let imported = Declarations {
            constants,
            ..Default::default()
        };
        let plan = collect("", &[], &[], &[], imported, vec![]).unwrap();
        let sizes = plan.storage.external_sizes;
        assert_eq!(sizes["libA_N"], 4);
        assert_eq!(sizes["libA_Count"], 5);
        assert!(!sizes.contains_key("libB_N"));
        let input = Declarations {
            constants: vec![("libA_N".into(), vec!["4".into()])],
            ..Default::default()
        };
        let locals = vec![(
            "const int libA_N=2; int[libA_N] progress;".into(),
            Default::default(),
        )];
        let plan = collect("", &locals, &[], &[], input, vec![]).unwrap();
        assert_eq!(plan.storage.fields[0].2[0].1, "2");
    }

    fn field(name: &str, kind: &str) -> Row {
        (name.to_string(), kind.to_string(), 0)
    }
    #[test]
    fn only_a_proved_constructor_can_promote_an_integer_widget() {
        let name = "libA_gv_Menu";
        let e = Evidence {
            library: "LibA".into(),
            rows: vec![field(name, "int")],
            names: Names::from([name.into()]),
            types: Types::from([("menu".into(), Some("dialog".into()))]),
            declarations: ByName::from([(name.into(), "int".into())]),
            ..Evidence::default()
        };
        assert!(e.plan().declarations.is_empty());
        let mut e = e;
        e.durable.insert(name.into(), "Dialog".into());
        assert_eq!(e.plan().widgets[name], "Dialog");
        e.durable.insert(name.into(), "Control".into());
        assert!(e.plan().widgets.is_empty());
    }
    #[test]
    fn shared_record_is_installed_before_its_first_consumer_once() {
        let mut e = Evidence {
            library: "LibA".into(),
            rows: vec![field("T", "struct")],
            ..Evidence::default()
        };
        e.records.insert("T".into(), vec![field("lv_Rank", "int")]);
        for key in ["a", "b"] {
            let name = format!("libA_gv_{key}");
            e.rows.push(field(&name, "T"));
            e.names.insert(name.clone());
            e.types.insert(key.into(), Some("struct".into()));
            e.members
                .insert(key.into(), vec![("Rank".into(), Some("preset".into()))]);
            e.declarations.insert(name.clone(), "T".into());
        }
        assert_eq!(e.plan().declarations, [0, 1, 2]);
        e.members.remove("a");
        assert_eq!(e.plan().declarations, [0, 2]);
    }
    #[test]
    fn mixed_record_never_exports_an_edit_box_or_an_aliased_value() {
        let name = "libA_gv_Views";
        let mut e = Evidence {
            library: "LibA".into(),
            rows: vec![field("T", "struct"), field(name, "T")],
            project: true,
            names: Names::from([name.into()]),
            types: Types::from([("views".into(), Some("struct".into()))]),
            declarations: ByName::from([(name.into(), "T".into())]),
            ..Evidence::default()
        };
        for k in ["Panel", "EditBox"] {
            e.records
                .entry("T".into())
                .or_default()
                .push(field(&format!("lv_{k}"), "int"));
            e.members
                .entry("views".into())
                .or_default()
                .push((k.into(), Some("control".into())));
            if k == "Panel" {
                e.hooks.insert(
                    format!("{name}.lv_{k}"),
                    vec![(false, format!("c_triggerControlType{k}"))],
                );
            }
        }
        assert_eq!(e.plan().projected, [format!("{name}.lv_Panel")]);
        assert!(e.plan().declarations.is_empty());
        e.blocked_records.insert(name.into());
        assert!(e.plan().projected.is_empty());
    }
}
