//! References forwarded through helpers own the bank key, never the geometry.
//! Share the phase codec with the emitter and verify against packed tokens.
use crate::{
    keys::binding_key,
    packed::{delimiters, positions, tokens, Words},
    templates::render,
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy)]
pub enum Phase {
    Save,
    Check,
    Load,
}

pub fn guard(phase: Phase, field: &str, codes: &[i64]) -> String {
    let body = match phase {
        Phase::Save => galaxy!("RegionArgumentSave49"),
        Phase::Check => galaxy!("RegionArgumentCheck49"),
        Phase::Load => galaxy!("RegionArgumentLoad49"),
    };
    let read = if matches!(phase, Phase::Save) {
        format!("UMSF47_RegionKey({field})")
    } else {
        "UMS_LoadInt(k)".into()
    };
    let valid = std::iter::once(&1)
        .chain(codes)
        .map(|n| format!("{read}=={n}"))
        .collect::<Vec<_>>()
        .join(" || ");
    render(body.trim(), &[("valid", &valid), ("field", field)])
}

const SAVE: &str = "UMS_AutoSave";
const CHECK: &str = "UMS_AutoCheckFields";
const LOAD: &str = "UMS_AutoRestore";
const LOOKUP: &str = "UMSF47_RegionValue";

pub fn verify(words: Words, rows: &[String]) -> Result<(), String> {
    let mut claims = HashMap::new();
    let mut owners = HashSet::new();
    let mut entries = vec![];
    for row in rows {
        if let Some(fields) = row.strip_prefix("Supported\tregion\t") {
            if let Some((path, reason)) = fields.split_once('\t') {
                if reason.starts_with("Startup argument via ")
                    && claims.insert(path, reason).is_some()
                {
                    return Err(format!("Duplicate region argument claim {path}"));
                }
                if reason.starts_with("Startup identity,") {
                    owners.insert(path);
                }
            }
        } else if row.starts_with("RegionArgument49\t") {
            entries.push(row)
        }
    }
    if claims.is_empty() && entries.is_empty() {
        return Ok(());
    }
    let links = delimiters(words)?;
    let mut bodies = HashMap::new();
    for (i, pair) in words.windows(2).enumerate() {
        if !matches!(pair[0], SAVE | CHECK | LOAD | LOOKUP) || pair[1] != "(" {
            continue;
        }
        let start = links[i + 1] + 1;
        if words.get(start) == Some(&"{")
            && bodies
                .insert(pair[0], &words[start + 1..links[start]])
                .is_some()
        {
            return Err(format!("Duplicate argument phase {}", pair[0]));
        }
    }
    if bodies.len() != 4 {
        return Err("Missing region argument phase".into());
    }
    for row in entries {
        let fields: Vec<_> = row.split('\t').collect();
        let [_, "region", path, writer, values @ ..] = fields.as_slice() else {
            return Err("Malformed region argument evidence".into());
        };
        let prefix = format!("Startup argument via {writer}.");
        if values.is_empty()
            || claims
                .remove(*path)
                .is_none_or(|reason| !reason.starts_with(&prefix))
        {
            return Err(format!("Invalid region argument evidence {path}"));
        }
        let mut codes = vec![];
        for value in values {
            let code = value
                .parse::<i64>()
                .ok()
                .filter(|n| {
                    (2..=i32::MAX as i64).contains(n)
                        && n.to_string() == *value
                        && !codes.contains(n)
                })
                .ok_or_else(|| format!("Invalid startup code {value}"))?;
            let lookup = bodies[LOOKUP];
            let branch = format!("if(key=={value})");
            let branch = tokens(&branch)?;
            let mut offsets = positions(lookup, &branch);
            let at = offsets
                .next()
                .ok_or_else(|| format!("Missing startup target {value}"))?;
            let target = &lookup[at + branch.len()..];
            let mut valid = false;
            for owner in &owners {
                if target.starts_with(&tokens(&format!("{{return {owner};}}"))?) {
                    valid = true;
                    break;
                }
            }
            if offsets.next().is_some() || !valid {
                return Err(format!("Invalid startup target {value}"));
            }
            codes.push(code);
        }
        let key = binding_key(path, "region");
        for (phase, id) in [
            (Phase::Save, SAVE),
            (Phase::Check, CHECK),
            (Phase::Load, LOAD),
        ] {
            let body = format!("k=\"{key}\";{}", guard(phase, path, &codes));
            if positions(bodies[id], &tokens(&body)?).count() != 1 {
                return Err(format!("Bad region argument {id} for {path}"));
            }
        }
    }
    if !claims.is_empty() {
        return Err("Missing region argument evidence".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alias_cannot_be_rebound_to_a_second_target_with_the_same_identity() {
        let key = binding_key("alias", "region");
        let mut code = String::from(
            "region UMSF47_RegionValue(int key){if(key==9){return base;}return null;}",
        );
        for (phase, id) in [
            (Phase::Save, SAVE),
            (Phase::Check, CHECK),
            (Phase::Load, LOAD),
        ] {
            code.push_str(&format!(
                "void {id}(){{k=\"{key}\";{}}}",
                guard(phase, "alias", &[9])
            ));
        }
        let rows = [
            "Supported\tregion\talias\tStartup argument via Send. Verified source set and null."
                .into(),
            "Supported\tregion\tbase\tStartup identity, checked.".into(),
            "RegionArgument49\tregion\talias\tSend\t9".into(),
        ];
        let check = |s: &str| verify(&tokens(s).unwrap(), &rows);
        check(&code).unwrap();
        for other in ["if(key==9){return wrong;}", "if(key==9){return base;}"] {
            assert!(check(&code.replace("return null;", other)).is_err());
        }
        assert!(check(&code.replace("return base;", "returnbase;")).is_err());
    }
}
