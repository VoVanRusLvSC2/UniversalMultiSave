//! Construct only missing or stale generations. Sibling repair invalidates
//! the suffix after the first missing layer to preserve draw and hit order.
use super::{borrowed_guard, indexed, Creator, Output, Row, Widget};
use crate::keys::binding_key;

fn argument(arg: &str) -> &str {
    match arg {
        "@offsetX" => r#"UMS_LoadInt(k+"surfx")"#,
        "@offsetY" => r#"UMS_LoadInt(k+"surfy")"#,
        "@artwork" => "UMSL48_Artwork(k)",
        "@caption" => "UMSL48_Caption(k)",
        "@tint" => "UMSL48_Tint(k)",
        _ => arg,
    }
}

fn indexed_repair(
    (first, last): (bool, bool),
    owner: &str,
    recipe: &mut String,
    create: &mut String,
) {
    let marker = format!("\"UMS49.repair.\"+{owner}");
    let dirty = format!("DataTableValueExists(true,{marker})");
    let clear = format!("if ({dirty}) {{ DataTableValueRemove(true,{marker}); }}");
    let prefix = if first {
        clear.clone()
    } else {
        galaxy!("SiblingRepair49").replace("@dirty", &dirty)
    };
    recipe.insert_str(0, &format!("{prefix}\n"));
    if last {
        recipe.push('\n');
        recipe.push_str(&clear);
    } else {
        create.push_str(&format!(" if (UMSL47_Owns(k,true,@field) && @verified) {{ DataTableSetBool(true,{marker},true); }} else {{ {clear} }}"));
    }
}

impl Widget {
    fn template(&self, row: &Row, replay: bool) -> String {
        let save = row.save();
        let mut recipe = if save {
            galaxy!("CaptureWidget")
        } else {
            galaxy!("RebuildWidget")
        }
        .to_owned();
        if self.window {
            if save {
                recipe.insert_str(0, "UMSF49_SaveEmptyWindow(k,@field); ");
            } else {
                recipe = recipe.replace("@field=0;", "@field=UMSF49_EmptyWindow(k);");
            }
        }
        if replay {
            recipe=recipe.replace(r#"UMS_SaveBool(k+"UILive",false);"#,r#"UMS_SaveBool(k+"WasZero49",@field==0); UMS_SaveBool(k+"UILive",false);"#)
                .replace("@field=0;",r#"if (UMS_LoadBool(k+"WasZero49")) { @field=0; } else { @field=c_invalidDialogControlId; }"#);
        }
        if self.layered {
            let prefix = if save {
                galaxy!("LayerCapture50")
            } else {
                galaxy!("LayerRestore50")
            };
            recipe.insert_str(0, &prefix.replace("@id", &binding_key(&row.path, "Dialog")));
        }
        if !save {
            for (child, low, high) in &self.borrowed {
                recipe.insert_str(0, &borrowed_guard(child, *low, *high));
            }
        }
        recipe
    }

    pub(super) fn render(
        &self,
        row: &Row,
        key: &str,
        creator: &Creator,
        replay: bool,
        mut stmt: String,
        out: &mut Output,
    ) -> Result<String, String> {
        let v = &row.field;
        let child = !self.parent.is_empty();
        let parent = if self.global {
            format!("@global@{}", self.parent)
        } else {
            self.parent.clone()
        };
        let axes = if matches!(creator, Creator::Indexed { .. }) {
            row.axes.iter().map(|(i, _)| i.clone()).collect::<Vec<_>>()
        } else {
            vec![]
        };
        let slot = if child {
            indexed(&self.parent, "Dialog", &axes)
        } else {
            "\"\"".into()
        };
        let live = if child {
            format!("UMSL47_ImageLive({v})")
        } else {
            format!("UMSL47_DialogLive({v})")
        };
        let guard = format!("UMSL47_Owns({slot},false,{parent}) && UMSL47_DialogLive({parent})");
        let verified = if child {
            format!("({guard} && UMSL47_ChildLive({v},{parent}))")
        } else {
            live.clone()
        };
        let release = if child {
            format!("UMSL47_ForgetControl({v}); UMSL47_DialogControlDestroy({v});")
        } else {
            format!("UMSL47_DialogDestroy({v});")
        };
        let replay = replay && matches!(creator, Creator::Loop { .. } | Creator::Layers { .. });
        let mut recipe = self.template(row, replay);
        let mut create = if row.save() {
            self.preflight(row, key, creator, &slot, out);
            stmt.insert_str(0, &self.capture(row, key, creator, &parent, &verified, out));
            String::new()
        } else {
            match creator {
                Creator::Scalar => {
                    let call = format!("UMSX_Scalar{}();", row.key);
                    if child {
                        format!("if ({guard}) {{ {call} }}")
                    } else {
                        call
                    }
                }
                Creator::Indexed { function, args } => {
                    let params = args
                        .iter()
                        .map(|arg| argument(arg))
                        .collect::<Vec<_>>()
                        .join(",");
                    if child {
                        format!("if ({guard}) {{ {v}={function}({parent},{params}); if ({v}>0) {{ {v}=UMSL47_Claim(k,true,UMSL47_DialogControlLastCreated()); }} }}")
                    } else {
                        format!("{v}=DialogCreate({params}); if ({v}>0) {{ {v}=UMSL47_Claim(k,false,UMSL47_DialogLastCreated()); }}")
                    }
                }
                Creator::Loop { low, high, code } if !replay => {
                    format!("if (i0>={low} && i0<{high} && {guard}) {{ {code} }}")
                }
                Creator::Loop { .. } | Creator::Layers { .. } => String::new(),
            }
        };
        if let Some(bounds) = self.indexed_repair {
            if !child || !matches!(creator, Creator::Indexed { .. }) {
                return Err(format!("invalid sibling repair on {}", row.path));
            }
            // Only expand the repair template. Constructor parameters can
            // contain any text, including our placeholder names.
            let mut suffix = String::new();
            indexed_repair(bounds, &slot, &mut recipe, &mut suffix);
            create.push_str(&suffix.replace("@verified", &verified).replace("@field", v));
        }
        if let Some(dirty) = &self.repair {
            recipe.insert_str(0, &galaxy!("SiblingRepair49").replace("@dirty", dirty));
            create.push_str(&format!(" {dirty}=UMSL47_Owns(k,true,{v}) && {verified};"));
        }
        if !row.save() && self.reset {
            recipe.insert_str(0, galaxy!("LabelReset"));
            stmt.push_str(&format!(" UMSL47_LabelApplied(k,{v});"));
        }
        Ok(recipe
            .replace("@live", &live)
            .replace("@verified", &verified)
            .replace("@field", v)
            .replace(
                "@control",
                if row.kind == "Control" {
                    "true"
                } else {
                    "false"
                },
            )
            .replace("@release", &release)
            .replace("@restore", &stmt)
            .replace("@capture", &stmt)
            .replace("@create", &create))
    }
}
