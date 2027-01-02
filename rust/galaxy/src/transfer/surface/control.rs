use super::{qualified, render, worker_image, Output, Plan, Row};
use crate::{keys::binding_key, transfer::owners::grid_key};

pub struct Frame {
    pub axes: Vec<String>,
    pub kind: String,
    pub layout: String,
}

pub enum Panel {
    Native,
    Button,
    Sized,
    Plain,
}

#[derive(Default)]
pub struct Position {
    pub absolute: bool,
    pub cursor: Option<String>,
    pub grid: Option<String>,
    pub named: Option<(String, String)>,
    pub host: Option<String>,
    pub panel: Option<(String, String)>,
    pub sample: Option<String>,
    pub fixed: Option<String>,
    pub profile: bool,
    pub owner: String,
    pub native: String,
    pub decoration: Option<&'static str>,
    pub displaced: bool,
}

#[derive(Default)]
pub struct Control {
    pub parent: Option<String>,
    pub stage: Option<String>,
    pub inherited: bool,
    pub frames: Option<Vec<Frame>>,
    pub transparent: bool,
    pub transition: bool,
    pub worker: Option<(String, String)>,
    pub journal: Option<String>,
    pub external: bool,
    pub panel: Option<(String, Panel)>,
    pub position: Option<Position>,
    pub built: Option<(String, String, String)>,
    pub anchor: Option<String>,
    pub scroll: bool,
    pub list: Option<String>,
    pub surface: Option<(String, String)>,
    pub passive: bool,
    /// Quoted localization key proven by the provider initializer.
    pub initial_caption: Option<String>,
    pub slot: Option<String>,
}

fn check(call: &str) -> String {
    format!("    if (!{call}) {{ return false; }}")
}
fn guard(call: &str) -> String {
    format!("    {}", check(call))
}
fn probe(out: &mut Output, head: &str) -> String {
    out.checks.push(guard(&format!("{head}1)")));
    out.readback.push(check(&format!("{head}2)")));
    format!("if (!{head}0)) {{ return; }}")
}

impl Control {
    pub fn prepare(&self, plan: &Plan, row: &Row) -> Output {
        let v = &row.field;
        let path = &row.path;
        let mut out = Output::default();
        let mut stmt = format!("if ({v}>0) {{ UMSX_Control(k,{v},false); }}");
        if let Some(parent) = &self.parent {
            let parent = qualified(plan, parent);
            let factory = format!("UMSX_Child{}", row.key);
            let verify = self
                .stage
                .as_ref()
                .map(|name| {
                    let mut suffix = name.trim_start_matches("staged_").to_ascii_lowercase();
                    if let Some(first) = suffix.get_mut(..1) {
                        first.make_ascii_uppercase();
                    }
                    format!(" UMSX_CheckStartup{suffix}47(k,{v});")
                })
                .unwrap_or_default();
            let template = galaxy!("ChildPrepare")
                .lines()
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(" ");
            stmt = render(
                &template,
                &[
                    ("child", v),
                    ("parent", &parent),
                    ("factory", &factory),
                    ("restore", &stmt),
                    ("verify", &verify),
                ],
            );
            if self.inherited {
                stmt = format!(
                    r#"{v}=UMSF49_ResetLabel(k,{v},{parent}); if (DataTableGetString(true,"UMS.VerifyError")!="") {{ return; }} {stmt}"#
                );
            }
        }
        if let Some(recipe) = &self.worker {
            stmt = worker_image(v, recipe, None);
        }
        if let Some(frames) = &self.frames {
            if self.transparent {
                stmt = format!("UMSF49_RestoreTransparent(k,{v});");
                out.report.push(format!(
                    "TransparentLayout49\tControl\t{path}\tInherited zero opacity"
                ));
            }
            let mut cases = Vec::new();
            for Frame { axes, kind, layout } in frames {
                let condition = axes
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| *a != "*")
                    .map(|(i, a)| format!("i{i}=={a}"))
                    .collect::<Vec<_>>()
                    .join(" && ");
                // A stale positive ID can belong to a different stock frame.
                let xml = format!(r#""UMS.xml."+IntToString({v})"#);
                let body=format!("if ({v}<=0 || !DataTableValueExists(true,{xml}) || DataTableGetString(true,{xml})!={layout}) {{ {v}=UMSX_DialogControlHookupStandard({kind},{layout}); }}");
                cases.push(if condition.is_empty() {
                    body
                } else {
                    format!("if ({condition}) {{ {body} }}")
                });
                out.report.push(format!(
                    "LayoutBinding\t{kind}\t{path}\t{condition} {layout}"
                ));
            }
            if let Some(literal) = &self.initial_caption {
                stmt.push_str(&format!(" libNtve_gf_SetDialogItemText({v},StringExternal({literal}),PlayerGroupAll());"));
            }
            stmt = format!(
                r#"if (UMS_LoadBool(k+"Live")) {{ {} if ({v}<=0) {{ DataTableSetString(true,"UMS.VerifyError","Layout binding missing "+k); }} else {{ {stmt} }} }} else {{ {v}=c_invalidDialogControlId; }}"#,
                cases.join(" ")
            );
        }
        out.code = stmt;
        out
    }

