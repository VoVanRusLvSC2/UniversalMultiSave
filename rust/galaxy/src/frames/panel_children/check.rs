//! Validate renderer inputs, action ownership, and every phase in the packed
//! archive. The native host runs the same check before publishing a map.
use super::*;

pub(super) fn click<'a>(
    p: &Program<'a>,
    button: &str,
    trigger: &str,
    callback: &str,
) -> Option<()> {
    p.listener(trigger, callback)?;
    let (_, brace) = p.body(callback)?;
    let caller = &p.w[brace + 1..p.pairs[brace]];
    let mut body = caller;
    let mut workers = caller
        .windows(4)
        .filter(|r| r[0].starts_with("UMSX_Action") && r[1..] == ["(", ")", ";"]);
    if let Some(action) = workers.next() {
        if workers.next().is_some() {
            return None;
        }
        let (_, b) = p.body(action[0])?;
        body = &p.w[b + 1..p.pairs[b]];
    }
    let start = tokens(button.split('[').next()?).ok()?;
    single(positions(body, &start).filter(|&i| {
        if i < 4 || body[i - 4..i] != ["EventDialogControl", "(", ")", "=="] {
            return false;
        }
        let mut end = i + start.len();
        let Ok(pairs) = delimiters(body) else {
            return false;
        };
        while body.get(end) == Some(&"[") {
            end = pairs[end] + 1;
        }
        indexed_path(&body[i..end].concat()) == button
    }))?;
    Some(())
}

pub(super) fn once(w: Words, text: &str) -> Result<(), String> {
    let needle = tokens(text)?;
    if single(positions(w, &needle)).is_none() {
        return Err(format!(
            "Missing or duplicate panel instruction {}",
            text.lines().next().unwrap_or_default()
        ));
    }
    Ok(())
}

pub fn verify(words: Words, rows: &[String]) -> Result<(), String> {
    let entries = rows
        .iter()
        .filter(|s| s.split('\t').next() == Some(TAG))
        .collect::<Vec<_>>();
    let (variants, sites) = super::variants::verify(words, rows)?;
    let grids = super::grids::verify(words, rows)?;
    if entries.is_empty() && variants == 0 && grids == 0 {
        if words
            .iter()
            .any(|t| t.starts_with("UMSW75_") || t.starts_with("UMSF75_"))
        {
            return Err("Missing panel receipts".into());
        }
        return Ok(());
    }
    once(words, PUBLISH)?;
    once(words, RESTORE)?;
    let p = Program::parse(words)?;
    let mut publications = 0;
    for entry in &entries {
        let cols = entry.split('\t').collect::<Vec<_>>();
        let [_, "Dialog", w, b, _, _, worker, _, trigger, callback] = cols.as_slice() else {
            return Err("Invalid panel entry".into());
        };
        let owner = worker
            .strip_prefix("UMSW_Run")
            .ok_or("Invalid panel worker")?;
        let proof = inspect(
            &p,
            &p,
            owner,
            w,
            &Names::from([b.to_string()]),
            Some((trigger, callback)),
        )
        .ok_or_else(|| format!("Changed panel factory or listener {w}"))?;
        if proof.panel.note() != **entry {
            return Err(format!("Mismatched panel recipe {w}"));
        }
        for (at, text) in proof.after {
            let needle = tokens(&text)?;
            if !words[at + 1..].starts_with(&needle) {
                return Err(format!("Missing panel publication {w}"));
            }
        }
        let args = proof.panel.args();
        let count = proof.panel.recipe.len();
        publications += count;
        let key = crate::keys::binding_key(w, "Dialog");
        let suffix = (0..w.matches('[').count())
            .map(|i| format!(r#"+"_"+IntToString(i{i})"#))
            .collect::<String>();
        let prefix = format!("k=\"{key}\"{suffix};");
        for text in [
            format!(
                r#"UMS_SaveBool(k+"Live",{w}>0); if (!UMSF75_Children(k,{w},{b},{args},0)) {{ return; }}"#
            ),
            format!("if (!UMSF75_Children(k,0,0,{args},1)) {{ return false; }}"),
            format!(
                r#"{w}=UMSF75_Replace(k,{w},{args}); if (DataTableGetString(true,"UMS.VerifyError")!="") {{ return; }} {b}=UMSF75_Button(k,{w},{count});"#
            ),
            format!("if (!UMSF75_Children(k,{w},{b},{args},2)) {{ return false; }}"),
        ] {
            once(words, &format!("{prefix} {text}"))?;
        }
    }
    let forward = usize::from(variants > 0);
    for (name, total) in [
        (
            "UMSW75_Start",
            entries.len() + 2 + variants + forward + grids,
        ),
        ("UMSW75_Publish", publications + 2 + sites + forward + grids),
        ("UMSF75_Replace", entries.len() + 1 + variants),
        (
            "UMSF75_Children",
            3 * entries.len() + 2 + forward + 2 * grids,
        ),
        ("UMSF76_Children", 3 * variants + forward),
    ] {
        if words.iter().filter(|&&w| w == name).count() != total {
            return Err(format!("Unexpected calls to {name}"));
        }
    }
    Ok(())
}
