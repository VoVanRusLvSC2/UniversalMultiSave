//! Index definitions once, then compare the complete executable constructor.
//! A declaration or an unrelated call with the same name is not evidence.
use super::{
    invalid, io,
    phases::{linked, stream},
    Value,
};
use std::collections::{HashMap, HashSet};
use ums_galaxy::keys::binding_key;

pub(super) fn verify(data: &Value, script: &str) -> io::Result<()> {
    let plan = &data["fieldInventory"]["dialogBuilders"];
    let rows: Vec<(String, String, String)> = serde_json::from_value(plan["helpers"].clone())?;
    let private: Vec<String> = serde_json::from_value(plan["private"].clone())?;
    let modules: Vec<String> = serde_json::from_value(plan["modules"].clone())?;
    let words = stream(script)?;
    for group in ["selectors", "delayed"]
        .into_iter()
        .flat_map(|key| plan[key].as_array().into_iter().flatten())
    {
        for body in group.as_array().into_iter().flatten() {
            let code = linked(
                body.as_str()
                    .ok_or_else(|| invalid("Invalid selector code"))?,
            )?;
            let tokens = stream(&code)?;
            if tokens.is_empty()
                || words.windows(tokens.len()).filter(|w| *w == tokens).count() != 1
            {
                return Err(invalid(format!(
                    "Missing or duplicate selector {}",
                    code.lines().next().unwrap_or_default()
                )));
            }
        }
    }
    let seats: HashSet<_> = plan["captionSteps"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            r[0].as_str()
                .ok_or_else(|| invalid("Invalid shared caption"))
        })
        .collect::<io::Result<_>>()?;
    let labels: HashSet<_> = plan["captions"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(p, _)| p.as_str())
        .collect();
    if seats != labels {
        return Err(invalid("Shared constructor and seat transfers differ"));
    }
    for (path, recipe) in plan["captions"].as_object().into_iter().flatten() {
        let body = linked(
            recipe[2]
                .as_str()
                .ok_or_else(|| invalid("Invalid shared constructor"))?,
        )?;
        let expected = stream(&body)?;
        if expected.is_empty()
            || words
                .windows(expected.len())
                .filter(|w| *w == expected)
                .take(2)
                .count()
                != 1
        {
            return Err(invalid(format!(
                "Missing or duplicate shared constructor {path}"
            )));
        }
    }
    for row in plan["sharedSteps"].as_array().into_iter().flatten() {
        for key in ["constructor", "validator"] {
            let body = row[key]
                .as_str()
                .ok_or_else(|| invalid("Missing shared UI helper"))?;
            if key == "validator" && row["kind"] == "Control" && body.is_empty() {
                continue;
            }
            let code = linked(body)?.replace(
                "DataTableSetString(true,channel,",
                "DataTableSetString(true,UMSX_TableKey(channel),",
            );
            let expected = stream(&code)?;
            if expected.is_empty()
                || words
                    .windows(expected.len())
                    .filter(|w| *w == expected)
                    .take(2)
                    .count()
                    != 1
            {
                return Err(invalid(format!("Shared {key} differs for {}", row["path"])));
            }
        }
    }
    let mut defs = HashMap::new();
    for (i, pair) in words.windows(3).enumerate() {
        if matches!(pair[0], "void" | "bool")
            && pair[2] == "("
            && [
                "UMSX_UIA",
                "UMSX_ChildA",
                "UMSX_RetireA",
                "UMSX_ScalarA",
                "UMSF50_LayersA",
            ]
            .iter()
            .any(|prefix| pair[1].starts_with(prefix))
        {
            let tail = &words[i + 3..];
            if tail.iter().find(|w| matches!(**w, "{" | ";")) == Some(&"{")
                && defs.insert(pair[1], i).is_some()
            {
                return Err(invalid(format!("Duplicate dialog helper {}", pair[1])));
            }
        }
    }
    let mut seen = HashSet::new();
    let mut compare = |name: String, body: &str| -> io::Result<()> {
        let at = *defs
            .get(name.as_str())
            .ok_or_else(|| invalid(format!("Missing dialog helper {name}")))?;
        if !seen.insert(name.clone()) {
            return Err(invalid(format!("Repeated native dialog helper {name}")));
        }
        let text = linked(body)?;
        let expected = stream(&text)?;
        if expected.get(1) != Some(&name.as_str())
            || expected.last() != Some(&"}")
            || !words[at..].starts_with(&expected)
        {
            let j = words[at..]
                .iter()
                .zip(&expected)
                .take_while(|(a, b)| a == b)
                .count();
            return Err(invalid(format!(
                "Dialog helper {name} differs at token {j}, native {:?}, packed {:?}",
                expected.get(j),
                words.get(at + j)
            )));
        }
        Ok(())
    };
    if let Some(raw) = data.get("privateFactories") {
        let code: Vec<ums_galaxy::inventory::factories::Constructor> =
            serde_json::from_value(raw["code"].clone())?;
        let notes: Vec<String> = serde_json::from_value(raw["notes"].clone())?;
        let notes: Vec<_> = notes
            .into_iter()
            .filter(|s| s.starts_with("ScalarWidgetFactory\t"))
            .collect();
        if code.len() != notes.len() {
            return Err(invalid("Private constructor inventory mismatch"));
        }
        let mut emitted = HashMap::new();
        for module in &modules {
            let tokens = stream(module)?;
            if let Some(name) = tokens
                .get(1)
                .filter(|n| n.starts_with("UMSX_ScalarA") || n.starts_with("UMSF50_LayersA"))
            {
                if emitted.insert(*name, module).is_some() {
                    return Err(invalid(format!("Duplicate private UI helper {name}")));
                }
            }
        }
        let guards: Vec<String> = serde_json::from_value(raw["layers"][1].clone())?;
        for guard in &guards {
            let tokens = stream(guard)?;
            let name = tokens
                .get(1)
                .ok_or_else(|| invalid("Invalid layer guard"))?;
            let module = emitted
                .remove(*name)
                .ok_or_else(|| invalid(format!("Missing layer guard {name}")))?;
            if guard != module {
                return Err(invalid(format!("Changed layer guard {name}")));
            }
            compare(name.to_string(), module)?;
        }
        let mut differences = vec![];
        for ((path, (owner, body)), note) in code.into_iter().zip(notes) {
            let kind = if owner.is_empty() {
                "Dialog"
            } else {
                "Control"
            };
            if !note.starts_with(&format!("ScalarWidgetFactory\t{kind}\t{path}\t")) {
                return Err(invalid(format!(
                    "Wrong private constructor identity for {path}"
                )));
            }
            let name = format!("UMSX_Scalar{}", binding_key(&path, kind));
            let helper = format!("void {name}() {{\n{body}\n}}");
            let module = emitted
                .remove(name.as_str())
                .ok_or_else(|| invalid(format!("Missing emitted constructor {name}")))?;
            if stream(&helper)? != stream(module)? {
                return Err(invalid(format!("Constructor payload differs for {name}")));
            }
            if let Err(e) = compare(name, module) {
                differences.push(format!("{path}: {e}"));
            }
        }
        if !emitted.is_empty() {
            return Err(invalid("Unowned private UI helper"));
        }
        if !differences.is_empty() {
            return Err(invalid(differences.join("\n")));
        }
    }
    for (path, kind, body) in rows {
        let prefix = match kind.as_str() {
            "Dialog" => "UMSX_UI",
            "Control" => "UMSX_Child",
            _ => return Err(invalid("Invalid constructor type")),
        };
        compare(format!("{prefix}{}", binding_key(&path, &kind)), &body)?;
    }
    let mut releases = HashMap::new();
    for module in &modules {
        let tokens = stream(module)?;
        if let Some(name) = tokens.get(1).filter(|n| n.starts_with("UMSX_RetireA")) {
            if releases.insert(*name, module).is_some() {
                return Err(invalid("Duplicate retirement helper"));
            }
        }
    }
    for path in private {
        let name = format!("UMSX_Retire{}", binding_key(&path, "Dialog"));
        let body = releases
            .remove(name.as_str())
            .ok_or_else(|| invalid(format!("Missing retirement for {path}")))?;
        compare(name, body)?;
    }
    if !releases.is_empty()
        || defs.keys().any(|n| {
            (n.starts_with("UMSX_ChildA")
                || n.starts_with("UMSX_ScalarA")
                || n.starts_with("UMSF50_LayersA"))
                && !seen.contains(*n)
        })
    {
        return Err(invalid("Unowned retirement or omitted child constructor"));
    }
    Ok(())
}

