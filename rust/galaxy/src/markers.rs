//! Ordered marker factories, chronology and checkpoint validation.
//! Never reuse a previous LastCreated cursor when creation fails.
pub mod arrays;
pub mod edits;
pub mod owners;
pub mod packed;
#[cfg(test)]
mod tests;

use crate::{
    keys::fingerprint,
    templates::{render, sections},
    transfer::Names,
};
use std::collections::HashMap;

pub fn key(field: &str) -> String {
    format!("Marker{}", fingerprint(field))
}

#[derive(Clone, Debug)]
pub struct Clock {
    pub id: usize,
    pub span: String,
    pub model: Option<String>,
}

pub type Clocks = HashMap<String, Clock>;

impl Clock {
    pub fn format(&self, template: &str, field: &str) -> String {
        render(
            template,
            &[
                ("field", field),
                ("id", &self.id.to_string()),
                ("model", self.model.as_deref().unwrap_or("")),
                ("span", &self.span),
                (
                    "free",
                    if arrays::cell(field).is_some() {
                        "false"
                    } else {
                        "true"
                    },
                ),
                ("key", &key(field)),
            ],
        )
    }
    pub fn template(&self, name: &str, field: &str) -> Result<String, String> {
        let src = match name {
            "MarkerClock50" => galaxy!("MarkerClock50"),
            "MarkerClockSave50" => galaxy!("MarkerClockSave50"),
            "MarkerClockRestore50" => galaxy!("MarkerClockRestore50"),
            "MarkerSeries50" => galaxy!("MarkerSeries50"),
            "MarkerSeriesIO50" => galaxy!("MarkerSeriesIO50"),
            "MarkerSeriesCheck50" => galaxy!("MarkerSeriesCheck50"),
            _ => return Err(format!("Unknown marker template {name}")),
        };
        Ok(self.format(src, field))
    }
}

pub type Site = (String, (String, String), usize);
pub type Creation = (String, String);

fn factory(name: &str, model: &str, span: &str) -> String {
    let id = key(name);
    format!("PingCreate(PlayerGroupAll(),{model},UMS_LoadPoint(\"{id}\"),UMS_LoadColor(\"{id}\"),{span});")
}

#[derive(Default)]
pub struct Inventory {
    pub calls: Vec<Creation>,
    pub timed: Vec<(String, String, String)>,
}

pub fn inventory(sites: Vec<Site>, scalar: bool) -> Inventory {
    let mut result = Inventory::default();
    for (name, (model, span), width) in sites {
        if scalar {
            result
                .calls
                .push((name.clone(), factory(&name, &model, &span)));
            if span.parse::<f64>().is_ok_and(|n| n > 0.0) {
                result.timed.push((name, span, model));
            }
        } else if (1..=64).contains(&width) {
            for i in 0..width {
                let field = format!("{name}[{i}]");
                let make = factory(&field, &model, &span);
                result.calls.push((field, make));
            }
        }
    }
    result
}

pub fn merge(
    scalar: Vec<Creation>,
    campaign: Vec<Creation>,
    arrays: Vec<Creation>,
) -> Vec<Creation> {
    // Campaign helpers can start sound triggers. Only reconstruct their
    // persistent visual shell, and never replace a direct factory with one.
    let mut ordered = vec![];
    let mut positions = HashMap::new();
    let mut insert = |name: String, body: String, replace: bool| {
        let next = ordered.len();
        let index = *positions.entry(name.clone()).or_insert(next);
        if index == next {
            ordered.push((name, body));
        } else if replace {
            ordered[index].1 = body;
        }
    };
    for (name, body) in scalar {
        insert(name, body, true);
    }
    for (name, model) in campaign {
        let body = factory(&name, &model, "0.0");
        insert(name, body, false);
    }
    for (name, body) in arrays {
        insert(name, body, true);
    }
    ordered
}

pub fn preflight(fields: Vec<String>, clocks: &Clocks) -> String {
    if fields.is_empty() {
        return String::new();
    }
    let mut checks = vec![];
    let mut history = String::new();
    let parts = sections(galaxy!("MarkerTransfer50"));
    for field in fields {
        checks.push(render(parts["check"], &[("key", &key(&field))]));
        if let Some(clock) = clocks.get(&field) {
            checks.push(clock.format(parts["clock"], &field));
            if clock.model.is_some() {
                history.push_str(&clock.format(galaxy!("MarkerSeriesCheck50"), &field));
                checks.push(clock.format(parts["history"], &field));
            }
        } else {
            checks.push(render(parts["checkVacant"], &[("key", &key(&field))]));
        }
    }
    let numbers = render(galaxy!("BankNumbers50"), &[("prefix", "UMSR_Marker")]);
    let template = galaxy!("PingPreflight").replace("// @history", "@history");
    numbers
        + "\n"
        + &render(
            &template,
            &[("history", &history), ("checks", &checks.join("\n"))],
        )
}

pub fn emit(
    markers: Vec<Creation>,
    clocks: &Clocks,
    checked: &Names,
    finite: &Names,
) -> Result<(String, Vec<String>), String> {
    let parts = sections(galaxy!("MarkerTransfer50"));
    let (mut helpers, mut save, mut load, mut keys) = (String::new(), vec![], vec![], vec![]);
    let template = galaxy!("PingRestore").replace(
        "        if (PingGetUnit(@field)!=",
        "@guards        if (PingGetUnit(@field)!=",
    );
    for (field, body) in markers {
        if body.is_empty() {
            continue;
        }
        let id = key(&field);
        let mut guards = String::new();
        let mut expire = String::new();
        let mut empty = None;
        if let Some(clock) = clocks.get(&field) {
            if !finite.contains(&field) {
                return Err(format!("Unverified finite marker {field}"));
            }
            let fill = |s| clock.format(s, &field);
            if clock.model.is_some() {
                helpers += &fill(galaxy!("MarkerSeriesIO50"));
                helpers.push('\n');
                save.push(fill(parts["saveHistory"]));
                load.push(fill(parts["loadHistory"]));
                empty = Some(fill(parts["empty"]));
            }
            save.push(fill(galaxy!("MarkerClockSave50")));
            expire = fill(parts["expire"]) + "\n";
            guards = fill(galaxy!("MarkerClockRestore50")) + "\n";
        } else {
            let args = [("field", field.as_str()), ("key", id.as_str())];
            save.push(render(parts["live"], &args));
            empty = Some(render(parts["vacant"], &args));
        }
        if checked.contains(&field) {
            let mut check = render(
                galaxy!("CheckFreeMarker"),
                &[
                    ("field", &field),
                    ("key", &id),
                    (
                        "free",
                        if clocks.contains_key(&field) && arrays::cell(&field).is_some() {
                            "false"
                        } else {
                            "true"
                        },
                    ),
                ],
            );
            if finite.contains(&field) {
                check = check.replace("Persistent marker mismatch", "Timed marker mismatch");
            }
            guards += &check;
            guards.push('\n');
        }
        let restore = render(
            &template,
            &[
                ("field", &field),
                ("key", &id),
                ("create", &body),
                ("guards", &guards),
            ],
        );
        load.push(expire + restore.trim_end());
        if let Some(line) = empty {
            load.push(line);
        }
        keys.push(field);
    }
    if keys.is_empty() {
        return Ok((String::new(), keys));
    }
    let body = render(
        parts["transfer"],
        &[("save", &save.join("\n")), ("load", &load.join("\n"))],
    );
    Ok((helpers + &body + "\n", keys))
}
