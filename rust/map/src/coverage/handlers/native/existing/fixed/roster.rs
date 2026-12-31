//! Atomic reconstruction for a window with one bounded family of buttons.
//! Runtime IDs never cross sessions. An authored click reads the rebound
//! array, so loading a checkpoint does not need to register another listener.
use super::{surface, Existing, Output, Phase, Row};
use ums_galaxy::{keys::binding_key, tokens};

#[derive(Clone)]
pub(in super::super) struct Roster {
    pub owner: String,
    pub button: String,
    pub width: usize,
    pub low: usize,
    pub high: usize,
    pub dialog: String,
    pub image: String,
    pub init_local: String,
    pub counter: String,
    pub create: String,
    pub style: String,
    pub step: String,
    pub assignment: String,
    pub label: String,
    pub handler: String,
}

macro_rules! template {
    ($name:literal) => {
        include_str!(concat!(
            "../../../../../../../../src/ums_scenario/galaxy/",
            $name,
            ".galaxy"
        ))
    };
}

impl Roster {
    fn key(&self) -> String {
        binding_key(&self.owner, "Dialog")
    }
    fn observe(&self) -> String {
        format!(
            "UMSX_ObserveText({}[{}],c_triggerControlPropertyText,PlayerGroupAll(),{});",
            self.button, self.counter, self.label
        )
    }

    fn helper(&self) -> String {
        template!("Roster60")
            .replace("@key", &self.key())
            .replace("@axis", &self.counter)
            .replace("@owner", &self.owner)
            .replace("@button", &self.button)
            .replace("@low", &self.low.to_string())
            .replace("@high", &self.high.to_string())
            .replace("@width", &self.width.to_string())
            .replace("@local", &self.init_local)
            .replace("@dialog", &self.dialog)
            .replace("@image", &self.image)
            .replace("@claim", &self.assignment)
            .replace("@observe", &self.observe())
            .replace("@create", &self.create)
            .replace("@step", &self.step)
            .replace("@style", &self.style)
    }

    pub(in super::super) fn install(&self, lines: &mut Vec<String>) {
        for source in [
            template!("StockPosition"),
            template!("GraphControl49"),
            template!("ForgetControl"),
            template!("RosterCheck60"),
        ] {
            super::super::super::install_helper(lines, source);
        }
        lines.push(self.helper());
    }

    pub(in super::super) fn step(&self, row: &Row, index: bool) -> Result<Output, String> {
        let mut out = Output::default();
        let id = &row.field;
        let key = self.key();
        let owner = &self.owner;
        let button = &self.button;
        let window = row.kind == "Dialog";
        let cell = |phase: u8| {
            format!(
                r#"UMSF60_Cell(k,{id},"{key}",{owner},i0>={} && i0<={},{phase})"#,
                self.low, self.high
            )
        };
        match row.phase {
            Phase::Refresh => out.code = surface::refresh(row, index),
            Phase::Save => {
                let check = if window {
                    out.code = format!(
                        r#"if ({id}>0 && !UMSF60_Intact{key}()) {{ DataTableSetString(true,"UMS.Block","Broken button group "+k); return; }} UMS_SaveBool(k+"Live",{id}>0);"#
                    );
                    out.readback.extend(row.begin());
                    out.readback.extend(row.finish(&format!(r#"if (!UMSF60_Window(k,{id},false) || (UMS_LoadBool(k+"Live") && !UMSF60_Intact{key}())) {{ DataTableSetString(true,"UMS.VerifyError","Incomplete restored group "+k); return false; }}"#))?);
                    format!("UMSF60_Window(k,{id},true)")
                } else {
                    out.code = format!("if (!{}) {{ return; }}", cell(0));
                    out.readback.extend(row.begin());
                    out.readback
                        .extend(row.finish(&format!("if (!{}) {{ return false; }}", cell(2)))?);
                    out.report
                        .push(format!("StockPosition\tControl\t{}", row.path));
                    cell(1)
                };
                out.checks.extend(row.begin());
                out.checks
                    .extend(row.finish(&format!("if (!{check}) {{ return false; }}"))?);
                out.report.push(format!(
                    "Roster60\t{}\t{}\t{owner}\t{button}\t{}\t{}\t{}\t{}",
                    row.kind, row.path, self.low, self.high, self.width, self.handler
                ));
                out.report.push(format!("Supported\t{}\t{}\tConditional button group. Window, occupied slots, typed buttons, visibility, enabled state and click targets checked. Localized text journal presence only.",row.kind,row.path));
            }
            Phase::Prepare if window => {
                out.code = format!("if (!UMSF60_Ensure{key}(k)) {{ return; }}")
            }
            Phase::Prepare => out.code = format!("if ({id}>0) {{ UMSX_Control(k,{id},false); }}"),
            Phase::Restore if window => {
                out.code = format!(r#"if (!UMSF60_Window(k,{id},false)) {{ return; }}"#)
            }
            Phase::Restore => {}
        }
        Ok(out)
    }
}

impl Existing {
    // The grid helper does not pass through the normal label observer. Record
    // its proven pure caption at publication, before seat names or colors can
    // change. Use lowered offsets so earlier script transformations are safe.
    pub(in crate::coverage::handlers::native) fn observe_rosters(
        &self,
        docs: &mut [&mut String],
    ) -> Result<(), String> {
        if self.rosters.is_empty() {
            return Ok(());
        }
        let mut edits = vec![vec![]; docs.len()];
        let mut published = std::collections::BTreeSet::new();
        for (doc, code) in docs.iter().enumerate() {
            let words = tokens(code)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            for (path, r) in &self.rosters {
                if path != &r.owner {
                    continue;
                }
                let stmt = tokens(&r.assignment)
                    .map(|t| t.map(|x| x.text))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| e.to_string())?;
                for w in words
                    .windows(stmt.len())
                    .filter(|w| w.iter().map(|t| t.text).eq(stmt.iter().copied()))
                {
                    if !published.insert(path) {
                        return Err(format!("Duplicate grid publication {path}"));
                    }
                    let end = w[w.len() - 1].end;
                    edits[doc].push((end, end, format!(" {}", r.observe())));
                }
            }
        }
        for r in self.rosters.values() {
            if !published.contains(&r.owner) {
                return Err(format!("Missing grid publication {}", r.assignment));
            }
        }
        for (code, edits) in docs.iter_mut().zip(edits) {
            if !edits.is_empty() {
                **code = ums_galaxy::frames::registrations::patch(code, edits)?;
            }
        }
        Ok(())
    }
}
