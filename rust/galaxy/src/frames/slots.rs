//! A transfer owns its read, write and preflight clauses together. The
//! surrounding frame emitter decides where those clauses execute.
use super::{any_of, sections, Bindings, Family, Layout};
use crate::codecs;
use std::collections::HashMap;
use std::sync::LazyLock;

pub(super) static PARTS: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| sections(galaxy!("FrameTransfers")));

struct Transfer {
    save: String,
    load: String,
    checks: Vec<String>,
}
impl Transfer {
    fn parse(source: &str) -> Self {
        let mut lines = source.lines();
        Self {
            save: lines.next().expect("missing capture").into(),
            load: lines.next().expect("missing restore").into(),
            checks: lines.map(String::from).collect(),
        }
    }

    fn emit(&self, condition: &str, field: &str) -> String {
        PARTS["slot"]
            .replace("$condition", condition)
            .replace("$field", field)
            .replace("$save", &self.save)
            .replace("$load", &self.load)
    }

    // One integer slot may contain a window in one worker and a plain
    // integer in another. Dispatch before falling back to the scalar codec.
    fn wrap_window(&mut self, field: &str, owner: u32, keys: &str, factory: bool) {
        let mut capture = String::new();
        let mut member_check = None;
        let fill = |s: &str| {
            s.replace("$owner", &owner.to_string())
                .replace("$field", field)
                .replace("$value", &format!("uwData{field}[i]"))
                .replace("$keys", keys)
        };
        if factory {
            let members = fill(PARTS["members"]);
            let (store, check) = members.split_once('\n').unwrap();
            capture = store.to_owned();
            member_check = Some(check.to_owned());
        }
        let wrapper = Transfer::parse(&fill(PARTS["window"]));
        self.checks.extend(wrapper.checks);
        self.checks.extend(member_check);
        self.save = wrapper
            .save
            .replace("$capture", &capture)
            .replace("$defaultSave", &self.save);
        self.load = wrapper.load.replace("$defaultLoad", &self.load);
    }
}

pub(super) fn storage_type(kind: &str) -> &str {
    match kind {
        "player" | "control" | "image" | "popup" | "motion" | "motionepoch" => "int",
        "until" => "fixed",
        "visualunit" => "unit",
        "waitsound" => "sound",
        "localrect" | "localcircle" => "region",
        kind => kind,
    }
}

impl Family<'_> {
    fn transfer(&self, index: u32, bindings: &Bindings) -> Result<Transfer, String> {
        let kind = self.kind;
        let field = format!("{kind}{index}");
        let cell = format!("uwData{field}");
        let value = format!("{cell}[i]");
        let src = match kind {
            "datetime" => galaxy!("DateValue").replace("@value", &value),
            "playergroup" | "unitgroup" | "waitsound" | "sound" | "timer" | "point" | "doodad"
            | "localcircle" | "localrect" | "region" | "trigger" | "bitmask" | "until"
            | "actor" | "visualunit" | "motion" | "image" | "popup" | "control" | "unit"
            | "player" => PARTS[kind].to_owned(),
            _ => {
                let codec = codecs::TYPES
                    .iter()
                    .find(|r| r.0 == kind)
                    .ok_or_else(|| format!("Missing wait transfer for {kind}"))?
                    .1;
                PARTS["scalar"].replace("$codec", codec)
            }
        };
        let mut text = src
            .replace("$value", &value)
            .replace("$index", &index.to_string())
            .replace("$field", &field);
        if text.contains("$owners") {
            text = text.replace("$owners", &self.condition(index, "owner"));
        }
        if text.contains("$family") {
            text = text.replace("$family", &self.condition(0, "owner"));
        }
        let mut transfer = Transfer::parse(&text);
        if kind == "control" {
            if let Some(owners) = bindings.controls.get(&cell).filter(|s| !s.is_empty()) {
                let test = any_of(owners.iter().map(|n| format!("owner=={n}")));
                transfer.checks.push(
                    PARTS["live"]
                        .replace("$required", &test)
                        .replace("$field", &field),
                );
            }
        }
        if kind == "int" {
            for (owner, first, second) in bindings.windows.get(&cell).into_iter().flatten() {
                let keys = format!("\"{first}\",\"{second}\"");
                transfer.wrap_window(&field, *owner, &keys, bindings.factories.contains(owner));
            }
        }
        Ok(transfer)
    }
}

impl Layout<'_> {
    pub(super) fn declarations(&self) -> Vec<String> {
        let mut lines = vec![];
        for family in &self.families {
            for j in 1..=family.width {
                if family.kind == "actor" {
                    lines.push(format!("bool[@slots] uwDataactor{j}Saved;"));
                }
                lines.push(format!(
                    "{}[@slots] uwData{}{j};",
                    storage_type(family.kind),
                    family.kind
                ));
            }
        }
        lines
    }
    pub(super) fn holds(&self) -> Option<String> {
        let timers = self.get("timer")?;
        let holds = (1..=timers.width)
            .map(|j| {
                PARTS["hold"]
                    .replace("$condition", &timers.condition(j, "uwOwner[i]"))
                    .replace("$value", &format!("uwDatatimer{j}[i]"))
            })
            .collect::<Vec<_>>();
        Some(galaxy!("PrivateTimer").replace("@timerSlots", &holds.join("\n")))
    }
    pub(super) fn transfers(
        &self,
        bindings: &Bindings,
        cursor: &str,
        checks: &mut Vec<String>,
    ) -> Result<String, String> {
        let mut lines = vec![PARTS["fields"].to_owned()];
        if !cursor.is_empty() {
            lines.push(PARTS["cursor"].replace("$condition", cursor));
        }
        for family in &self.families {
            // The motion epoch belongs to the new panel instance.
            if family.kind == "motionepoch" {
                continue;
            }
            for j in 1..=family.width {
                let transfer = family.transfer(j, bindings)?;
                let cond = family.condition(j, "uwOwner[i]");
                lines.push(transfer.emit(&cond, &format!("{}{j}", family.kind)));
                checks.extend(transfer.checks);
            }
        }
        lines.push("}".into());
        Ok(lines.join("\n"))
    }
}
