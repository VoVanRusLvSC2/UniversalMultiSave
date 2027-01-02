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
        for helper in [
            template!("GraphControl49"),
            template!("StockPosition"),
            template!("StaticChild50"),
        ] {
            super::super::super::install_helper(lines, helper);
        }
    }

    fn guard(&self, row: &Row, phase: u8) -> String {
        let fail = if phase == 0 {
            "return;"
        } else {
            "return false;"
        };
        let mut code = format!(
            "if (!UMSF50_StaticChild(k,{},{},{},{},{phase})) {{ {fail} }}",
            row.field, self.kind, self.width, self.height
        );
        // This route retains a unique named window. Two windows with
        // identical dimensions are distinguishable by their native handles.
        if self.kind == "c_triggerControlTypeImage" {
            let key = if phase == 2 {
                "UMS.VerifyError"
            } else {
                "UMS.Block"
            };
            code += &format!(
                r#" if (DialogControlGetDialog({})!={}) {{ DataTableSetString(true,"{key}","Wrong image parent "+k); {fail} }}"#,
                row.field, self.parent
            );
        }
        code
    }

    pub(in super::super) fn capture(&self, row: &Row) -> String {
        self.guard(row, 0) + " "
    }

    pub(in super::super) fn bind(&self, row: &Row, out: &mut Output) -> Result<(), String> {
        for (phase, dest) in [(1, &mut out.checks), (2, &mut out.readback)] {
            dest.extend(row.begin());
            dest.extend(row.finish(&self.guard(row, phase))?);
        }
        let position = format!("StockPosition\tControl\t{}", row.path);
        if !out.report.contains(&position) {
            out.report.push(position);
        }
        out.report.push(format!(
            "StaticChild50\tControl\t{}\t{}\t{}\t{}\t{}",
            row.path, self.parent, self.kind, self.width, self.height
        ));
        out.report.push(format!("Supported\tControl\t{}\tPermanent startup child. Distinct parent instance, type, subscriptions, geometry and mapped properties checked.",row.path));
        Ok(())
    }
}

#[test]
fn shared_control_helpers_have_one_definition_before_their_consumers() {
    let mut helpers = Vec::new();
    StaticChild::install(&mut helpers);
    let expected = helpers.clone();
    assert_eq!(expected.len(), 3);
    // Installed earlier by another family with different surrounding whitespace.
    let mut linked = vec![format!("\n{}\n", expected[0]), expected[1].clone()];
    StaticChild::install(&mut linked);
    StaticChild::install(&mut linked);
    assert_eq!(linked.len(), 3);
    for (got, want) in linked.iter().zip(&expected) {
        assert_eq!(got.trim(), want.trim());
    }
}
