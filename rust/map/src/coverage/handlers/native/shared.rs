//! One physical UI handle can occupy several player slots. The projected
//! bodies own their scan, key and seat mask, so bypass the normal cell loop.
use super::{strings, Field, Names, Order, Output, Router};
use serde_json::Value;
use std::collections::HashMap;
use ums_galaxy::{
    keys::binding_key,
    transfer::{
        contracts::{Change, Inventory, Row as Verdict},
        registry::layout::declaration,
        shared::{Pass, Shared as Renderer},
        Phase, Row,
    },
};

struct Step {
    kind: &'static str,
    save: String,
    check: String,
    prepare: String,
    restore: String,
    readback: String,
}

#[derive(Default)]
pub(super) struct Shared {
    steps: HashMap<String, Step>,
    factories: Vec<String>,
    attached: Vec<String>,
    hosts: Names,
    retired: Vec<(String, String)>,
    modules: Vec<String>,
    helpers: Vec<String>,
    notes: Vec<String>,
}

fn text(v: &Value) -> Result<String, String> {
    v.as_str()
        .map(str::to_owned)
        .ok_or_else(|| "Invalid shared UI transfer".into())
}

macro_rules! template {
    ($name:literal) => {
        include_str!(concat!(
            "../../../../../../src/ums_scenario/galaxy/",
            $name,
            ".galaxy"
        ))
    };
}

