//! Emit the paired host and both row layouts from the same manifest. The
//! packed verifier regenerates these templates instead of trusting a count.
use super::{
    hosts::{digest, guard, Surfaces},
    Plan,
};
use crate::{
    inventory::widget_sites::panels::tables::Table,
    keys::{binding_key, fingerprint},
    templates::render,
    transfer::{Fields, Names},
};

pub(crate) fn program(table: &Table, width: usize) -> (String, String) {
    let key = binding_key(&table.host, "Dialog");
    let peer = binding_key(&table.alias, "Dialog");
    let keys = table
        .columns
        .each_ref()
        .map(|name| binding_key(&format!("{name}[i0]"), "Control"));
    let action = |n: usize| {
        render(
            galaxy!("TableStep51").trim(),
            &[
                ("field", &keys[n]),
                ("name", &table.columns[n]),
                (
                    "kind",
                    if n == 2 {
                        "c_triggerControlTypeImage"
                    } else {
                        "c_triggerControlTypeLabel"
                    },
                ),
                ("active", if n == 2 { "hasMarker51" } else { "labels" }),
                ("viewer", if n == 2 { "row" } else { "0" }),
            ],
        )
    };
    let headers = table
        .headers
        .iter()
        .enumerate()
        .map(|(i, kind)| {
            render(
                galaxy!("TableHeader51").trim(),
                &[
                    ("index", &i.to_string()),
                    ("kind", &format!("c_triggerControlType{kind}")),
                ],
            )
        })
        .collect::<Vec<_>>()
        .join("\n        ");
    let signature = fingerprint(&format!(
        "{key} {peer} {keys:?} {width} {:?}",
        table.headers
    ));
    let rows = galaxy!("TableRows51")
        .replace("// @headers", "@headers")
        .replace("// @labels", "@labels")
        .replace("// @marker", "@step");
    let rows = render(
        &rows,
        &[
            ("key", &key),
            ("width", &width.to_string()),
            ("markers", &table.columns[2]),
            ("mark", &keys[2]),
            ("headers", &headers),
            ("labels", &format!("{}\n        {}", action(0), action(1))),
            ("step", &action(2)),
            ("shape", &signature),
        ],
    );
    let shell=galaxy!("PanelShell50")
        .replace("// @rowProof","if ((phase==0 || phase==1 || phase==4) && !UMSP51_Table@key(phase,windowId,(phase==1 && UMS_LoadBool(key+\"UILive\")) || (phase!=1 && owned))) { return false; }")
        .replace("// @reuse",galaxy!("PanelRefresh50").trim())
        .replace("// @before","if (!UMSP51_Table@key(2,windowId,true)) { UMSL47_DialogDestroy(windowId); return false; }")
        .replace("// @after","")
        .replace("@alias=UMS_LoadInt(peer+\"Nil50\");","@alias=UMS_LoadInt(peer+\"Nil50\");\n            if (!UMSP51_Table@key(2,0,false)) { return false; }");
    let shell = render(
        &shell,
        &[
            ("key", &key),
            ("peer", &peer),
            ("host", &table.host),
            ("alias", &table.alias),
            ("modal", "true"),
        ],
    );
    (rows, shell)
}

fn eligible(t: &Table, plan: &Plan, fields: &Fields, conflicts: &Names) -> Option<usize> {
    let mut width = None;
    let base = t.alias.split_once('[')?.0;
    for root in [base, t.host.as_str()]
        .into_iter()
        .chain(t.columns.iter().map(String::as_str))
    {
        if conflicts.contains(root)
            || matches!(
                root,
                "owner"
                    | "row"
                    | "labels"
                    | "hasMarker51"
                    | "markerSeat51"
                    | "mode"
                    | "mask"
                    | "id"
                    | "cell"
                    | "shell"
                    | "live"
            )
            || super::hosts::reserved(root)
        {
            return None;
        }
    }
    for path in [&t.host, &t.alias] {
        let slot = plan.slots.get(path)?;
        if slot.kind != "Dialog" || !slot.parent.is_empty() || slot.borrowed {
            return None;
        }
    }
    for name in &t.columns {
        let path = format!("{name}[i0]");
        let slot = plan.slots.get(&path)?;
        if slot.kind != "Control"
            || !slot.parent.is_empty()
            || slot.borrowed
            || slot.panel.is_some()
            || slot.branches != 0
            || !slot.root_dialog.is_empty()
            || !slot.replay_parent.is_empty()
        {
            return None;
        }
        let [(_, size)] = fields
            .iter()
            .find(|f| f.0 == path && f.1 == "Control")?
            .2
            .as_slice()
        else {
            return None;
        };
        let n = size.parse::<usize>().ok()?;
        if !(3..=30).contains(&n) || width.replace(n).is_some_and(|prev| prev != n) {
            return None;
        }
    }
    width
}

pub(super) fn emit(
    tables: &[Table],
    plan: &mut Plan,
    fields: &Fields,
    conflicts: &Names,
    out: &mut Surfaces,
) -> Result<(), String> {
    let mut helper = false;
    for table in tables {
        let Some(width) = eligible(table, plan, fields, conflicts) else {
            continue;
        };
        let key = binding_key(&table.host, "Dialog");
        if out.signatures.contains_key(&key) {
            return Err(format!("Conflicting table host {}", table.host));
        }
        if !helper {
            out.code.push(galaxy!("TableCell51").into());
            helper = true;
        }
        let (rows, shell) = program(table, width);
        let stamp = digest(&shell)?;
        let columns = table
            .columns
            .each_ref()
            .map(|c| format!("{c}[i0]"))
            .join(",");
        plan.notes.push(format!(
            "TableShell51\tDialog\t{}\t{}\t{columns}\t{width}\t{}\t{}\t{stamp}",
            table.host,
            table.alias,
            table.headers.join(","),
            digest(&rows)?
        ));
        out.code.extend([rows, shell]);
        plan.preflight.push(guard(&key, 1));
        plan.verify.push(guard(&key, 4));
        out.signatures.insert(key, (stamp, None));
    }
    Ok(())
}
