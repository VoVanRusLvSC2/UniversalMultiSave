//! Schedule replay in authored order. A handler can own several registrations.
//! Replacing it once per subscription would silently discard the earlier ones.
pub mod circles;
pub mod discovery;
pub mod observation;
pub mod ownership;
pub mod replay;
#[cfg(test)]
mod tests;
use super::{closing, dispatch, Names};
use crate::{keys::binding_key, templates::render};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

pub type Local = (String, String, String, String);
pub type Union = (String, String, String, String, String);
pub type Circle = (usize, String, String, Vec<Vec<String>>);
pub type Entry = (String, String, String);
pub type Callbacks = Vec<(String, String)>;

pub fn local(guard: &str, (handler, callback, _, enter): &Local) -> String {
    render(
        galaxy!("LocalListener50"),
        &[
            ("key", &binding_key(guard, "bool")),
            ("handler", handler),
            ("callback", callback),
            ("guard", guard),
            ("enter", enter),
        ],
    )
}
pub fn union(area: &str, (handler, callback, direction, base, part): &Union) -> String {
    let proof = receipt(handler, callback, area, direction, "(actual>1)");
    render(
        galaxy!("UnionListener50"),
        &[
            ("receipt", &proof),
            ("area", area),
            ("handler", handler),
            ("callback", callback),
            ("key", &binding_key(area, "region")),
            ("enter", direction),
            ("base", base),
            ("part", part),
        ],
    )
}
pub fn record(area: &str, handler: &str) -> String {
    render(
        galaxy!("UnionRecord50").trim(),
        &[
            ("key", &binding_key(area, "region")),
            ("area", area),
            ("handler", handler),
        ],
    )
}
fn receipt(handler: &str, callback: &str, area: &str, direction: &str, many: &str) -> String {
    render(
        galaxy!("RegionReceipt50").trim(),
        &[
            ("callback", callback),
            ("handler", handler),
            ("area", area),
            ("enter", direction),
            ("many", many),
        ],
    )
}

pub struct Journal {
    pub records: Vec<String>,
    pub verify: String,
    pub release: String,
}