impl Shared {
    pub fn collect(dialogs: &Value) -> Result<Self, String> {
        let mut out = Self {
            notes: strings(&dialogs["shared"])?,
            ..Default::default()
        };
        // The attached-button proof repeats the anchor witnesses emitted by
        // the child and live builders. Keep one copy of those exact records.
        let children = dialogs["report"].as_array();
        let live = dialogs["live"]["report"].as_array();
        out.notes.retain(|line| {
            let origin = if line.starts_with("SplitChild48\t") {
                live
            } else if line.starts_with("BuilderControl49\t") {
                children
            } else {
                None
            };
            !origin.is_some_and(|rows| rows.iter().any(|row| row.as_str() == Some(line.as_str())))
        });
        let mut inventory = Inventory::default();
        let proofs = &mut inventory.shared;
        let mut buttons = vec![];
        for item in dialogs["sharedSteps"]
            .as_array()
            .ok_or("Missing shared UI transfers")?
        {
            let path = text(&item["path"])?;
            let kind = match item["kind"].as_str() {
                Some("Control") => "Control",
                Some("Dialog") => "Dialog",
                _ => return Err(format!("Invalid shared UI kind for {path}")),
            };
            let step = Step {
                kind,
                save: text(&item["save"])?,
                check: text(&item["check"])?,
                prepare: text(&item["prepare"])?,
                restore: text(&item["restore"])?,
                readback: text(&item["readback"])?,
            };
            // A derived window declares its synthetic handle in the factory.
            // Its validator indexes that handle, so the declaration must precede it.
            out.helpers.push(text(&item["constructor"])?);
            let validator = text(&item["validator"])?;
            if !validator.is_empty() {
                proofs.windows.insert(path.clone());
                out.helpers.push(validator);
            }
            if item["host"] == true {
                out.hosts.insert(path.clone());
            }
            if let Some(var) = item["retired"].as_str() {
                if !proofs.windows.contains(&path) {
                    return Err(format!("Missing shared window validation for {path}"));
                }
                proofs.retired.insert(path.clone());
                out.retired.push((path.clone(), var.to_owned()));
            }
            if let Some(list) = item.get("list") {
                let (ty, count): (String, usize) =
                    serde_json::from_value(list.clone()).map_err(|e| e.to_string())?;
                proofs.lists.insert(path.clone());
                out.helpers.push(
                    template!("SharedList50")
                        .replace("@key", &binding_key(&path, "Control"))
                        .replace("@kind", &ty)
                        .replace("@rows", &count.to_string()),
                );
            }
            if item.get("anchor").is_some() {
                buttons.push(path.clone());
            } else {
                out.factories.push(path.clone());
            }
            out.insert(path, step)?;
        }

        let captions = dialogs["captions"]
            .as_object()
            .ok_or("Missing shared caption factories")?;
        let steps: Vec<[String; 5]> =
            serde_json::from_value(dialogs["captionSteps"].clone()).map_err(|e| e.to_string())?;
        if steps.len() != captions.len() {
            return Err("Shared caption and constructor counts differ".into());
        }
        for [path, save, check, prepare, readback] in steps {
            let caption = captions
                .get(&path)
                .ok_or_else(|| format!("Missing caption constructor for {path}"))?;
            out.helpers.push(text(&caption[2])?);
            out.attached.push(path.clone());
            proofs.seat_captions.insert(path.clone());
            out.insert(
                path,
                Step {
                    kind: "Control",
                    save,
                    check,
                    prepare,
                    readback,
                    restore: String::new(),
                },
            )?;
        }
        // Active captions are projected before attached buttons in the builder pass.
        out.attached.extend(buttons);
        out.factories.extend_from_slice(&out.attached);
        proofs.recipes.extend(out.factories.iter().cloned());
        for line in &out.notes {
            let columns = line.split('\t').collect::<Vec<_>>();
            let [tag, "Control", path, _, rest @ ..] = columns.as_slice() else {
                continue;
            };
            let path = path.to_string();
            match *tag {
                "SharedArtwork49" | "DerivedArt50" => {
                    let artwork = rest.first().ok_or("Missing shared artwork kind")?;
                    if *tag == "DerivedArt50" {
                        proofs.derived_art.insert(path.clone());
                    }
                    proofs.artwork.insert(path, artwork.to_string());
                    continue;
                }
                "SharedNativeLabel49" => &mut proofs.native_labels,
                "SharedSeatCaption50" => &mut proofs.seat_captions,
                "SharedLabel49" => &mut proofs.labels,
                "SharedCheck49" => &mut proofs.checkboxes,
                "SharedButton49" => &mut proofs.buttons,
                "SharedEdit49" => &mut proofs.edits,
                _ => continue,
            }
            .insert(path);
        }
        for (used, body) in [
            (!captions.is_empty(), template!("ActiveCaption50")),
            (!proofs.windows.is_empty(), template!("WindowGraph49")),
            (!proofs.derived_art.is_empty(), template!("OverlayImage50")),
            (out.stock(), template!("ForgetControl")),
            (out.stock(), template!("StockPosition")),
            (out.stock(), template!("GraphControl49")),
            (
                !proofs.seat_captions.is_empty(),
                template!("SharedSeatCaption50"),
            ),
            (!proofs.lists.is_empty(), template!("RegisteredList50")),
        ] {
            if used {
                out.modules.push(body.to_owned());
            }
        }
        for path in &out.factories {
            if out.derived(path) {
                continue;
            }
            let kind = out.steps[path].kind;
            let row = format!("Partial\t{kind}\t{path}\tExisting shared handle");
            let Some(Change::Text(verdict)) =
                Verdict::parse(&row).and_then(|row| inventory.describe(&row))
            else {
                return Err(format!("Missing shared UI verdict for {path}"));
            };
            out.notes.push(verdict);
        }
        Ok(out)
    }

    fn insert(&mut self, path: String, step: Step) -> Result<(), String> {
        if step.save.is_empty()
            || step.check.is_empty()
            || step.prepare.is_empty()
            || self.steps.insert(path.clone(), step).is_some()
        {
            return Err(format!(
                "Incomplete or duplicate shared transfer for {path}"
            ));
        }
        Ok(())
    }