#[test]
fn rejects_missing_duplicate_and_changed_children() {
    let name = format!("UMSX_Child{}", binding_key("child", "Control"));
    let body = format!("void {name}() {{ Create(1); }}");
    let data = serde_json::json!({"fieldInventory":{"dialogBuilders":{"helpers":[["child","Control",body]],"private":[],"modules":[]}}});
    verify(&data, &body).unwrap();
    for changed in [
        body.repeat(2),
        body.replace("1);", "2);"),
        format!("void {name}();"),
    ] {
        assert!(verify(&data, &changed).is_err());
    }
}

#[test]
fn rejects_stale_delayed_target_or_repeated_dispatch() {
    let code = "bool SaveClick() { return selected == current; }";
    let data = serde_json::json!({"fieldInventory":{"dialogBuilders":{
        "helpers":[],"private":[],"modules":[],"delayed":[[code],[],[]]}}});
    verify(&data, code).unwrap();
    assert!(verify(&data, &code.replace("current", "old")).is_err());
    assert!(verify(&data, &code.repeat(2)).is_err());
}

#[test]
fn rejects_constructor_without_seat_transfers() {
    let data = serde_json::json!({"fieldInventory":{"dialogBuilders":{"helpers":[],"private":[],"modules":[],"captions":{"label[i0]":["parent","anchor","int Build(){return 1;}"]},"captionSteps":[]}}});
    assert!(verify(&data, "int Build(){return 1;}").is_err());
}

