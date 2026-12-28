//! Shared dialogs and controls have one live handle but a seat mask per alias.
//! The bank preflight, transfer and readback all use the same factory evidence.
use crate::keys::binding_key;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pass {
    Refresh,
    Save,
    Check,
    Prepare,
    Restore,
    Readback,
}
use Pass::*;

impl Pass {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "Refresh" => Ok(Refresh),
            "Save" => Ok(Save),
            "Check" => Ok(Check),
            "Prepare" => Ok(Prepare),
            "Restore" => Ok(Restore),
            "Readback" => Ok(Readback),
            _ => Err(format!("unknown shared widget phase {name}")),
        }
    }

    fn window_phase(self) -> Option<u8> {
        match self {
            Save => Some(0),
            Check => Some(1),
            Prepare => Some(2),
            Restore => Some(3),
            _ => None,
        }
    }
}

#[derive(Default, Debug)]
pub struct Factory {
    pub dependency: String,
    pub decorate: bool,
    pub retired: Option<String>,
    pub release: bool,
}

#[derive(Default, Debug)]
pub enum Stock {
    #[default]
    None,
    Label,
    CheckBox,
    Button,
    Edit,
    Caption {
        active: bool,
    },
    Artwork {
        kind: String,
        derived: bool,
    },
    List(String),
}

#[derive(Default, Debug)]
pub struct Shared {
    pub factory: Option<Factory>,
    pub host: bool,
    pub window: bool,
    pub owner: bool,
    pub stock: Stock,
}

fn bounds(width: usize) -> Result<String, String> {
    // Galaxy uses signed 32-bit integers. Keep the high bit free, including
    // for the sentinel encoding mask + 1 in Slots47.
    if !(1..=30).contains(&width) {
        return Err(format!("invalid shared UI width {width}"));
    }
    Ok((1u32 << width).to_string())
}

pub fn window_validator(path: &str, width: usize) -> Result<String, String> {
    let mut template = galaxy!("SharedWindow49").to_owned();
    if width == 1 && !path.ends_with("[i0]") {
        template = template.replace("@root[slot]", "@root");
    }
    Ok(template
        .replace("@key", &binding_key(path, "Dialog"))
        .replace("@width", &width.to_string())
        .replace("@limit", &bounds(width)?)
        .replace("@root", path.strip_suffix("[i0]").unwrap_or(path)))
}

impl Stock {
    fn apply(&self, pass: Pass, mut code: String) -> String {
        if matches!(self, Self::None) {
            return code;
        }
        match pass {
            Save => {
                let mut capture = String::from("if (p>0) { ");
                if matches!(self, Self::Caption { .. }) {
                    capture.push_str("UMSF50_CaptureSeatCaption(k,p); ");
                }
                capture.push_str("UMSX_StockPosition47(p); }\n    ");
                if let Self::List(kind) = self {
                    capture.push_str(&format!(
                        "if (p>0) {{ UMSF50_ListCapture(k,p,{kind}); }}\n    "
                    ));
                }
                capture.push_str("@capture");
                code = code.replace("@capture", &capture);
            }
            Check => code.push_str(galaxy!("SharedLabelCheck49")),
            Readback => code = galaxy!("SharedLabelRead49").to_owned(),
            _ => {}
        }
        let artwork;
        let (reader, title) = match self {
            Self::None | Self::Label => return code,
            Self::CheckBox => ("UMSF49_SharedCheck", "checkbox"),
            Self::Button => ("UMSF49_SharedButton", "button"),
            Self::Edit => ("UMSF49_SharedEdit", "label"),
            Self::List(_) => ("UMSF50_List@key", "list"),
            Self::Artwork { kind, derived } => {
                artwork = if *derived && kind == "Image" {
                    "UMSF50_OverlayImage".to_string()
                } else {
                    format!("UMSF49_Artwork{kind}")
                };
                (artwork.as_str(), "label")
            }
            Self::Caption { active } => {
                if *active {
                    // A change of local seat must use the same projection in
                    // validation, alias installation and readback.
                    let mapped = r#"UMSF50_CaptionMask(UMS_LoadInt(k+"Slots47")-1,UMS_LoadInt(k+"Seats48"),@size)"#;
                    code = match pass {
                        Prepare => code.replace(
                            r#"mask=UMS_LoadInt(k+"Slots47")-1;"#,
                            &format!("mask={mapped};"),
                        ),
                        Readback => code.replace(
                            r#"mask+1!=UMS_LoadInt(k+"Slots47")"#,
                            &format!("mask!={mapped}"),
                        ),
                        Check => {
                            code.replace("mask>=@limit", &format!("mask>=@limit || {mapped}<0"))
                        }
                        _ => code,
                    };
                }
                ("UMSF50_SeatCaption", "label")
            }
        };
        code.replace("UMSF49_SharedLabel(", &format!("{reader}("))
            .replace("Shared label", &format!("Shared {title}"))
    }
}

