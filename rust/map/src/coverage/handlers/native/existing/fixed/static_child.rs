//! Permanent stock controls in windows whose author variable is later reused.
//! Keep the existing session/generation witness and add a parent shape check.
use super::{Output, Row};

pub(in super::super) struct StaticChild {
    pub(in super::super) parent: String,
    pub(super) kind: &'static str,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl StaticChild {
    pub(in super::super) fn install(lines: &mut Vec<String>) {
        macro_rules! template {
            ($name:literal) => {
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../src/ums_scenario/galaxy/",
                    $name,
                    ".galaxy"
                ))
            };
        }
        lines.extend([
            template!("GraphControl49").to_owned(),
            template!("StockPosition").to_owned(),
            template!("StaticChild50").to_owned(),
        ]);
    }

    fn call(&self, row: &Row, phase: u8) -> String {
        format!(
            "UMSF50_StaticChild(k,{},{},{},{},{phase})",
            row.field, self.kind, self.width, self.height
        )
    }

    pub(in super::super) fn capture(&self, row: &Row) -> String {
        format!("if (!{}) {{ return; }} ", self.call(row, 0))
    }

    pub(in super::super) fn bind(&self, row: &Row, out: &mut Output) -> Result<(), String> {
        for (phase, dest) in [(1, &mut out.checks), (2, &mut out.readback)] {
            dest.extend(row.begin());
            dest.extend(row.finish(&format!(
                "if (!{}) {{ return false; }}",
                self.call(row, phase)
            ))?);
        }
        out.report
            .push(format!("StockPosition\tControl\t{}", row.path));
        out.report.push(format!(
            "StaticChild50\tControl\t{}\t{}\t{}\t{}\t{}",
            row.path, self.parent, self.kind, self.width, self.height
        ));
        out.report.push(format!("Supported\tControl\t{}\tPermanent startup child. Distinct parent instance, type, subscriptions, geometry and mapped properties checked.",row.path));
        Ok(())
    }
}