    fn verify_position(
        &self,
        pos: &Position,
        plan: &Plan,
        row: &Row,
        key_line: &str,
        out: &mut Output,
    ) -> Result<(), String> {
        let v = &row.field;
        let key = &row.key;
        let q = |p: &str| qualified(plan, p);
        let id = |p: &str| binding_key(p, "Control");
        let lines = &mut out.readback;
        for (i, size) in &row.axes {
            lines.push(format!("    {i}=0; while ({i}<{size}) {{"));
        }
        lines.push(key_line.into());
        if let Some(parent) = &self.parent {
            lines.push(check(&format!(
                "UMSF48_CheckChildBinding(k,{v},{})",
                q(parent)
            )));
        }
        if pos.absolute {
            lines.push(format!("    UMSX_CheckStockLayout47(k,{v},true);"));
        } else {
            lines.push(format!("    UMSX_CheckStock47(k,{v});"));
        }
        if let Some(cursor) = &pos.cursor {
            lines.push(check(&format!(
                r#"UMSF49_CursorOwner(k,"{}",{v},{},2)"#,
                binding_key(cursor, "Dialog"),
                q(cursor)
            )));
        }
        if let Some((native, parent, codec)) = &self.built {
            lines.push(check(&format!(
                "UMSF49_Built(k,{v},{},{native},false,{})",
                q(parent),
                codec == "Raw48"
            )));
            if let Some(s) = &pos.grid {
                lines.push(check(&format!(
                    "UMSF49_GridAnchor(k,{},{s},false)",
                    grid_key(s)?
                )));
            }
            if let Some(s) = &self.anchor {
                lines.push(check(&format!(
                    r#"UMSF49_BuilderAnchor(k,"{}",{},false)"#,
                    id(s),
                    q(s)
                )));
            }
        }
        if let Some((s, limit)) = &pos.named {
            lines.push(check(&format!(
                "UMSF49_NamedAnchor(k,{},{v},false,i0<{limit})",
                grid_key(s)?
            )));
        }
        let owner = q(&pos.owner);
        let native = &pos.native;
        if pos.profile {
            if let Some(meter) = &pos.fixed {
                lines.push(check(&format!("UMSF50_FixedMeter(k,{v},i0,{meter},false)")));
            }
            let method = if native == "c_triggerControlTypeProgressBar" {
                "UMSF50_Meter"
            } else {
                "UMSF49_GraphControl"
            };
            lines.push(check(&format!("{method}(k,{v},{owner},{native},false)")));
        }
        if let Some(host) = &pos.host {
            let target = id(host);
            out.checks.push(guard(&format!(
                r#"UMSF49_CheckSibling("{key}","{target}",0,true,true)"#
            )));
            lines.push(check(&format!(
                r#"UMSF49_CheckSibling(k,"{target}",{},false,true)"#,
                q(host)
            )));
        }
        if let Some((panel, layout)) = &pos.panel {
            lines.push(check(&format!(
                r#"UMSF49_PanelAnchor(k,"{}",{panel},{layout},false)"#,
                id(panel)
            )));
        }
        if let Some(sample) = &pos.sample {
            if let Some(parent) = &self.parent {
                if sample != "32768"
                    || !row.axes.is_empty()
                    || !matches!(&self.built,
                    Some((ty,owner,codec)) if ty=="c_triggerControlTypeImage" && owner==parent && codec=="Child")
                {
                    return Err(format!("Invalid direct sample {}", row.path));
                }
                out.code.insert_str(
                    0,
                    &format!("if (!UMSF66_ActiveImage(k,{v},0)) {{ return; }} "),
                );
                out.checks.push(key_line.into());
                out.checks.push(guard("UMSF66_ActiveImage(k,0,1)"));
                lines.push(check(&format!("UMSF66_ActiveImage(k,{v},2)")));
            } else {
                lines.push(check(&format!(
                    "UMSF49_SampleRecord(k,{v},{native},{sample},false)"
                )));
            }
        }
        if let Some(guard) = pos.decoration {
            lines.push(check(&format!("{guard}(k,{v},{owner},{native},false)")));
        }
        if pos.displaced {
            lines.push("    UMSF48_CheckPreviousLayout(k);".into());
            if pos.profile {
                lines.push(check(&format!(
                    "UMSF49_GraphHistory(k,{owner},{native},false)"
                )));
            }
        }
        for (i, _) in row.axes.iter().rev() {
            lines.push(format!("    {i}+=1; }}"));
        }
        Ok(())
    }

