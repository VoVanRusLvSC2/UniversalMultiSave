//! One ordered walk for scalar and UI field transfers. The projection supplies
//! already analyzed widget facts. No source parsing or host callbacks are
//! needed for ordinary rows.
use super::{
    closing::Closing,
    order::Bounds,
    phases::Setup,
    router::{Route, Router},
    Axes, Names, Output, Phase, Plan, Routes, Row,
};
use std::collections::HashMap;

pub struct Field {
    pub path: String,
    pub kind: String,
    pub axes: Axes,
}
pub struct Schedule {
    pub fields: Vec<Field>,
    pub common: Vec<usize>,
    pub prepare: Vec<usize>,
    pub bounds: Bounds,
    pub branches: HashMap<String, Vec<String>>,
    pub live: Names,
    pub images: Names,
}
#[derive(Default)]
pub struct Program {
    // The same key assignment can occur in several generated functions.
    // Retain phase boundaries until all transfer proofs have been checked.
    phases: Vec<(Phase, std::ops::Range<usize>)>,
    pub lines: Vec<String>,
    pub checks: Vec<String>,
    pub readback: Vec<String>,
    pub links: Vec<String>,
    pub report: Vec<String>,
}

fn contains(lines: &[String], block: &[String]) -> bool {
    block.is_empty() || lines.windows(block.len()).any(|w| w == block)
}

fn once(lines: &[String], block: &[String]) -> bool {
    !block.is_empty()
        && lines
            .windows(block.len())
            .filter(|w| *w == block)
            .take(2)
            .count()
            == 1
}

impl Program {
    /// Confirm exactly one dense field transfer in its assigned phase, after
    /// compiler-local renaming. Guards are assembled separately from the body.
    /// A sparse or shared transfer requires a different proof.
    pub fn confirms(
        &self,
        pipeline: &Pipeline<'_>,
        row: &Row,
        output: &Output,
    ) -> Result<bool, String> {
        let Some((_, range)) = self.phases.iter().find(|(p, _)| *p == row.phase) else {
            return Ok(false);
        };
        let Some(lines) = self.lines.get(range.clone()) else {
            return Ok(false);
        };
        let (route, mut stmt) = pipeline.router.route(pipeline.plan, row)?;
        if row.compact()
            || output.code.is_empty()
            || matches!(route, Route::Skip | Route::Shared | Route::Inline(_))
        {
            return Ok(false);
        }
        let mut block = pipeline.router.opening(pipeline.plan, row, &mut stmt)?;
        block.extend(row.finish(&output.code)?);
        if !pipeline.closing.labels.is_empty() {
            for line in &mut block {
                *line = super::names::rename(line, &pipeline.closing.labels)?;
            }
        }
        Ok(once(lines, &block)
            && contains(&self.checks, &stmt.checks)
            && contains(&self.checks, &output.checks)
            && contains(&self.readback, &output.readback)
            && contains(&self.report, &output.report))
    }

    /// Panels require distinct owner guards at both validation points.
    pub fn unique_guards(&self, output: &Output) -> bool {
        once(&self.checks, &output.checks) && once(&self.readback, &output.readback)
    }
}

pub struct Site<'a> {
    pub row: &'a Row,
    pub route: Route,
    pub key: &'a str,
    pub repairs: &'a Routes,
    pub bounds: &'a Bounds,
    pub live: bool,
    pub image: bool,
}

pub struct Pipeline<'a> {
    pub schedule: &'a Schedule,
    pub setup: &'a Setup,
    pub plan: &'a Plan,
    pub router: &'a Router,
    pub closing: &'a Closing,
}

