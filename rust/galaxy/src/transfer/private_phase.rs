//! Private provider strings are never bank values. The import analysis
//! establishes one initializer and one literal transition. Observe that
//! transition in the actual worker and check the phase on both load paths.
use super::handles::{ident, once};
use crate::{frames::registrations::patch, packed::Words};

const TAG: &str = "ProviderPhase118\tstring\t";
const DETAIL:&str="Provider-local phase. Initializer, active transition, readiness and restored phase checked. Value stays local.";

pub fn template(key: &str, path: &str) -> String {
    galaxy!("PrivatePhase")
        .replace("@id", key)
        .replace("@var", path)
}

fn transition(w: Words, path: &str) -> Option<usize> {
    let mut found = None;
    for (i, t) in w.iter().enumerate() {
        if *t != path {
            continue;
        }
        // Galaxy's lexer splits compound assignment into two operators.
        // Use the semicolon as the insertion point in both passes.
        if i == 0
            || !matches!(w[i - 1], "{" | "}" | ";")
            || !matches!(w.get(i+1..i+5)?,["+", "=",value,";"] if value.starts_with('"')&&value.len()>2)
            || found.replace(i + 4).is_some()
        {
            return None;
        }
    }
    found
}

pub fn observe(
    script: &mut String,
    source: &str,
    rows: &mut Vec<String>,
    path: &str,
    key: &str,
) -> Result<bool, String> {
    let prefix = format!("Partial\tstring\t{path}\tProvider-local configuration.");
    let Some(row) = rows.iter().position(|v| v.starts_with(&prefix)) else {
        return Ok(false);
    };
    if !ident(path) || source.contains(path) || script.contains(key) {
        return Ok(false);
    }
    let items = crate::tokens(script)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let words = items.iter().map(|t| t.text).collect::<Vec<_>>();
    let Some(end) = transition(&words, path) else {
        return Ok(false);
    };
    let at = items[end].end;
    let probe = format!("\n    {key}Observe();");
    *script = patch(
        script,
        vec![(0, 0, format!("bool {key}Observe();\n")), (at, at, probe)],
    )?;
    rows[row] = format!("Supported\tstring\t{path}\t{DETAIL}");
    rows.push(format!("{TAG}{path}\t{key}"));
    Ok(true)
}

pub fn verify(words: Words, rows: &[String]) -> Result<(), String> {
    let mut count = 0;
    for item in rows.iter().filter_map(|row| row.strip_prefix(TAG)) {
        let (path, key) = item.split_once('\t').ok_or("Malformed provider phase")?;
        if !ident(path)
            || !key
                .strip_prefix("umsConfig47_")
                .is_some_and(|s| s.parse::<usize>().is_ok())
            || !rows.contains(&format!("Supported\tstring\t{path}\t{DETAIL}"))
        {
            return Err("Invalid private phase claim".into());
        }
        let span = once(words, &template(key, path))?;
        let end = transition(&words[..span.start], path).ok_or("Missing provider transition")?;
        let observer = format!("{key}Observe");
        if words.get(end + 1..end + 5) != Some(&[observer.as_str(), "(", ")", ";"]) {
            return Err("Missing private phase observation".into());
        }
        once(
            words,
            &format!(r#"{key}Base={path};UMSX_Bind(24,TriggerCreate("{key}Check"));"#),
        )?;
        once(words, &format!("{key}IO(true);"))?;
        once(words, &format!("{key}IO(false);"))?;
        count += 1;
    }
    if rows
        .iter()
        .filter(|s| s.starts_with("Supported\tstring\t") && s.ends_with(DETAIL))
        .count()
        != count
    {
        return Err("Missing provider phase proof".into());
    }
    Ok(())
}