impl Shared {
    fn prepare(&self, control: bool) -> String {
        let template = galaxy!("SharedUIPrepare");
        let Some(f) = &self.factory else {
            return template.into();
        };
        let (head, tail) = template.split_once('\n').expect("mask declaration");
        let mut code = String::from(head);
        if let Some(retired) = &f.retired {
            code.push_str(&format!("\n    if (mask==0 && p>0) {{ {retired}=p; }}"));
        }
        code.push('\n');
        if f.decorate {
            code.push_str(galaxy!("SharedUIDecorate"));
        }
        code.push_str(if control {
            galaxy!("SharedUIBind")
        } else {
            galaxy!("SharedUIWindow")
        });
        if f.release
            || matches!(
                self.stock,
                Stock::Artwork { .. } | Stock::Caption { .. } | Stock::Edit | Stock::List(_)
            )
        {
            code.push_str(galaxy!("SharedArtworkRelease49"));
        }
        code.push_str(tail);
        code
    }

    pub fn emit(
        &self,
        path: &str,
        kind: &str,
        width: Option<usize>,
        pass: Pass,
        track: bool,
    ) -> Result<String, String> {
        let size = width.unwrap_or(1);
        let limit = bounds(size)?;
        let handle = path.strip_suffix("[i0]").unwrap_or(path);
        let control = kind == "Control";
        if !control && kind != "Dialog" {
            return Err(format!("unexpected shared widget kind {kind}"));
        }
        let mut code = match pass {
            Restore if !self.window => return Ok(String::new()),
            Restore | Readback => String::new(),
            Save => galaxy!("SharedUISave").into(),
            Check => match &self.factory {
                Some(f) => galaxy!("SharedUIFactoryCheck").replace("@dependency", &f.dependency),
                None => galaxy!("SharedUICheck").into(),
            },
            Prepare => self.prepare(control),
            Refresh => galaxy!("RefreshUI")
                .replace("@field", "p")
                .replace(
                    "@track",
                    if track && control {
                        " UMSW_Track(k,p);"
                    } else {
                        ""
                    },
                )
                .split_inclusive('\n')
                .map(|line| {
                    if line.trim().is_empty() {
                        line.into()
                    } else {
                        format!("    {line}")
                    }
                })
                .collect(),
        };
        if let Some(n) = pass.window_phase().filter(|_| self.window) {
            code.push_str(&format!(
                "\n    if (!UMSF49_SharedWindow@key({n},p,mask)) {{ return; }}"
            ));
        }
        let mut body = String::new();
        if self.host {
            let assign = if pass == Check {
                String::new()
            } else {
                format!("    {handle}[0]=p;")
            };
            body.push_str(&galaxy!("SharedUIBindHost").replace("@assign", &assign));
        }
        if self.host && pass == Check {
            body.push_str("    k=\"@key\";");
        } else {
            body.push_str(galaxy!("SharedUIScan"));
        }
        if self.owner && matches!(pass, Save | Check) {
            body.push('\n');
            body.push_str(galaxy!("SharedUIOwnerCheck"));
        }
        body.push('\n');
        body.push_str(&self.stock.apply(pass, code));
        if width.is_none() {
            body = body.replace("@root[i0]", handle);
        }
        body = body
            .replace("@key", &binding_key(path, kind))
            .replace("@root", handle)
            .replace("@size", &size.to_string())
            .replace("@limit", &limit)
            .replace("@kind", kind)
            .replace("@prefix", if control { "Control" } else { "" })
            .replace(
                "@error",
                if matches!(pass, Prepare | Readback | Restore) {
                    "UMS.VerifyError"
                } else {
                    "UMS.Block"
                },
            )
            .replace(
                "@capture",
                if control {
                    "if (p>0) { UMSX_Control(k,p,true); }"
                } else {
                    ""
                },
            )
            .replace(
                "@apply",
                if control {
                    "UMSX_Control(k,p,false);"
                } else {
                    ""
                },
            );
        body.truncate(body.trim_end().len());
        if matches!(pass, Check | Readback) {
            body = body.replace("return;", "return false;");
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seat_aliases_share_one_projection_across_passes() {
        let s = Shared {
            stock: Stock::Caption { active: true },
            factory: Some(Factory::default()),
            owner: true,
            ..Default::default()
        };
        for pass in [Check, Prepare, Readback] {
            let code = s
                .emit("items[i0]", "Control", Some(30), pass, true)
                .unwrap();
            assert!(code.contains("UMSF50_CaptionMask("));
            assert!(!code.contains('@'));
            if pass != Prepare {
                assert!(!code.contains("return;"));
            }
        }
        let save = s
            .emit("items[i0]", "Control", Some(30), Save, true)
            .unwrap();
        assert_eq!(save.matches("UMSF50_CaptureSeatCaption(").count(), 1);
        assert!(save.contains("UMSX_Control(k,p,true)"));
        assert!(s
            .emit("items[i0]", "Control", Some(31), Save, true)
            .is_err());
    }
    #[test]
    fn scalar_host_preflight_never_writes_aliases() {
        let s = Shared {
            window: true,
            host: true,
            factory: Some(Factory::default()),
            ..Default::default()
        };
        let check = s.emit("window", "Dialog", None, Check, false).unwrap();
        assert!(!check.contains("window[0]="));
        assert!(check.contains("UMSF47_Probe"));
        assert!(s
            .emit("window", "Dialog", None, Restore, false)
            .unwrap()
            .contains("(3,p,mask)"));
        assert!(!window_validator("window", 1)
            .unwrap()
            .contains("window[slot]"));
    }
}