impl Pipeline<'_> {
    pub fn compile(
        &self,
        links: Vec<String>,
        prime: Vec<String>,
        diagnostics: Vec<String>,
        mut emit: impl FnMut(Site<'_>, String) -> Result<Output, String>,
    ) -> Result<Program, String> {
        let mut result = Program {
            links,
            ..Default::default()
        };
        let mut prime = prime;
        let mut diagnostics = diagnostics;
        let empty = Bounds::new();
        let order = self.schedule;
        for phase in [Phase::Refresh, Phase::Save, Phase::Restore, Phase::Prepare] {
            let prepare = phase == Phase::Prepare;
            if prepare && !self.plan.expanded {
                break;
            }
            let header = self.setup.header(phase)?;
            let mut lines = header.lines;
            let (indices, bounds) = if prepare {
                (&order.prepare, &order.bounds)
            } else {
                (&order.common, &empty)
            };
            let mut pending = if prepare {
                order.branches.clone()
            } else {
                HashMap::new()
            };
            for &index in indices {
                let field = order
                    .fields
                    .get(index)
                    .ok_or("transfer order references missing field")?;
                let path = &field.path;
                if field.kind == "region" && self.closing.unions.contains(path) {
                    continue;
                }
                if let Some(repair) = pending.remove(path) {
                    lines.extend(repair);
                }
                let row = self
                    .plan
                    .row(path, &field.kind, field.axes.clone(), phase)?;
                let (route, mut stmt) = self.router.route(self.plan, &row)?;
                let shared = match route {
                    Route::Skip => continue,
                    Route::Inline(code) => {
                        lines.push(code);
                        continue;
                    }
                    Route::Shared => true,
                    _ => false,
                };
                if !shared {
                    lines.extend(self.router.opening(self.plan, &row, &mut stmt)?);
                }
                result.checks.extend(stmt.checks);
                result.report.extend(stmt.report);
                let capture_or_prepare = row.save() || prepare;
                let live = capture_or_prepare && !shared && order.live.contains(path);
                let image = capture_or_prepare && !shared && order.images.contains(path);
                let code = if route == Route::Native && !live && !image {
                    stmt.code
                } else {
                    let key = lines.last().ok_or("missing transfer header")?;
                    let site = Site {
                        row: &row,
                        route,
                        key,
                        repairs: &header.repairs,
                        bounds,
                        live,
                        image,
                    };
                    let out =
                        emit(site, stmt.code).map_err(|why| format!("{phase:?} {path}: {why}"))?;
                    result.checks.extend(out.checks);
                    result.report.extend(out.report);
                    result.readback.extend(out.readback);
                    result.links.extend(out.links);
                    out.code
                };
                if shared {
                    lines.push(code);
                } else {
                    // A sparse transfer computes its key only for present cells.
                    if row.compact() {
                        lines.pop();
                    }
                    lines.extend(row.finish(&code)?);
                }
            }
            let probes = if phase == Phase::Save {
                result.report.append(&mut diagnostics);
                std::mem::take(&mut prime)
            } else {
                vec![]
            };
            let links = if self.setup.isolated_io && (phase == Phase::Save || prepare) {
                result.links.clone()
            } else {
                vec![]
            };
            let start = result.lines.len();
            result.lines.extend(self.closing.finish(
                self.setup,
                phase,
                lines,
                header.links,
                links,
                probes,
            )?);
            result.phases.push((phase, start..result.lines.len()));
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_plan_uses_no_widget_resolution_and_primes_once() {
        let schedule = Schedule {
            fields: vec![],
            common: vec![],
            prepare: vec![],
            bounds: Bounds::new(),
            branches: HashMap::new(),
            live: Names::new(),
            images: Names::new(),
        };
        for expanded in [false, true] {
            let pipeline = Pipeline {
                schedule: &schedule,
                setup: &Setup::default(),
                plan: &Plan {
                    expanded,
                    ..Default::default()
                },
                router: &Router::default(),
                closing: &Closing::default(),
            };
            let result = pipeline
                .compile(
                    vec![],
                    vec!["probe".into()],
                    vec!["audit".into()],
                    |_, _| panic!("unexpected route"),
                )
                .unwrap();
            assert_eq!(
                result
                    .lines
                    .iter()
                    .filter(|s| s.as_str() == "probe")
                    .count(),
                1
            );
            assert_eq!(result.report, ["audit"]);
            assert_eq!(
                result
                    .lines
                    .iter()
                    .any(|s| s.contains("void UMS_AutoPrepare(")),
                expanded
            );
        }
    }
}
