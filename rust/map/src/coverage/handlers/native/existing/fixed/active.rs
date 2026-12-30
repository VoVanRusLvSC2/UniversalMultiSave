//! One physical surface for a group of live player aliases. Every alias
//! still has its own existing-widget generation and occupancy witness.
use super::{
    proof::Group, surface, BTreeMap, Existing, Output, Phase, Pipeline, Program, Row, Schedule,
};
use ums_galaxy::{keys::binding_key, transfer::pipeline::Field};

pub(in super::super) struct Active {
    lead: String,
    window: String,
    button: String,
    seats: usize,
    slots: BTreeMap<usize, &'static str>,
    selector: String,
}

impl Existing {
    pub(super) fn bind_group(
        &mut self,
        group: Group,
        schedule: &Schedule,
        available: impl Fn(&str) -> bool,
    ) {
        let window = format!("{}[i0]", group.window);
        let button = format!("{}[i0]", group.button);
        let width = |path: &str| -> Option<usize> {
            let mut fields = schedule.fields.iter().filter(|f| f.path == path);
            let field = fields.next()?;
            let kind = if path == window { "Dialog" } else { "Control" };
            if fields.next().is_some()
                || field.kind != kind
                || self.kind(path) != Some(kind)
                || self.static_children.contains_key(path)
                || self.active.contains_key(path)
                || schedule.branches.contains_key(path)
                || !available(path)
            {
                return None;
            }
            match field.axes.as_slice() {
                [] if !path.contains('[') => Some(1),
                [(i, n)] if i == "i0" && path.ends_with("[i0]") => n.parse().ok(),
                _ => None,
            }
        };
        let Some(seats) = width(&window) else { return };
        if !(17..=32).contains(&seats)
            || width(&button) != Some(seats)
            || group.slots.iter().any(|(path, cells)| {
                width(path).is_none_or(|size| cells.is_empty() || cells.keys().any(|i| *i >= size))
            })
        {
            return;
        }
        let lead = format!("UMSF51_Lead{}", binding_key(&window, "Dialog"));
        let mut entries = group.slots;
        entries.insert(window, BTreeMap::new());
        entries.insert(button, BTreeMap::new());
        for (path, slots) in entries {
            let selector = format!("UMSF51_Kind{}", binding_key(&path, "Control"));
            self.active.insert(
                path,
                Active {
                    window: group.window.clone(),
                    button: group.button.clone(),
                    seats,
                    lead: lead.clone(),
                    slots,
                    selector,
                },
            );
        }
    }
    pub(super) fn verify_group(
        &self,
        f: &Field,
        pipeline: &Pipeline<'_>,
        program: &Program,
    ) -> Result<(), String> {
        for phase in [Phase::Refresh, Phase::Save, Phase::Prepare, Phase::Restore] {
            if phase == Phase::Restore && f.kind == "Control" {
                continue;
            }
            let row = pipeline.plan.row(&f.path, &f.kind, f.axes.clone(), phase)?;
            let expected = self.step(pipeline.plan, &row, pipeline.setup.index_controls)?;
            if !program.confirms(pipeline, &row, &expected)?
                || phase == Phase::Save && !program.unique_guards(&expected)
            {
                return Err(format!("Incomplete active UI {phase:?} for {}", f.path));
            }
        }
        Ok(())
    }
}