pub fn journal(
    number: usize,
    entries: &[Entry],
    callbacks: &[(String, String)],
) -> Result<Journal, String> {
    let count = format!("UMS.listen50.{number}");
    let mut records = vec![];
    let mut checks = vec![];
    let mut release = vec![];
    for (i, (handler, area, enter)) in entries.iter().enumerate() {
        let previous = if i == 0 {
            format!(r#"!DataTableValueExists(true,"{count}")"#)
        } else {
            format!(
                r#"DataTableValueExists(true,"{count}") && DataTableGetInt(true,"{count}")=={i}"#
            )
        };
        let ordinal = (i + 1).to_string();
        let slot = format!("{count}.{ordinal}");
        let args = [
            ("slot", slot.as_str()),
            ("previous", &previous),
            ("count", &count),
            ("ordinal", &ordinal),
            ("handler", handler),
            ("area", area),
            ("enter", enter),
        ];
        records.push(render(galaxy!("RegionObserve50").trim(), &args));
        checks.push(render(galaxy!("RegionListen50").trim(), &args));
        release.push(render(galaxy!("RegionRelease50").trim(), &args));
    }
    for (handler, callback) in callbacks {
        let mut targets = entries.iter().filter(|(h, _, _)| h == handler);
        let (_, area, direction) = targets
            .next()
            .ok_or_else(|| format!("Missing subscription for {handler}"))?;
        checks.push(receipt(
            handler,
            callback,
            area,
            direction,
            if targets.next().is_some() {
                "true"
            } else {
                "false"
            },
        ));
    }
    release.push(format!(r#"DataTableValueRemove(true,"{count}");"#));
    let verify = render(
        galaxy!("RegionCount50").trim(),
        &[
            ("count", &count),
            ("size", &entries.len().to_string()),
            ("bindings", &checks.join("\n")),
        ],
    );
    Ok(Journal {
        records,
        verify,
        release: release.join("\n"),
    })
}

#[derive(Default)]
pub struct Schedule {
    pub triggers: Names,
    pub circles: Vec<(String, Circle)>,
    pub local: BTreeMap<String, Local>,
    pub unions: BTreeMap<String, Union>,
    pub batches: Vec<replay::Batch>,
    pub codes: HashMap<String, i32>,
    pub observed: std::collections::HashSet<usize>,
    pub tables: Vec<dispatch::Table>,
    pub waves: bool,
}
#[derive(Default)]
pub struct Output {
    pub lines: Vec<String>,
    pub checks: Vec<String>,
    pub report: Vec<String>,
}

// Preserve the compact ASCII diagnostic consumed by older archive readers.
fn circle_json(plan: &Circle) -> String {
    let mut out = String::new();
    for unit in serde_json::json!(plan).to_string().encode_utf16() {
        if unit < 127 {
            out.push(unit as u8 as char);
        } else {
            write!(out, "\\u{unit:04x}").unwrap();
        }
    }
    out
}
impl Schedule {
    pub fn emit(&self) -> Result<Output, String> {
        let mut out = Output::default();
        for (key, plan) in &self.circles {
            let (idx, callback, _, sites) = plan;
            if !self.triggers.contains(key) {
                return Err(format!("Missing dynamic trigger owner {key}"));
            }
            let [_, radius, enter] = sites.first().map(Vec::as_slice).unwrap_or_default() else {
                return Err(format!("Missing circle sites for {key}"));
            };
            if sites.iter().any(|row| row.get(1..) != Some(&sites[0][1..])) {
                return Err(format!("Inconsistent circle replay for {key}"));
            }
            out.lines.push(render(
                galaxy!("CircleReplay"),
                &[
                    ("id", &idx.to_string()),
                    ("target", key),
                    ("callback", callback),
                    ("radius", radius),
                    ("enter", enter),
                ],
            ));
            out.checks.push(format!(r#"        if (!UMSC47_IO{idx}(1)) {{ DataTableSetString(true,"UMS.Block","Invalid circle subscriptions {key}"); return false; }}"#));
            out.report
                .push(format!("CircleEvents\t{key}\t{}", circle_json(plan)));
        }
        out.checks.extend(closing::listeners(
            &self.local.keys().cloned().collect(),
            1,
            false,
        ));
        for (guard, p) in &self.local {
            out.lines.push(local(guard, p));
            out.report.push(format!(
                "LocalListener50\t{guard}\t{}\t{}\t{}\t{}",
                p.0, p.1, p.2, p.3
            ));
        }
        out.checks.extend(closing::listeners(
            &self.unions.keys().cloned().collect(),
            1,
            true,
        ));
        for (area, p) in &self.unions {
            out.lines.push(union(area, p));
            out.report.push(format!(
                "UnionListener50\t{area}\t{}\t{}\t{}\t{}\t{}",
                p.0, p.1, p.2, p.3, p.4
            ));
        }
        for (i, batch) in self.batches.iter().enumerate() {
            let n = i + 1;
            let observed = self.observed.contains(&n);
            out.lines.push(batch.render(n, &self.codes, observed)?);
            if observed {
                out.report
                    .push(format!("RegionOrder50\t{n}\t{}", batch.guard));
            }
            for (name, callback) in &batch.handlers {
                out.report
                    .push(format!("RegionHandler49\t{n}\t{name}\t{callback}"));
            }
            out.checks.push(format!(r#"    if (!UMSB49_IO{n}(1)) {{ DataTableSetString(true,"UMS.Block","Invalid shared region batch {n}"); return false; }}"#));
            out.report.push(format!(
                "RegionReplay49\t{n}\t{}\t{}",
                batch.guard,
                batch.handlers.len()
            ));
        }
        for table in &self.tables {
            out.lines.push(table.emit()?);
            out.checks.push(dispatch::call(&table.root, 1));
        }
        if self.waves {
            out.lines.push(galaxy!("WaveMembership").to_owned());
        }
        Ok(out)
    }
}
