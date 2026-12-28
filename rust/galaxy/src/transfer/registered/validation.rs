//! Preflight bank data before world mutation, then read back the same slots.
//! Constructor markers are whole typed arguments, never substrings of literals.
use super::{scoped, variant_guard, Creator, Output, Row, Widget};
use crate::keys::binding_key;

fn required(args: &[String], private_image: bool) -> String {
    let has = |marker: &str| args.iter().any(|a| a == marker);
    let mut tests = vec![];
    if private_image || has("@artwork") {
        tests.push("!UMSL48_HasArtwork(k)");
    }
    if has("@caption") {
        tests.push("!UMSL48_HasCaption(k)");
    }
    if has("@tint") {
        tests.push("!UMSL48_HasTint(k)");
    }
    if has("@offsetX") || has("@offsetY") {
        tests.push("!UMSL48_HasOffsets(k)");
    }
    if tests.is_empty() {
        return String::new();
    }
    format!("if (UMS_LoadInt(k+\"Slot47\")==2 && ({})) {{ DataTableSetString(true,\"UMS.Block\",\"Missing UI constructor data \"+k); return false; }}",tests.join(" || "))
}

impl Creator {
    fn membership(&self, parent: &str) -> String {
        match self {
            Self::Layers { low, high, columns } => {
                let mut range = format!("i0>={low} && i0<{high}");
                if !columns.is_empty() {
                    let terms = columns
                        .iter()
                        .map(|j| format!("i1=={j}"))
                        .collect::<Vec<_>>();
                    range.push_str(&format!(" && ({})", terms.join(" || ")));
                }
                galaxy!("LayerCheck50")
                    .replace("@inRange", &range)
                    .replace("@parent", &binding_key(parent, "Dialog"))
            }
            Self::Loop { low, high, .. } => galaxy!("LoopRange50")
                .replace("@low", &low.to_string())
                .replace("@high", &high.to_string()),
            _ => String::new(),
        }
    }
}

impl Widget {
    pub(super) fn preflight(
        &self,
        row: &Row,
        key: &str,
        creator: &Creator,
        owner_slot: &str,
        out: &mut Output,
    ) {
        let v = &row.field;
        let path = &row.path;
        let mut extra = creator.membership(&self.parent);
        if let Creator::Indexed { args, .. } = creator {
            extra.push_str(&required(args, self.private_image));
        }
        if let Some(native) = &self.native {
            extra.push_str(&format!(
                " if (!UMSF49_Registered(k,0,0,{native},true)) {{ return false; }}"
            ));
            if let Some(sample) = self.sample {
                let kind = native
                    .strip_prefix("c_triggerControlType")
                    .unwrap_or(native);
                out.report.push(format!(
                    "RegisteredSample50\tControl\t{path}\t{kind}\t{sample}"
                ));
                extra.push_str(&format!(" if (UMS_LoadInt(k+\"Slot47\")==2 && (UMS_LoadInt(k+\"Raw48\")==1 || !UMSF49_SampleRecord(k,0,{native},{sample},true))) {{ return false; }}"));
            }
        }
        if let Some(children) = &self.variants {
            extra.push_str(&variant_guard(children));
        }
        if self.window {
            extra.push_str(" if (!UMSF49_WindowSurface(k,0,true)) { return false; }");
            scoped(
                &mut out.readback,
                row,
                "    ",
                [
                    key.into(),
                    format!("    if (!UMSF49_WindowSurface(k,{v},false)) {{ return false; }}"),
                ],
            );
        }
        if let Some(host) = &self.relative {
            let id = binding_key(host, "Dialog");
            extra.push_str(&format!(
                " if (!UMSF50_RelativeHost(k,\"{id}\")) {{ return false; }}"
            ));
            out.report
                .push(format!("RelativeHost50\tDialog\t{path}\t{host}"));
        }
        if let Some(payload) = &self.payload {
            extra.push_str(&required(std::slice::from_ref(payload), false));
            out.report
                .push(format!("LoopPayload50\tControl\t{path}\t{payload}"));
        }
        let mut body=vec![key.to_string(), format!("        if (!UMSL48_WidgetRecord(k,{owner_slot})) {{ DataTableSetString(true,\"UMS.Block\",\"Invalid UI binding {path} \"+k); return false; }}")];
        if !extra.is_empty() {
            body.push(format!("        {extra}"));
        }
        scoped(&mut out.checks, row, "        ", body);
        let owner = if self.parent.is_empty() {
            "-"
        } else {
            &self.parent
        };
        out.report
            .push(format!("WidgetPreflight\t{}\t{path}\t{owner}", row.kind));
    }

    fn position(&self, row: &Row, key: &str, parent: &str, verified: &str, out: &mut Output) {
        let v = &row.field;
        let reference = key.trim().trim_start_matches("k=").trim_end_matches(';');
        let link=format!("    if (UMSL47_Owns({reference},true,{v}) && {verified}) {{ UMSX_Key({reference},0,{v}); }} else {{ UMSX_Key({reference},0,0); }}");
        scoped(&mut out.links, row, "    ", [link]);
        let mut checks = String::new();
        if self.private_image {
            checks.push_str(&format!(" UMSX_CheckStartupImage47(k,{v});"));
        }
        if let Some(native) = &self.native {
            checks.push_str(&format!(
                " if (!UMSF49_Registered(k,{v},{parent},{native},false)) {{ return false; }}"
            ));
            if let Some(sample) = self.sample {
                checks.push_str(&format!(
                    " if (!UMSF49_SampleRecord(k,{v},{native},{sample},false)) {{ return false; }}"
                ));
            }
        }
        scoped(&mut out.readback,row,"    ",[
            key.to_owned(),
            format!("    if (!UMSL48_OwnedReadback(k,{v},UMSL47_Owns(k,true,{v}) && {verified})) {{ return false; }}"),
            format!("    if (UMS_LoadInt(k+\"Slot47\")==2) {{ UMSX_CheckStock47(k,{v});{checks} }}"),
            "    if (DataTableGetString(true,\"UMS.VerifyError\")!=\"\") { return false; }".into()
        ]);
    }

    pub(super) fn capture(
        &self,
        row: &Row,
        key: &str,
        creator: &Creator,
        parent: &str,
        verified: &str,
        out: &mut Output,
    ) -> String {
        let v = &row.field;
        let has = |marker: &str| matches!(creator,Creator::Indexed{args,..} if args.iter().any(|a|a==marker));
        let mut code = String::new();
        if has("@tint") {
            code.push_str(&format!("UMSL48_CheckContent(k,{v},false); "));
        }
        if has("@caption") || self.payload.as_deref() == Some("@caption") {
            code.push_str(&format!("UMSL48_CheckContent(k,{v},true); "));
        }
        if let Some(native) = &self.native {
            if matches!(
                native.as_str(),
                "c_triggerControlTypePulldown" | "c_triggerControlTypeListBox"
            ) {
                code.push_str(&format!("UMSF50_ListCapture(k,{v},{native}); "));
            }
            if let Some(sample) = self.sample {
                code.push_str(&format!(
                    "if (!UMSF49_SampleLive(k,{v},{native},{sample})) {{ return; }} "
                ));
            }
        }
        if self.private_image || has("@artwork") || self.payload.as_deref() == Some("@artwork") {
            code.push_str(&format!("UMSL48_CheckArtwork(k,{v}); "));
        }
        if self.positioned {
            self.position(row, key, parent, verified, out);
            code.push_str(&format!("UMSX_StockPosition47({v}); "));
        }
        code
    }
}
