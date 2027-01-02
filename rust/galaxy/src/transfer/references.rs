//! A closed set of owners is encoded with one-based ordinals. Check identity
//! before applying coordinates so a damaged ordinal cannot redirect a region.
use super::{Plan, Row, Statement};

/// Only a selected, emitted startup callback with the same identity can
/// own a nullable alias. Return guards in deterministic bank-check order.
pub fn callback_guards(
    fixed: &super::Routes,
    external: &super::Routes,
    modes: &super::Routes,
    aliases: &std::collections::BTreeMap<String, Vec<String>>,
) -> (Vec<String>, super::Routes) {
    let proven = fixed
        .iter()
        .filter(|(k, v)| external.get(*k) == Some(*v))
        .collect::<std::collections::BTreeMap<_, _>>();
    let guards = proven.iter().map(|(key, callback)| {
        let condition = format!(r#"{key}==null || TriggerGetFunction({key})!="{callback}""#);
        let condition = match modes.get(*key).filter(|s| !s.is_empty()) {
            Some(mode) => format!("{mode} && ({condition})"),
            None => condition,
        };
        format!(r#"    if ({condition}) {{ DataTableSetString(true,"UMS.Block","Incompatible library trigger {key}"); return false; }}"#)
    }).collect();
    let notes = aliases.iter().filter(|(_,ids)| !ids.is_empty() && ids.iter().all(|n| proven.contains_key(n)))
        .map(|(key,ids)| (key.clone(),format!("Supported\ttrigger\t{key}\tNullable callback reference with {} startup owners checked before load and after rebinding",ids.len()))).collect();
    (guards, notes)
}

pub fn reference(kind: &str, v: &str, keys: &[String], save: bool, key_line: &str) -> Statement {
    let label = v.strip_prefix("@global@").unwrap_or(v);
    let mut out = Statement::default();
    let mut code = vec![];
    let targets = keys
        .iter()
        .enumerate()
        .map(|(i, id)| {
            (
                i + 2,
                id,
                if kind == "region" {
                    format!("RegionFromId({id})")
                } else {
                    id.clone()
                },
            )
        })
        .collect::<Vec<_>>();
    if save {
        code.push(format!("if ({v}==null) {{ UMS_SaveInt(k,1); }}"));
        for (n, _, target) in &targets {
            code.push(format!("else if ({v}=={target}) {{ UMS_SaveInt(k,{n}); }}"));
        }
        code.push(format!(r#"else {{ DataTableSetString(true,"UMS.Block","Unexpected {kind} target {label}"); return; }}"#));
        out.checks.extend([key_line.into(),"        mask=UMS_LoadInt(k);".into(),format!(r#"        if (mask<1 || mask>{}) {{ DataTableSetString(true,"UMS.Block","Invalid {kind} target {label}"); return false; }}"#,keys.len()+1)]);
        if kind == "region" {
            out.checks.push(r#"        if (mask>1 && libA55E0401_gf_GuiGet("P"+k+"Area")=="") { DataTableSetString(true,"UMS.Block","Missing region coordinates "+k); return false; }"#.into());
            for (n, id, target) in &targets {
                out.checks.push(format!(r#"        if (mask=={n} && {target}==null) {{ DataTableSetString(true,"UMS.Block","Missing placed region {id} for {label}"); return false; }}"#));
            }
        }
    } else {
        code.push(format!("mask=UMS_LoadInt(k); if (mask==1) {{ {v}=null; }}"));
        for (n, _, target) in &targets {
            code.push(format!("else if (mask=={n}) {{ {v}={target}; }}"));
        }
        if matches!(kind, "region" | "trigger") {
            for (n, _, target) in &targets {
                code.push(format!(r#"if (mask=={n} && ({v}==null || {v}!={target})) {{ DataTableSetString(true,"UMS.VerifyError","Invalid {kind} alias {label}"); return; }}"#));
            }
        }
    }
    if kind == "region" {
        code.push(format!(
            r#"if ({v}!=null) {{ UMS_RegionState(k+"Area",{v},{save}); }}"#
        ));
    }
    out.code = code.join(" ");
    out
}

pub fn witness(v: &str, keys: &[String], key_line: &str) -> Result<Statement, String> {
    let mut cases = vec![];
    let mut matches = vec![r#"(mask==1 && UMS_LoadInt(k+"Origin")==1)"#.to_owned()];
    for (i, key) in keys.iter().enumerate() {
        let id = key
            .parse::<i64>()
            .ok()
            .and_then(|n| n.checked_add(2))
            .ok_or_else(|| format!("invalid area ID {key}"))?;
        cases.push(format!(
            r#"else if ({v}==RegionFromId({key})) {{ UMS_SaveInt(k+"Origin",{id}); }}"#
        ));
        matches.push(format!(
            r#"(mask=={} && UMS_LoadInt(k+"Origin")=={id})"#,
            i + 2
        ));
    }
    let checks = vec![
        key_line.into(),
        "mask=UMS_LoadInt(k);".into(),
        format!(
            r#"if (!({})) {{ DataTableSetString(true,"UMS.Block","Invalid region identity "+k); return false; }}"#,
            matches.join(" || ")
        ),
    ];
    Ok(Statement {
        code: galaxy!("AreaWitness50")
            .trim()
            .replace("@table", &cases.join(" "))
            .replace("@field", v),
        checks,
        ..Default::default()
    })
}

pub fn empty(phase: &str, kind: &str, value: &str) -> Result<String, String> {
    let template = match phase {
        "Save" => galaxy!("NullHandleSave49"),
        "Load" => galaxy!("NullHandleLoad49"),
        "Check" => galaxy!("NullHandleCheck49"),
        _ => return Err(format!("invalid empty handle phase {phase}")),
    };
    Ok(template.trim().replace("@field", value).replace(
        "@empty",
        match kind {
            "TimerWindow" => "c_timerWindowNone",
            "Cutscene" => "c_cutsceneNone",
            "Objective" => "c_invalidObjectiveId",
            _ => "null",
        },
    ))
}

impl Plan {
    pub fn handle(&self, row: &Row) -> Result<Option<Statement>, String> {
        let v = &row.field;
        let path = &row.path;
        let save = row.save();
        let kind = row.kind.as_str();
        let mut out = Statement::default();
        if self.absent.contains(path)
            && matches!(
                kind,
                "sound" | "region" | "TimerWindow" | "Cutscene" | "Objective"
            )
        {
            if save {
                row.check(&mut out.checks, [empty("Check", kind, v)?]);
            }
            out.code = empty(if save { "Save" } else { "Load" }, kind, v)?;
        } else if let Some(owner) = self.derived.get(path) {
            let owner = if self.conflicts.contains(owner) {
                format!("@global@{owner}")
            } else {
                owner.clone()
            };
            let wave = kind == "wave";
            let factory = if kind == "actorscope" {
                "ActorScopeFromUnit"
            } else {
                "UMS47_ResolveWave"
            };
            let src = if save {
                galaxy!("UnitHandleSave")
            } else {
                galaxy!("UnitHandleLoad")
            };
            let mut stmt = src.trim().to_owned();
            if wave && !save {
                stmt = stmt.replace("@factory(@owner)", "@factory(@owner,k)");
            }
            out.code = stmt
                .replace("@capture", if wave { galaxy!("WaveCapture") } else { "" })
                .replace("@verify", if wave { galaxy!("WaveVerify") } else { "" })
                .replace("@field", v)
                .replace("@factory", factory)
                .replace("@owner", &owner);
        } else if let Some(factory) = self.literal_handles.get(path) {
            let src = if save {
                galaxy!("LiteralHandleSave")
            } else {
                galaxy!("LiteralHandleLoad")
            };
            out.code = src.trim().replace("@field", v).replace("@factory", factory);
        } else if let Some(keys) = self.static_refs.get(path) {
            out = reference(kind, v, keys, save, &row.key_line);
            if save && self.area_aliases.contains(path) {
                let proof = witness(v, keys, &row.key_line)?;
                out.code.push(' ');
                out.code.push_str(&proof.code);
                out.checks.extend(proof.checks);
            }
        } else {
            return Ok(None);
        }
        if save && (self.derived.contains_key(path) || self.literal_handles.contains_key(path)) {
            out.checks.extend([
                row.key_line.clone(),
                galaxy!("LiteralHandleCheck").trim_end().to_owned(),
            ]);
        }
        Ok(Some(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aliases_require_every_emitted_owner_and_preserve_mode_gates() {
        let fixed = [("a".into(), "fa".into()), ("b".into(), "fb".into())].into();
        let external = [("a".into(), "fa".into()), ("b".into(), "changed".into())].into();
        let aliases = [
            ("complete".into(), vec!["a".into()]),
            ("missing".into(), vec!["a".into(), "c".into()]),
            ("changed".into(), vec!["b".into()]),
            ("empty".into(), vec![]),
        ]
        .into();
        let (guards, notes) = callback_guards(
            &fixed,
            &external,
            &[("a".into(), "active".into())].into(),
            &aliases,
        );
        assert_eq!(guards.len(), 1);
        assert!(guards[0].contains(r#"active && (a==null || TriggerGetFunction(a)!="fa")"#));
        assert_eq!(notes.len(), 1);
        assert!(notes.contains_key("complete"));
    }

    #[test]
    fn verify_identity_before_region_offset() {
        let ids = ["2".into(), "14".into()];
        let body = reference("region", "area", &ids, false, "").code;
        assert!(
            body.find("area!=RegionFromId(14)").unwrap() < body.find("UMS_RegionState").unwrap()
        );
        let validation = witness("area", &ids, "key").unwrap();
        assert!(validation.checks[2].contains(r#"mask==3 && UMS_LoadInt(k+"Origin")==16"#));
        assert!(witness("area", &["?".into()], "key").is_err());
    }
}