    fn capture_child(&self, plan: &Plan, row: &Row, parent: &str, out: &mut Output) {
        let key = &row.key;
        let v = &row.field;
        let parent_key = binding_key(parent, "Dialog");
        out.checks.push(guard(&format!(
            r#"UMSF48_CheckChildRecord("{key}","{parent_key}")"#
        )));
        // A missing scroll marker is corruption. There is no legacy encoding.
        if self.scroll {
            out.checks.push(format!(r#"        if (UMS_LoadInt("{key}Child")==0) {{ DataTableSetString(true,"UMS.Block","Missing scroll state {key}"); return false; }}"#));
        }
        if let Some((native, _, _)) = &self.built {
            out.checks.push(guard(&format!(
                r#"UMSF49_Built("{key}",0,0,{native},true,false)"#
            )));
            if let Some(s) = &self.anchor {
                out.checks.push(guard(&format!(
                    r#"UMSF49_BuilderAnchor("{key}","{}",0,true)"#,
                    binding_key(s, "Control")
                )));
            }
        }
        out.report
            .push(format!("ChildPresence48\tControl\t{}\t{parent}", row.path));
        if let Some(native) = &self.list {
            out.code.insert_str(
                0,
                &format!("if ({v}>0) {{ UMSF50_ListCapture(k,{v},{native}); }} "),
            );
        }
        let parent = qualified(plan, parent);
        out.code.insert_str(0,&format!(r#"if ({v}>0 && ({parent}<=0 || DialogControlGetDialog({v})!={parent})) {{ DataTableSetString(true,"UMS.Block","Control parent mismatch "+k); return; }} if ({v}>0) {{ UMS_SaveInt(k+"Child",2); }} else {{ UMS_SaveInt(k+"Child",1); }} "#));
    }

    pub fn capture(&self, plan: &Plan, row: &Row, key_line: &str) -> Result<Output, String> {
        let mut out = Output::default();
        let v = &row.field;
        let path = &row.path;
        let key = &row.key;
        let external = || {
            self.frames
                .as_ref()
                .and_then(|f| f.first())
                .ok_or_else(|| format!("missing layout for {path}"))
        };
        out.code = format!("if ({v}>0) {{ UMSX_Control(k,{v},true); }}");
        if let Some(head) = &self.journal {
            out.code
                .insert_str(0, &format!("if (!{head}0)) {{ return; }} "));
        }
        if self.external {
            let Frame { kind, layout, .. } = external()?;
            out.code = format!("if (!UMSF49_SaveLayout(k,{v},{kind},{layout})) {{ return; }}");
            out.report
                .push(format!("ExternalLayout49\t{kind}\t{path}\t{layout}"));
        }
        let panel = self.panel.as_ref().map(|(layout, kind)| {
            let method = match kind {
                Panel::Button => "UMSF49_ButtonState",
                Panel::Native => "UMSF50_NativePanel",
                Panel::Sized => "UMSF49_SizedPanel",
                Panel::Plain => "UMSF48_PanelState",
            };
            probe(&mut out, &format!(r#"{method}("{key}",{v},{layout},"#))
        });
        if let Some(pos) = &self.position {
            self.verify_position(pos, plan, row, key_line, &mut out)?;
            let sample = if pos.absolute {
                format!("UMSX_StockLayout47({v},true);")
            } else {
                format!("UMSX_StockPosition47({v});")
            };
            out.code
                .insert_str(0, &format!("if ({v}>0) {{ {sample} }} "));
        }
        if let Some(parent) = &self.parent {
            self.capture_child(plan, row, parent, &mut out);
        }
        if self.frames.is_some() || self.worker.is_some() {
            out.code
                .insert_str(0, &format!(r#"UMS_SaveBool(k+"Live",{v}>0); "#));
            if let Some((layout, mode)) = &self.surface {
                let capture = probe(
                    &mut out,
                    &format!(r#"UMSF50_PanelSurface("{key}",{v},{layout},{mode},"#),
                );
                out.code.insert_str(0, &(capture + " "));
            }
            if self.transition {
                if !self.transparent || !self.external || self.passive {
                    return Err(format!("Missing exclusive XML transition for {path}"));
                }
                let Frame { kind, layout, .. } = external()?;
                let capture = probe(
                    &mut out,
                    &format!(r#"UMSF50_Opacity("{key}",{v},{kind},{layout},"#),
                );
                out.code.push(' ');
                out.code += &capture;
            }
            if let Some(literal) = &self.initial_caption {
                if !self.passive
                    || !self.external
                    || external()?.kind != "c_triggerControlTypeLabel"
                {
                    return Err(format!("Missing immutable label binding for {path}"));
                }
                out.report
                    .push(format!("InitialCaption69\tControl\t{path}\t{literal}"));
            }
            if self.passive {
                let Frame { kind, layout, .. } = external()?;
                let capture = probe(
                    &mut out,
                    &format!(r#"UMSF49_PassiveLayout("{key}",{v},{kind},{layout},"#),
                );
                out.code.push(' ');
                out.code += &capture;
                out.report
                    .push(format!("PassiveLayout49\t{kind}\t{path}\t{layout}"));
            }
        }
        if let Some(capture) = panel {
            out.code.insert_str(0, &(capture + " "));
        }
        if let Some(method) = &self.slot {
            out.code
                .insert_str(0, &format!("if (!{method}(k,{v},i0,0)) {{ return; }} "));
        }
        if let Some(recipe) = &self.worker {
            out.code = worker_image(v, recipe, Some(&out.code));
        }
        Ok(out)
    }
}
