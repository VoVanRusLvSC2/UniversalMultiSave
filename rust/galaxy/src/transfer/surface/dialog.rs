use super::{qualified, render, Output, Phase, Plan, Row};
use crate::keys::binding_key;

#[derive(Default)]
pub struct Dialog {
    pub paired: Option<String>,
    pub seat_pair: Option<(String, Vec<String>)>,
    pub window: bool,
    pub atomic: Option<Vec<String>>,
    pub once: Option<String>,
    pub image_window: bool,
    pub builder: bool,
    pub private: bool,
    pub reset: bool,
    pub art: bool,
    pub first_art: bool,
    pub builder_surface: bool,
    pub parked: bool,
    pub staged: Option<crate::transfer::builder_surfaces::records::stages::Stage>,
    pub conditional: Vec<String>,
    pub private_children: Option<Vec<String>>,
    pub panels: Vec<String>,
    pub fixed_cell: Option<(String, String)>,
    pub fixed: bool,
}

fn index(row: &Row) -> &'static str {
    if row.path.contains("[i0]") {
        "i0"
    } else {
        ""
    }
}
fn suffix(indexed: bool) -> &'static str {
    if indexed {
        r#"+"_"+IntToString(i0)"#
    } else {
        ""
    }
}

impl Dialog {
    fn pair(&self, plan: &Plan, row: &Row) -> Result<Option<String>, String> {
        let v = &row.field;
        if let Some((image, args)) = &self.seat_pair {
            let template = match row.phase {
                Phase::Save => galaxy!("PlayerImageSave"),
                Phase::Prepare => galaxy!("PlayerImagePrepare"),
                _ => {
                    let modal = args.last().ok_or("missing player panel arguments")?;
                    return Ok(Some(format!(
                        "if (!UMSF48_PlayerPanel(k,{modal},{v},true)) {{ return; }}"
                    )));
                }
            };
            return Ok(Some(render(
                template.trim(),
                &[
                    ("panel", &row.path),
                    ("image", image),
                    ("childKey", &binding_key(image, "Control")),
                    ("args", &args.join(",")),
                ],
            )));
        }
        let Some(child) = &self.paired else {
            return Ok(None);
        };
        let target = qualified(plan, child);
        let id = format!(
            r#""{}"{}"#,
            binding_key(child, "Control"),
            suffix(!index(row).is_empty())
        );
        let factory = format!("UMSX_UI{}({})", row.key, index(row));
        let template = match row.phase {
            Phase::Save => galaxy!("ImagePairCapture"),
            Phase::Prepare => galaxy!("ImagePairPrepare"),
            _ => {
                return Ok(Some(format!(
                    "if (!UMSF50_PairSurface(k,{id},{v},{target},false)) {{ return; }}"
                )))
            }
        };
        Ok(Some(render(
            template.trim(),
            &[
                ("panel", v),
                ("childKey", &id),
                ("child", &target),
                ("factory", &factory),
            ],
        )))
    }