    pub fn kind(&self, path: &str) -> Option<&'static str> {
        self.steps.get(path).map(|s| s.kind)
    }
    pub fn derived(&self, path: &str) -> bool {
        self.hosts.contains(path)
    }
    pub fn stock(&self) -> bool {
        self.steps.values().any(|s| !s.readback.is_empty())
    }
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
    pub fn retired(&self) -> Option<Vec<(String, String)>> {
        (!self.factories.is_empty()).then(|| self.retired.clone())
    }
    pub fn extend(&self, fields: &mut Vec<Field>) -> Result<(), String> {
        for path in &self.factories {
            if self.derived(path) {
                if fields.iter().any(|f| f.path == *path) {
                    return Err(format!("Conflicting derived window {path}"));
                }
                fields.push(Field {
                    path: path.clone(),
                    kind: "Dialog".into(),
                    axes: vec![("i0".into(), "1".into())],
                });
            }
            if !fields
                .iter()
                .any(|f| f.path == *path && f.kind == self.steps[path].kind)
            {
                return Err(format!("Missing shared UI field {path}"));
            }
        }
        Ok(())
    }
    pub fn order(&self, order: &mut Order) {
        order.shared.extend_from_slice(&self.factories);
        order.attached.extend_from_slice(&self.attached);
    }
    pub fn install(
        &self,
        router: &mut Router,
        lines: &mut Vec<String>,
        checks: &mut Vec<String>,
        report: &mut Vec<String>,
    ) -> Result<(), String> {
        for path in &self.factories {
            if !router.widgets.shared.insert(path.clone())
                || router.widgets.external.contains(&declaration(path))
            {
                return Err(format!("Conflicting shared UI ownership for {path}"));
            }
            checks.push(self.steps[path].check.clone());
        }
        for body in &self.modules {
            if !lines.iter().any(|s| s.trim() == body.trim()) {
                lines.push(body.clone());
            }
        }
        lines.extend_from_slice(&self.helpers);
        report.extend_from_slice(&self.notes);
        Ok(())
    }
    pub fn step(&self, row: &Row, index: bool) -> Result<Output, String> {
        let step = self
            .steps
            .get(&row.path)
            .ok_or("Missing shared UI transfer")?;
        let mut out = Output::default();
        out.code = match row.phase {
            Phase::Save => step.save.clone(),
            Phase::Prepare => {
                if !step.readback.is_empty() {
                    out.readback.push(step.readback.clone());
                }
                step.prepare.clone()
            }
            Phase::Restore => step.restore.clone(),
            Phase::Refresh => {
                let width = row
                    .axes
                    .first()
                    .map(|(_, n)| n.parse::<usize>())
                    .transpose()
                    .map_err(|e| e.to_string())?;
                Renderer {
                    host: self.derived(&row.path),
                    ..Default::default()
                }
                .emit(&row.path, &row.kind, width, Pass::Refresh, index)?
            }
        };
        Ok(out)
    }
}

#[test]
fn derived_window_is_declared_before_its_validator() {
    use serde_json::json;
    use ums_galaxy::transfer::shared::window_validator;

    let path = "inferred[i0]";
    let constructor = template!("SharedUIProbe")
        .replace("@host", "inferred")
        .replace("@key", &binding_key(path, "Dialog"))
        .replace("@children", "");
    let validator = window_validator(path, 1).unwrap();
    let shared = Shared::collect(&json!({
        "shared": [], "captions": {}, "captionSteps": [],
        "sharedSteps": [{
            "path":path, "kind":"Dialog", "host":true, "constructor":constructor,
            "validator":validator, "save":"save", "check":"check", "prepare":"prepare",
            "restore":"restore", "readback":""
        }]
    }))
    .unwrap();
    let mut lines = vec![];
    shared
        .install(&mut Router::default(), &mut lines, &mut vec![], &mut vec![])
        .unwrap();
    let script = lines.join("\n");
    assert!(script.find("int[1] inferred;").unwrap() < script.find("inferred[slot]").unwrap());
}