impl Active {
    pub(in super::super) fn install(&self, lines: &mut Vec<String>) {
        let window = &self.window;
        let button = &self.button;
        let lead = &self.lead;
        let seats = self.seats;
        for source in [
            include_str!("../../../../../../../../src/ums_scenario/galaxy/StockPosition.galaxy"),
            include_str!("../../../../../../../../src/ums_scenario/galaxy/GraphControl49.galaxy"),
            include_str!("../../../../../../../../src/ums_scenario/galaxy/ActiveChild51.galaxy"),
        ] {
            super::super::super::install_helper(lines, source);
        }
        // Never index either array with a failed lookup. A saved roster cannot
        // be inferred by calling PlayerGroupActive again after someone has left.
        let helper = format!(
            r#"int {lead}() {{
    int seat=0;
    int first=-1;
    while (seat<{seats}) {{
        if ({window}[seat]==c_invalidDialogId) {{
            if ({button}[seat]!=c_invalidDialogControlId) {{ return -1; }}
        }}
        else {{
            if ({window}[seat]<=0 || {button}[seat]<=0) {{ return -1; }}
            if (first<0) {{ first=seat; }}
            if ({window}[seat]!={window}[first] || {button}[seat]!={button}[first]) {{ return -1; }}
        }}
        seat+=1;
    }}
    return first;
}}
int {lead}Owner() {{
    int first={lead}();
    if (first<0) {{ return 0; }}
    return {window}[first];
}}"#
        );
        super::super::super::install_helper(lines, &helper);
        if !self.slots.is_empty() {
            let cases = self
                .slots
                .iter()
                .map(|(i, k)| format!("    if (index=={i}) {{ return {k}; }}"))
                .collect::<Vec<_>>()
                .join("\n");
            lines.push(format!(
                "int {}(int index) {{\n{cases}\n    return -1;\n}}",
                self.selector
            ));
        }
    }
    pub(in super::super) fn step(&self, row: &Row, index: bool) -> Result<Output, String> {
        let mut out = Output::default();
        let id = &row.field;
        let control = row.kind == "Control";
        let lead = &self.lead;
        let alias = self.slots.is_empty();
        let one = |body: String| {
            if alias {
                format!("if (i0=={lead}()) {{ {body} }}")
            } else {
                body
            }
        };
        let slot = if alias {
            "c_triggerControlTypeButton".to_owned()
        } else {
            format!(
                "{}({})",
                self.selector,
                if row.axes.is_empty() { "0" } else { "i0" }
            )
        };
        let guard = |phase: u8, fail: &str| {
            let err = if phase == 2 {
                "UMS.VerifyError"
            } else {
                "UMS.Block"
            };
            let mut code = format!(
                r#"if ({lead}()<0) {{ DataTableSetString(true,"{err}","Invalid active aliases "+k); {fail} }} if (!UMSF50_Existing(k,{id},{control},{phase})) {{ {fail} }}"#
            );
            if control {
                code += &one(format!(
                    " if (!UMSF51_ActiveChild(k,{id},{lead}Owner(),{slot},{phase})) {{ {fail} }}"
                ));
            } else if phase != 0 {
                code += &one(format!(
                    " if (!UMSF49_FixedCell(k,{id},true,{})) {{ {fail} }}",
                    phase == 1
                ));
            }
            code
        };

        match row.phase {
            Phase::Refresh => {
                out.code = one(surface::refresh(row, index));
                if !control {
                    out.code += &format!(" UMSF50_ExistingWindow(k,{id},false);");
                }
            }
            Phase::Save => {
                out.code = guard(0, "return;");
                let capture = if control {
                    format!(
                        "if ({id}>0) {{ UMSX_StockPosition47({id}); UMSX_Control(k,{id},true); }}"
                    )
                } else {
                    format!(r#"UMS_SaveBool(k+"Live",{id}>0);"#)
                };
                out.code += &one(capture);
                for (phase, dest) in [(1, &mut out.checks), (2, &mut out.readback)] {
                    let mut code = guard(phase, "return false;");
                    if phase == 2 && control {
                        code += &one(format!("UMSX_CheckStock47(k,{id});"));
                    }
                    dest.extend(row.begin());
                    dest.extend(row.finish(&code)?);
                }
                if control {
                    out.report
                        .push(format!("StockPosition\tControl\t{}", row.path));
                }
                let roster = self
                    .slots
                    .iter()
                    .map(|(i, k)| format!("{i}={k}"))
                    .collect::<Vec<_>>()
                    .join(",");
                out.report.push(format!(
                    "ActiveGroup51\t{}\t{}\t{}\t{}\t{}\t{roster}",
                    row.kind, row.path, self.window, self.button, self.seats
                ));
                let detail = "Startup active-player group. Alias identity, occupancy, parent, subscriptions and mapped properties checked.";
                out.report
                    .push(format!("Supported\t{}\t{}\t{detail}", row.kind, row.path));
            }
            Phase::Prepare => {
                out.code = format!("if (!UMSF50_Existing(k,{id},{control},2)) {{ return; }}");
                if control {
                    out.code += &one(format!("if ({id}>0) {{ UMSX_Control(k,{id},false); }}"));
                }
            }
            Phase::Restore if !control => {
                out.code = one(format!(
                    "if (!UMSF49_VerifyWindow(k,{id}) || !UMSF49_FixedCell(k,{id},true,false)) {{ return; }}"
                ));
            }
            Phase::Restore => {}
        }
        Ok(out)
    }
}