    fn prepare(&self, row: &Row) -> String {
        let v = &row.field;
        let key = &row.key;
        let mut code = String::new();
        if self.window {
            code = format!(
                r#"if ({v}<=0 && UMS_LoadBool(k+"Live")) {{ {v}=UMSF49_ResolveWindow(k,{v}); }}"#
            );
            if self.atomic.is_some() {
                let axis = if row.axes.is_empty() { "" } else { "i0" };
                code += &format!(
                    r#" else if (!UMS_LoadBool(k+"Live") && {v}>0) {{ UMSX_Retire{key}({axis}); }}"#
                );
            }
        } else if self.image_window || self.builder {
            // A builder may create siblings beyond the saved Wait. Restore
            // just this window when its image family has a separate journal.
            let create = if self.image_window {
                format!("{v}=UMSF50_ImageWindow(k,{v});")
            } else {
                format!("UMSX_UI{key}({});", index(row))
            };
            if !self.image_window && self.art {
                code += &format!("if (!UMSF49_ArtPrepare{key}()) {{ return; }} ");
            }
            code += &format!(r#"if (UMS_LoadBool(k+"Live") && {v}<=0) {{ {create} }}"#);
            if self.image_window || self.private {
                code += &format!(
                    r#" else if (!UMS_LoadBool(k+"Live") && UMS_LoadInt(k+"Life")==1 && {v}>0) {{ UMSX_Retire{key}(); }}"#
                );
            }
            if self.reset && !self.image_window {
                code += &format!(
                    r#" if (UMS_LoadBool(k+"Live") && {v}>0) {{ UMSX_ResetSuffix{key}(); }}"#
                );
            }
        }
        code + &format!(
            r#" if (!UMS_LoadBool(k+"Live") && {v}>0) {{ DialogSetVisible({v},PlayerGroupAll(),false); }}"#
        )
    }

    fn family(&self, row: &Row, members: &[String], out: &mut Output) {
        let key = &row.key;
        let axis = row.axes.first();
        let suffix = suffix(axis.is_some());
        let parent = format!(r#""{key}"{suffix}"#);
        let live = if axis.is_some() {
            format!(r#"{parent}+"Live""#)
        } else {
            format!(r#""{key}Live""#)
        };
        if let Some(clock) = &self.once {
            out.checks.push(format!(
                r#"    if (!UMSF50_OnceWindow("{clock}")) {{ return false; }}"#
            ));
            out.code += &format!(r#" if (i0==0 && !UMSF50_OnceWindow("{clock}")) {{ return; }}"#);
        }
        if let Some((_, size)) = axis {
            out.checks.push(format!("    i0=0; while (i0<{size}) {{"));
        }
        out.checks.push(format!(
            "    if (!UMSF49_FixedCell({parent},0,UMS_LoadBool({live}),true)) {{ return false; }}"
        ));
        for member in members {
            let child = binding_key(member, "Control");
            out.checks.push(format!(
                r#"    if (!UMSF50_FamilySlot({parent},"{child}"{suffix})) {{ return false; }}"#
            ));
            if axis.is_some() {
                out.code.push(' ');
                out.code += &render(
                    galaxy!("SeatFamilyCapture50").trim(),
                    &[("parent", &row.field), ("child", member)],
                );
            }
        }
        if axis.is_some() {
            out.checks.push("    i0+=1; }".into());
        }
    }

    fn children(&self, row: &Row, code: &mut String) {
        for member in &self.conditional {
            *code += &format!(
                " if (!UMSF50_ConditionalPair(k,{},{member},{})) {{ return; }}",
                row.field,
                row.save()
            );
        }
    }

    fn capture(&self, row: &Row, pair: Option<String>, out: &mut Output) {
        let key = &row.key;
        let v = &row.field;
        out.code = format!(r#"UMS_SaveBool(k+"Live",{v}>0);"#);
        if let Some(members) = &self.atomic {
            self.family(row, members, out);
        }
        if let Some((cell, size)) = &self.fixed_cell {
            out.checks.push(format!(r#"    i0=0; while (i0<{size}) {{ if (!UMSF49_FixedCell("{key}_"+IntToString(i0),{v},i0=={cell},true)) {{ return false; }} i0+=1; }}"#));
        } else if self.fixed {
            out.checks.push(format!(
                r#"    if (!UMSF49_FixedSurface("{key}",0,true)) {{ return false; }}"#
            ));
        }
        if let Some(body) = pair {
            out.code += &body;
        }
        if let Some(members) = &self.private_children {
            if members.is_empty() {
                out.checks.push(format!(
                    r#"    if (!UMSF49_ArtRecord("{key}")) {{ return false; }}"#
                ));
                if self.art {
                    out.checks.push(format!(
                        r#"    if (!UMSF49_ArtHistory("{key}",1,0)) {{ return false; }}"#
                    ));
                }
            }
            let mut last = None;
            for member in members {
                let child = binding_key(member, "Control");
                out.checks.push(format!(
                    r#"    if (!UMSF49_PrivateRecord("{key}","{child}")) {{ return false; }}"#
                ));
                if let Some(prev) = last {
                    out.checks.push(format!(
                        r#"    if (!UMSF49_PrivateOrder("{prev}","{child}")) {{ return false; }}"#
                    ));
                }
                last = Some(child);
            }
        }
        self.children(row, &mut out.code);
        if let Some(stage) = &self.staged {
            out.code.push(' ');
            out.code += &stage.call(&row.path, 0);
            out.checks.push(format!("    {}", stage.call(&row.path, 1)));
        }
        if self.private {
            out.code += &format!(
                r#" if ({v}<=0) {{ UMS_SaveInt(k+"Life",1); }} else {{ UMS_SaveInt(k+"Life",2); }}"#
            );
            if self.art {
                out.code += " if (!UMSF49_ArtHistory(k,0,0)) { return; }";
                if self.first_art {
                    out.code += " if (!UMSF49_ArtOrder(0)) { return; }";
                }
            }
        }
    }

    fn restore(&self, row: &Row) -> String {
        let v = &row.field;
        if self.builder_surface {
            let mut code = format!("if (!UMSF50_BuilderSurface(k,{v},false)) {{ return; }}");
            if self.parked {
                code += &format!(
                    r#" if (!UMS_LoadBool(k+"Live") && {v}!=c_invalidDialogId) {{ DataTableSetString(true,"UMS.VerifyError","Future parked window "+k); return; }}"#
                );
            }
            self.children(row, &mut code);
            if let Some(stage) = &self.staged {
                code.push(' ');
                code += &stage.call(&row.path, 2);
            }
            return code;
        }
        if self.private_children.is_some() {
            let mut code = format!("if (!UMSF49_PrivateWindow(k,{v})) {{ return; }}");
            if self.art {
                code += &format!(" if (!UMSF49_ArtHistory(k,2,{v})) {{ return; }}");
                if self.first_art {
                    code += " if (!UMSF49_ArtOrder(2)) { return; }";
                }
            }
            return code;
        }
        let mut code = format!("if (!UMSF49_VerifyWindow(k,{v})) {{ return; }}");
        if let Some((cell, _)) = &self.fixed_cell {
            code += &format!(" if (!UMSF49_FixedCell(k,{v},i0=={cell},false)) {{ return; }}");
        } else if self.fixed {
            code += &format!(" if (!UMSF49_FixedSurface(k,{v},false)) {{ return; }}");
        } else if !self.window {
            return super::refresh(row, false);
        } else if self.atomic.is_some() {
            code += &format!(
                r#" if (!UMSF49_FixedCell(k,{v},UMS_LoadBool(k+"Live"),false)) {{ return; }}"#
            );
        }
        code
    }

    pub fn emit(&self, plan: &Plan, row: &Row) -> Result<Output, String> {
        let mut out = Output::default();
        let pair = self.pair(plan, row)?;
        match row.phase {
            Phase::Prepare => out.code = pair.unwrap_or_else(|| self.prepare(row)),
            Phase::Save if plan.expanded => self.capture(row, pair, &mut out),
            Phase::Restore => out.code = pair.unwrap_or_else(|| self.restore(row)),
            _ => out.code = super::refresh(row, false),
        }
        for panel in &self.panels {
            let key = binding_key(panel, "Dialog");
            let root = &row.field;
            match row.phase {
                Phase::Save => out.checks.push(format!(
                    r#"    if (!UMSF71_Link("{}",0,"{key}",0,true)) {{ return false; }}"#,
                    row.key
                )),
                Phase::Prepare => out.code = format!("UMSF71_Detach(k,{panel}); {}", out.code),
                Phase::Restore => {
                    out.code += &format!(
                        r#" if (!UMSF71_Link(k,{root},"{key}",{panel},false)) {{ return; }}"#
                    )
                }
                _ => {}
            }
        }
        Ok(out)
    }
}
