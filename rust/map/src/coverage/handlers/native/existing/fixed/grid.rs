//! Keep the existing identity guard and independently verify the sparse
//! live rectangle, including all empty cells of the declared field.
use super::{Output, Row, Schedule};

pub(in super::super) struct GridCell {
    pub(super) parent: String,
    pub(super) panel: String,
    pub(super) kind: &'static str,
    pub(super) construction: String,
    pub(super) capacity: Vec<usize>,
    pub(super) bounds: Vec<(usize, usize)>,
}

impl GridCell {
    pub(in super::super) fn install(lines: &mut Vec<String>) {
        macro_rules! module {
            ($name:literal) => {
                include_str!(concat!(
                    "../../../../../../../../src/ums_scenario/galaxy/",
                    $name,
                    ".galaxy"
                ))
            };
        }
        for source in [
            module!("StockPosition"),
            module!("GraphControl49"),
            module!("RegisteredList50"),
            module!("StartupPosition48"),
            module!("StartupCell52"),
        ] {
            super::super::super::install_helper(lines, source);
        }
    }

    pub(super) fn fits(&self, path: &str, schedule: &Schedule) -> bool {
        let control = |p: &str| {
            schedule
                .fields
                .iter()
                .find(|f| f.kind == "Control" && f.path == p)
        };
        let Some(field) = control(path) else {
            return false;
        };
        let axes = &field.axes;
        if axes.len() != self.bounds.len()
            || axes
                .iter()
                .zip(&self.bounds)
                .enumerate()
                .any(|(i, ((var, width), (_, hi)))| {
                    var != &format!("i{i}")
                        || width
                            .parse::<usize>()
                            .ok()
                            .is_none_or(|n| *hi >= n || self.capacity.get(i) != Some(&n))
                })
        {
            return false;
        }
        // Galaxy evaluates arguments even in the holes outside the live
        // rectangle. Bound a dynamic panel reference over the full field.
        if let Some((base, index)) = self.panel.split_once('[') {
            let Some(panel) = control(&format!("{base}[i0]")) else {
                return false;
            };
            let [(axis, width)] = panel.axes.as_slice() else {
                return false;
            };
            let Ok(size) = width.parse::<usize>() else {
                return false;
            };
            let index = index.trim_end_matches(']');
            if axis != "i0" {
                return false;
            }
            return axes.iter().find(|(i, _)| i == index).map_or_else(
                || index.parse::<usize>().is_ok_and(|i| i < size),
                |(_, n)| n.parse::<usize>().is_ok_and(|n| n <= size),
            );
        }
        self.panel == "0"
    }

    pub(in super::super) fn bind(&self, row: &Row, out: &mut Output) -> Result<(), String> {
        let occupied = self
            .bounds
            .iter()
            .enumerate()
            .map(|(i, (lo, hi))| format!("i{i}>={lo} && i{i}<={hi}"))
            .collect::<Vec<_>>()
            .join(" && ");
        let global = |s: &str| {
            if row.field.starts_with("@global@") && s != "0" {
                format!("@global@{s}")
            } else {
                s.to_owned()
            }
        };
        let call = |phase| {
            format!(
                "UMSF52_StartupCell(k,{},{},{},{},{},({occupied}),{phase})",
                row.field,
                global(&self.parent),
                global(&self.panel),
                self.panel != "0",
                self.kind
            )
        };
        out.code
            .insert_str(0, &format!("if (!{}) {{ return; }} ", call(0)));
        for (phase, dest) in [(1, &mut out.checks), (2, &mut out.readback)] {
            dest.extend(row.begin());
            dest.extend(row.finish(&format!("if (!{}) {{ return false; }}", call(phase)))?);
        }
        let path = &row.path;
        let sizes = row
            .axes
            .iter()
            .map(|(_, n)| n.as_str())
            .collect::<Vec<_>>()
            .join(",");
        out.report.push(format!("StockPosition\tControl\t{path}"));
        out.report.push(format!(
            "StartupCell52\tControl\t{path}\t{}\t{}\t{}\t{occupied}\t{sizes}\t{}",
            self.parent, self.panel, self.kind, self.construction
        ));
        out.report.push(format!("Supported\tControl\t{path}\tPersistent startup grid under {}. Occupancy, parent, type and mapped state checked.",self.parent));
        Ok(())
    }
}
