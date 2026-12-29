//! Match both halves of a dialog frame to its owning worker. A recreated
//! panel must exist before the ordinary property replay begins.
use super::{count, has, locate, rows_of, Bodies, Check, HashSet};

pub(super) fn verify(index: &Bodies, rows: &[String]) -> Check<usize> {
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
