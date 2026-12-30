//! Assemble host factories after matching child slots and the dialog alias.
//! The bank signature includes the exact executable tokens for each surface.
use super::{
    rows::{program, Grid},
    Plan,
};
use crate::{
    keys::binding_key,
    templates::{fill, render, sections},
    transfer::{Fields, Names, Routes},
};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
pub type Layer = (String, Vec<String>);
pub struct Shell {
    pub panel: String,
    pub cell: String,
    pub modal: String,
    pub before: Vec<Layer>,
    pub after: Vec<Layer>,
}
#[derive(Default)]
pub struct Inventory {
    pub shells: BTreeMap<String, Shell>,
    pub grids: BTreeMap<String, Grid>,
    pub tables: Vec<crate::inventory::widget_sites::panels::tables::Table>,
}
#[derive(Default)]
pub struct Surfaces {
    pub code: Vec<String>,
    pub signatures: BTreeMap<String, (String, Option<(String, String)>)>,
}
pub fn digest(text: &str) -> Result<String, String> {
    let mut hash = Sha256::new();
    for token in crate::tokens(text) {
        hash.update(token.map_err(|e| e.to_string())?.text.as_bytes());
    }
    Ok(format!("{:x}", hash.finalize()))
}
pub fn guard(key: &str, phase: usize) -> String {
    let parts = sections(galaxy!("TransferPhases"));
    let source = if matches!(phase, 1 | 4) {
        parts["shell"].replace("return;", "return false;")
    } else {
        parts["shell"].into()
    };
    fill(
        &source,
        &[
            ("key", key),
            ("step", &phase.to_string()),
            (
                "issue",
                if phase <= 1 {
                    "UMS.Block"
                } else {
                    "UMS.VerifyError"
                },
            ),
        ],
    )
}
fn layers(actions: &[Layer]) -> Result<String, String> {
    let mut lines = vec![];
    let snippets = sections(galaxy!("PanelLayers"));
    for (name, args) in actions {
        let code = match name.as_str() {
            "libNtve_gf_CreateDialogItemImage" => snippets["image"],
            "DialogControlFadeTransparency" => snippets["fade"],
            _ => return Err(format!("Unknown panel decoration {name}")),
        };
        lines.push(fill(code, &[("args", &args.join(","))]));
    }
    Ok(lines.join("\n        "))
}
pub(super) fn reserved(name: &str) -> bool {
    matches!(
        name,
        "phase"
            | "key"
            | "peer"
            | "surface"
            | "windowId"
            | "aliasId"
            | "mode50"
            | "imageId"
            | "present"
            | "owned"
            | "linked"
            | "seats"
            | "slot"
            | "recipient"
            | "flags"
            | "routing"
            | "other"
            | "visibility"
            | "expected"
    )
}
impl Inventory {
    pub fn emit(
        &self,
        plan: &mut Plan,
        fields: &Fields,
        isolated: &Routes,
        conflicts: &Names,
    ) -> Result<Surfaces, String> {
        let mut out = Surfaces::default();
        let mut cells = None;
        let allow_rows = !["row50", "cell50", "root50", "shell50"]
            .iter()
            .any(|key| conflicts.contains(*key));
        for (host, shell) in &self.shells {
            let root = shell.panel.replace("[]", "[i0]");
            let cell = &shell.cell;
            let Some((base, index)) = cell.strip_suffix(']').and_then(|s| s.split_once('[')) else {
                continue;
            };
            let Ok(column) = index.parse::<usize>() else {
                continue;
            };
            if (isolated.get(host) != Some(host) && !plan.slots.contains_key(host))
                || !plan
                    .slots
                    .get(&root)
                    .is_some_and(|s| s.root_dialog == *host)
                || [host.as_str(), base]
                    .iter()
                    .any(|&v| reserved(v) || conflicts.contains(v))
            {
                continue;
            }
            let alias = if plan.slots.contains_key(cell) {
                cell.clone()
            } else {
                let path = format!("{base}[i0]");
                let Some((_, _, dims)) =
                    fields.iter().find(|(p, k, _)| p == &path && k == "Dialog")
                else {
                    continue;
                };
                if dims.len() != 1 || !dims[0].1.parse::<usize>().is_ok_and(|width| column < width)
                {
                    continue;
                }
                path
            };
            if !plan.slots.get(&alias).is_some_and(|s| s.kind == "Dialog") {
                continue;
            }
            let key = binding_key(host, "Dialog");
            let mut peer = binding_key(&alias, "Dialog");
            if &alias != cell {
                peer.push('_');
                peer.push_str(index);
            }
            let mut proof = "";
            let mut reuse = galaxy!("PanelReuse50");
            let mut signature = None;
            if let Some((facts, waits)) = self.grids.get(host).filter(|_| allow_rows) {
                if let Some((body, children)) = program(facts, host, &root, plan, fields) {
                    if cells.is_none() {
                        cells = Some(digest(galaxy!("PanelCells50"))?);
                        out.code.push(galaxy!("PanelCells50").into());
                    }
                    proof = galaxy!("PanelRowProof50");
                    reuse = galaxy!("PanelRefresh50");
                    let deps = if waits.is_empty() {
                        "-".into()
                    } else {
                        waits
                            .iter()
                            .map(|(f, l)| format!("{f}:{l}"))
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    let stamp = digest(&body)?;
                    plan.notes.push(format!(
                        "PanelRows50\tControl\t{root}\t{}\t{deps}\t{stamp}",
                        children.join(",")
                    ));
                    signature = Some((stamp, cells.as_ref().unwrap().clone()));
                    out.code.push(body);
                }
            }
            let template = galaxy!("PanelShell50")
                .replace("// @rowProof", proof.trim())
                .replace("// @reuse", reuse.trim())
                .replace("// @before", "@before")
                .replace("// @after", "@after");
            let code = render(
                &template,
                &[
                    ("key", &key),
                    ("peer", &peer),
                    ("alias", cell),
                    ("host", host),
                    ("modal", &shell.modal),
                    ("before", &layers(&shell.before)?),
                    ("after", &layers(&shell.after)?),
                ],
            );
            let stamp = digest(&code)?;
            out.code.push(code);
            plan.preflight.push(guard(&key, 1));
            plan.verify.push(guard(&key, 4));
            plan.notes.push(format!(
                "PanelShell50\tDialog\t{host}\t{cell}\t{root}\t{stamp}"
            ));
            out.signatures.insert(key, (stamp, signature));
        }
        super::tables::emit(&self.tables, plan, fields, conflicts, &mut out)?;
        Ok(out)
    }
}
