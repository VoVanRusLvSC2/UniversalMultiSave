//! Match both halves of a dialog frame to its owning worker. A recreated
//! panel must exist before the ordinary property replay begins.
use super::{count, has, locate, rows_of, Bodies, Check, HashSet};

pub(super) fn verify(index: &Bodies, rows: &[String]) -> Check<usize> {
    members(index, rows)?;
    let windows = rows_of::<5>(rows, "WaitWindow49")?;
    let recipes = rows_of::<3>(rows, "WindowRecipe49")?;
    let tags = index
        .words
        .iter()
        .filter(|w| **w == "UMSW49_TagWindow")
        .count();
    let hooks = index
        .words
        .iter()
        .filter(|w| w.starts_with("UMSW49_PrepareWindow"))
        .count();
    if hooks != recipes.len() {
        return Err("Incomplete window factory inventory".into());
    }
    if windows.is_empty() && tags == 0 && recipes.is_empty() {
        return Ok(0);
    }
    if windows.is_empty() || tags != windows.len() + recipes.len() + 1 {
        return Err("Incomplete wait window inventory".into());
    }
    let fields = index.get("UMSW_Fields")?;
    let validate = index.get("UMSW_Validate")?;
    let mut owners = HashSet::new();
    for &[owner, local, cell, a, b] in &windows {
        let body = index.worker(owner)?;
        let keys = format!(r#""{a}","{b}""#);
        let branch = format!("if(uwOwner[i]=={owner}){{");
        let suffix = cell.trim_start_matches("uwData");
        if !owners.insert(owner)
            || a == b
            || !has(body, &format!("{cell}[uwSlot]={local};"))?
            || count(
                body,
                &format!("{local}=DialogLastCreated();UMSW49_TagWindow({local},{owner});"),
            )? != 1
            || count(body, &format!("{local}={cell}[uwSlot];"))? != 1
            || count(
                fields,
                &format!("{branch}UMSW49_SaveWindow(k,{cell}[i],{owner},{keys});"),
            )? != 1
            || count(
                fields,
                &format!("{branch}{cell}[i]=UMSW49_Window({owner},{keys});"),
            )? != 1
            || count(
                validate,
                &format!(r#"owner=={owner}&&!UMSW49_CheckWindow(k+"{suffix}",{keys})"#),
            )? != 1
        {
            return Err(format!("Incomplete wait window binding {owner}"));
        }
        for key in [a, b] {
            if count(
                body,
                &format!(r#"UMSL47_Claim("{key}",true,UMSL47_DialogControlLastCreated())"#),
            )? != 1
            {
                return Err(format!("Incomplete wait window binding {owner}"));
            }
        }
    }
    if recipes.is_empty() {
        return Ok(windows.len());
    }
    let hook_position = |hook: &str| -> Check<usize> {
        let marker = format!(r#"UMSX_Bind(18,TriggerCreate("{hook}"));"#);
        if count(index.words, &marker)? != 1 {
            return Err(format!("Expected one window hook {hook}"));
        }
        locate(index.words, &marker)?.ok_or_else(|| format!("Missing window hook {hook}"))
    };
    let prepare = hook_position("UMSX_Prepare")?;
    let mut prepared = HashSet::new();
    for [owner, cell, number] in recipes {
        let hook = format!("UMSW49_PrepareWindow{owner}");
        let factory = index.get(&hook)?;
        let key = cell.trim_start_matches("uwData");
        let creates = factory
            .windows(4)
            .filter(|w| {
                w[..2] == ["child", "="]
                    && w[2].starts_with("UMSX_libNtve_gf_CreateDialogItem")
                    && w[3] == "("
            })
            .count();
        if !prepared.insert(owner)
            || !windows.iter().any(|w| w[0] == owner && w[2] == cell)
            || hook_position(&hook)? >= prepare
            || !has(
                fields,
                &format!(r#"UMS_SaveInt(k+"children",UMSW49_Members{owner}({cell}[i]));"#),
            )?
            || !has(
                validate,
                &format!(r#"!UMSW49_CheckMembers{owner}(k+"{key}")"#),
            )?
            || !has(
                factory,
                &format!(r#"mask=UMS_LoadInt(key+"{key}children");"#),
            )?
            || count(factory, "UMSL47_DialogDestroy(panel)")? != 1
            || count(factory, "panel=UMSL47_DialogCreate(")? != 1
            || count(factory, &format!("UMSW49_TagWindow(panel,{owner});"))? != 1
            || number.parse::<usize>() != Ok(creates)
            || !has(factory, &format!("UMSW49_Members{owner}(panel)!=mask"))?
        {
            return Err(format!("Incomplete local window recipe {owner}"));
        }
    }
    Ok(windows.len())
}

// Independently join each supported family to the packed worker, typed
// factory, bitset and all four bank phases. A name in a report is not proof.
fn members(index: &Bodies, rows: &[String]) -> Check<()> {
    use crate::frames::window::members::{member_key, Member};
    use crate::transfer::{owners::grid_key, registry::layout::declaration};
    use std::collections::BTreeMap;
    let fields = rows_of::<7>(rows, "FrameField50")?;
    let mixed = rows_of::<7>(rows, "FrameCells55")?;
    let approved: HashSet<_> = rows
        .iter()
        .filter_map(|row| {
            let value = row.strip_prefix("Supported\tControl\t")?;
            let (path, proof) = value.split_once('\t')?;
            proof.starts_with("Local window member.").then_some(path)
        })
        .collect();
    if fields.len() != approved.len() {
        return Err("Missing frame control evidence".into());
    }
    if fields.is_empty() && mixed.is_empty() {
        return if index.words.contains(&"UMSL50_FrameTransfer") {
            Err("Orphan window transfer".into())
        } else {
            Ok(())
        };
    }
    if count(index.words, galaxy!("WindowMember50"))? != 1
        || count(index.words, galaxy!("StockSample49"))? != 1
        || count(index.words, galaxy!("WindowReuse55"))? != 1
    {
        return Err("Missing or altered local window member helpers".into());
    }
    let mut seen = HashSet::new();
    let mut calls = 0usize;
    for ([role, path, owner, cell, native, flags, csv], subset) in fields
        .into_iter()
        .map(|r| (r, false))
        .chain(mixed.into_iter().map(|r| (r, true)))
    {
        let failure = || format!("Unverified local window child {path}");
        let slot = cell
            .strip_prefix("int")
            .and_then(|v| v.parse::<usize>().ok())
            .ok_or_else(failure)?;
        let site = owner.parse::<u32>().map_err(|_| failure())?;
        let flags = flags.parse::<u32>().map_err(|_| failure())?;
        let kind = native
            .strip_prefix("c_triggerControlType")
            .ok_or_else(failure)?;
        if role != "Control"
            || !matches!(kind, "Image" | "Label")
            || (kind == "Image" && flags & !(32768 | 524288) != 0)
            || (kind == "Label" && flags > 1)
            || !seen.insert(path)
            || approved.contains(path) == subset
            || slot == 0
            || site == 0
            || !rows
                .iter()
                .any(|r| r.starts_with(&format!("WindowRecipe49\t{owner}\tuwData{cell}\t")))
        {
            return Err(failure());
        }
        let recipe = index.get(&format!("UMSW49_PrepareWindow{owner}"))?;
        let sample = index.get(&format!("UMSW49_Members{owner}"))?;
        let reuse = format!("if(mask>0 && UMSW49_Members{owner}(panel)==mask){{");
        let start = locate(recipe, &reuse)?.ok_or_else(failure)?;
        let end = locate(recipe, "if(reuse){return true;}")?.ok_or_else(failure)?;
        let checks = recipe.get(start..end).ok_or_else(failure)?;
        let mut bits = BTreeMap::new();
        for pair in csv.split(',') {
            let (field, raw) = pair.split_once('=').ok_or_else(failure)?;
            let bit = raw.parse::<u32>().map_err(|_| failure())?;
            let id = member_key(field);
            if !bit.is_power_of_two()
                || bit > 1 << 27
                || declaration(field).replace("[]", "[i0]") != path
                || bits.values().any(|b| *b == bit)
                || bits.insert(field.to_owned(), bit).is_some()
                || count(
                    index.worker(owner)?,
                    &format!("{field}=UMSL47_Claim({id},true,UMSL47_DialogControlLastCreated());"),
                )? != 1
                || count(
                    checks,
                    &format!(
                        "if((mask&{bit})!=0 && !UMSW55_Reusable({id},{field})){{reuse=false;}}"
                    ),
                )? != 1
                || count(
                    sample,
                    &format!("if(UMSL48_OwnsChild({id},{field},panel)){{mask+={bit};}}"),
                )? != 1
                || count(
                    recipe,
                    &format!(
                        "if((mask&{bit})!=0){{child=UMSX_libNtve_gf_CreateDialogItem{kind}(panel,"
                    ),
                )? != 1
                || count(
                    recipe,
                    &format!("{field}=UMSL47_Claim({id},true,UMSL47_RegisterControl(child));"),
                )? != 1
            {
                return Err(failure());
            }
        }
        let dispatch = Member {
            site,
            slot,
            kind: native.into(),
            bits,
            sample: flags,
        };
        let guard = if subset {
            let base = path.strip_suffix("[i0]").ok_or_else(failure)?;
            let mut cells = std::collections::BTreeSet::new();
            for row in rows {
                let Some((id, _)) = row
                    .strip_prefix("ScalarWidgetFactory\tControl\t")
                    .and_then(|r| r.split_once('\t'))
                else {
                    continue;
                };
                if declaration(id) != declaration(path) {
                    continue;
                }
                let n = id
                    .strip_prefix(base)
                    .and_then(|s| s.strip_prefix('['))
                    .and_then(|s| s.strip_suffix(']'))
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or_else(failure)?;
                if format!("{base}[{n}]") != id
                    || dispatch.bits.contains_key(id)
                    || !cells.insert(n)
                {
                    return Err(failure());
                }
            }
            if cells.is_empty()
                || !rows
                    .iter()
                    .any(|r| r.starts_with(&format!("Partial\tControl\t{path}\t")))
            {
                return Err(failure());
            }
            cells
                .iter()
                .map(|n| format!("i0!={n}"))
                .collect::<Vec<_>>()
                .join(" && ")
        } else {
            String::new()
        };
        calls += dispatch.bits.len() + usize::from(!subset && path.contains('['));
        let key = if path.contains('[') {
            grid_key(path)?
        } else {
            member_key(path)
        };
        for (phase, save) in [("UMS_AutoSave", true), ("UMS_AutoPrepareFields", false)] {
            let assign = if save {
                String::new()
            } else {
                format!("{path}=")
            };
            let transfer = |bit| {
                format!(
                    "{assign}UMSL50_FrameTransfer(k,{path},{site},{bit},{native},{flags},{save});"
                )
            };
            let body = if subset {
                let fallback=format!("if (UMSL47_Owns(k,true,{path})) {{ UMSL47_Widget(k,{path},true,{save}); }} else {{ UMSL47_Widget(k,0,true,{save}); }}");
                format!(
                    "if ({guard}) {{ {} }}",
                    dispatch.dispatch_or(transfer, &fallback)
                )
            } else {
                dispatch.dispatch(transfer)
            };
            if count(index.get(phase)?, &format!("k={key};{body}"))? != 1 {
                return Err(failure());
            }
        }
        for (phase, before) in [("UMS_AutoCheckFields", true), ("UMSX_Prepare", false)] {
            let id = if before { "0" } else { path };
            let record = |bit| {
                format!(
                    r#"if(!UMSL50_FrameRecord(k,{id},{site},"{cell}",{bit},{native},{flags},{before})){{return false;}}"#
                )
            };
            let body = if subset {
                dispatch.dispatch_or(record, "")
            } else {
                dispatch.dispatch(record)
            };
            let words = index.get(phase)?;
            let pos = locate(words, &format!("k={key};{body}"))?.ok_or_else(failure)?;
            if !before && !has(&words[..pos], "UMSX_EndLayout();")? {
                return Err(failure());
            }
        }
    }
    for name in ["UMSL50_FrameRecord", "UMSL50_FrameTransfer"] {
        if index.words.iter().filter(|w| **w == name).count() != calls * 2 + 1 {
            return Err(format!("Unaccounted frame operation {name}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        frames::window::members::{member_key, Member},
        transfer::{
            registered::{Slot, Target, Widget},
            registry::packed::calls::{endpoints, lex},
            Phase, Plan,
        },
    };
    #[test]
    fn packed_window_requires_consistent_bank_key_type_mask_and_readback() {
        packed(false);
    }

    #[test]
    fn mixed_slots_keep_other_owners_out_of_the_worker() {
        packed(true);
    }

    fn packed(subset: bool) {
        let field = if subset { "gv_lines[1]" } else { "gv_lines" };
        let path = if subset { "gv_lines[i0]" } else { field };
        let axes = if subset {
            vec![("i0".into(), "4".into())]
        } else {
            vec![]
        };
        let id = member_key(field);
        let target = Target::Observed(Box::new(Widget {
            frame_subset: subset,
            frame: Some(Member {
                site: 5,
                slot: 2,
                kind: "c_triggerControlTypeImage".into(),
                bits: [(field.into(), 4)].into(),
                sample: 0,
            }),
            ..Default::default()
        }));
        let plan = Plan::default();
        let row = plan
            .row(path, "Control", axes.clone(), Phase::Save)
            .unwrap();
        let claim = Slot {
            kind: "Control".into(),
            ..Default::default()
        };
        let save = target.emit(&row, &row.key_line, Some(&claim)).unwrap();
        let loadrow = plan.row(path, "Control", axes, Phase::Prepare).unwrap();
        let load = target
            .emit(&loadrow, &loadrow.key_line, Some(&claim))
            .unwrap();
        let slot = if subset {
            crate::transfer::owners::grid_key(path).unwrap()
        } else {
            id.clone()
        };
        let wrap = |code: String| {
            if subset {
                format!("if(i0!=3) {{ {code} }}")
            } else {
                code
            }
        };
        let text = format!(
            r#"{} {} {}
           void UMSW_Run5() {{ {field}=UMSL47_Claim({id},true,UMSL47_DialogControlLastCreated()); }}
           int UMSW49_Members5(int panel) {{ if(UMSL48_OwnsChild({id},{field},panel)) {{ mask+=4; }} }}
           void UMSW49_PrepareWindow5() {{
                if(mask>0 && UMSW49_Members5(panel)==mask){{
                    if((mask&4)!=0 && !UMSW55_Reusable({id},{field})){{ reuse=false; }}
                    if(reuse){{return true;}}
                }}
                if((mask&4)!=0) {{ child=UMSX_libNtve_gf_CreateDialogItemImage(panel,1);
                {field}=UMSL47_Claim({id},true,UMSL47_RegisterControl(child)); }} }}
           void UMS_AutoSave() {{ k={slot}; {} }}
           void UMS_AutoPrepareFields() {{ k={slot}; {} }}
           bool UMS_AutoCheckFields() {{ {} }}
           bool UMSX_Prepare() {{ UMSX_EndLayout(); {} }}"#,
            galaxy!("WindowMember50"),
            galaxy!("StockSample49"),
            galaxy!("WindowReuse55"),
            wrap(save.code),
            wrap(load.code),
            save.checks.join("\n"),
            save.readback.join("\n")
        );
        let mut rows = save.report;
        rows.extend([
            "WindowRecipe49\t5\tuwDataint2\t3".into(),
            if subset {
                "Partial\tControl\tgv_lines[i0]\tAST registered instances.".into()
            } else {
                "Supported\tControl\tgv_lines\tLocal window member.".into()
            },
        ]);
        if subset {
            rows.push("ScalarWidgetFactory\tControl\tgv_lines[3]\tFactory".into());
        }
        let verify = |script: &str| {
            let words = lex(script).unwrap();
            let index = Bodies::new(&words, &endpoints(&words).unwrap());
            members(&index, &rows)
        };
        verify(&text).unwrap();
        if subset {
            assert!(verify(&text.replace("i0!=3", "i0!=1")).is_err());
            assert!(verify(&text.replace("UMSL47_Owns(k", "Always(k")).is_err());
            assert!(verify(&text.replace("i0==1", "i0==2")).is_err());
        }
        for bad in [
            text.replace("mask+=4", "mask+=8"),
            text.replace("reuse=false", "reuse=true"),
            text.replace("8448", "256"),
            text.replace("k=", "k=wrong+"),
            text.replace("UMSX_EndLayout();", ""),
            text.replace("CreateDialogItemImage", "CreateDialogItemLabel"),
            text.replace("UMSL47_RegisterControl(child)", "child"),
            text.replace("int2", "int1"),
        ] {
            assert!(verify(&bad).is_err());
        }
    }
}