/// Match complete calls, including index expressions and the getter kind.
/// Keys alone would hide a wrong slot or the loss of one repeated assignment.
fn claims(source: &str) -> io::Result<Vec<String>> {
    let words = stream(source.trim_start_matches('\u{feff}'))?;
    let mut result = vec![];
    for (i, pair) in words.windows(2).enumerate() {
        if pair != ["UMSL47_Claim", "("] || i > 0 && words[i - 1] == "int" {
            continue;
        }
        let mut depth = 1;
        let mut end = i + 2;
        while depth > 0 {
            match words.get(end) {
                Some(&"(") => depth += 1,
                Some(&")") => depth -= 1,
                None => return Err(invalid("Unterminated private UI claim")),
                _ => {}
            }
            end += 1;
        }
        result.push(words[i..end].join(" "));
    }
    Ok(result)
}

pub(super) fn include_claims(data: &Value, root: &std::path::Path) -> io::Result<()> {
    let base = root.canonicalize()?;
    let mut verified = 0;
    for part in data["includes"].as_array().into_iter().flatten() {
        let local = part[1]
            .as_str()
            .ok_or_else(|| invalid("Invalid private UI source"))?;
        if !local.contains("UMSL47_Claim") {
            continue;
        }
        let name = part[0]
            .as_str()
            .ok_or_else(|| invalid("Invalid private UI path"))?;
        let path = base.join(name).canonicalize()?;
        if !path.starts_with(&base) {
            return Err(invalid("Private include outside archive"));
        }
        let native = claims(local)?;
        let packed = claims(&std::fs::read_to_string(path)?)?;
        if native != packed {
            let at = native
                .iter()
                .zip(&packed)
                .take_while(|(a, b)| a == b)
                .count();
            return Err(invalid(format!(
                "Private UI assignment {at} differs in {name} ({} vs {}): native {:?}, packed {:?}",
                native.len(),
                packed.len(),
                native.get(at),
                packed.get(at)
            )));
        }
        verified += native.len();
        println!("{} matched private UI assignments", native.len());
    }
    if verified == 0
        && data["privateFactories"]["code"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
    {
        return Err(invalid("Private constructors have no source assignments"));
    }
    Ok(())
}
#[test]
fn compares_claim_axes_and_duplicate_sites() {
    let call = r#"UMSL47_Claim("a"+IntToString(i),true,Get());"#;
    let a = claims(call).unwrap();
    assert_eq!(a.len(), 1);
    assert_ne!(a, claims(&call.replace("(i)", "(j)")).unwrap());
    assert_ne!(a, claims(&call.repeat(2)).unwrap());
    assert!(claims(&format!("// {call}")).unwrap().is_empty());
}

#[test]
fn private_modules_must_exist_and_match_their_payloads() {
    let name = format!("UMSX_Scalar{}", binding_key("panel", "Dialog"));
    let body = "Create(0);";
    let helper = format!("void {name}() {{ {body} }}");
    let guard = "bool UMSF50_LayersA123() { return Check(4); }";
    let script = format!("{guard}\n{helper}");
    let mut data = serde_json::json!({
        "privateFactories":{"code":[["panel",["",body]]],"notes":["ScalarWidgetFactory\tDialog\tpanel\tdetail"],"layers":[[],[guard]]},
        "fieldInventory":{"dialogBuilders":{"helpers":[],"private":[],"modules":[guard,helper],"captions":{},"captionSteps":[]}}
    });
    verify(&data, &script).unwrap();
    assert!(verify(&data, &script.replace("Check(4)", "Check(5)")).is_err());
    data["fieldInventory"]["dialogBuilders"]["modules"] = serde_json::json!([guard]);
    assert!(verify(&data, &script).is_err());
}
