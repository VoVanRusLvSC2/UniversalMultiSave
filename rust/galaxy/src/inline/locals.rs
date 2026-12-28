use super::expressions::stream;
use crate::{frames::entry::ScalarText, Kind};
use std::collections::HashMap;

pub struct Local<'s> {
    pub kind: &'s str,
    pub shape: String,
    pub name: &'s str,
    pub value: Option<&'s str>,
}

pub fn declaration(line: &str) -> Result<Option<Local<'_>>, String> {
    let ts = stream(line)?;
    if ts.len() < 3
        || ts[0].kind != Kind::Name
        || ts[0].text == "return"
        || ts.last().unwrap().text != ";"
    {
        return Ok(None);
    }
    let mut j = 1;
    while j + 2 < ts.len()
        && ts[j].text == "["
        && ts[j + 2].text == "]"
        && ts[j + 1].text.bytes().all(|b| b.is_ascii_digit())
    {
        j += 3
    }
    if j + 1 >= ts.len() || ts[j].kind != Kind::Name {
        return Ok(None);
    }
    let value = if j + 2 == ts.len() {
        None
    } else if ts[j + 1].text == "=" && j + 3 < ts.len() {
        let text = ScalarText::new(line);
        Some(
            text.slice(ts[j + 2].start, ts.last().unwrap().start)
                .trim_end(),
        )
    } else {
        return Ok(None);
    };
    Ok(Some(Local {
        kind: ts[0].text,
        shape: ts[1..j].iter().map(|t| t.text).collect(),
        name: ts[j].text,
        value,
    }))
}

pub fn hoist(actions: &str) -> Result<(Vec<String>, String), String> {
    let mut output = vec![];
    let mut decl = vec![];
    let mut depth = 0usize;
    for line in actions.lines() {
        if line == "}" {
            depth = depth.checked_sub(1).ok_or("unbalanced closing brace")?
        }
        if let Some(local) = declaration(line)?.filter(|v| v.shape.matches('[').count() <= 1) {
            if depth != 0 || (!local.shape.is_empty() && local.value.is_some()) {
                return Err(format!("unsupported scoped local {}", local.name));
            }
            decl.push(format!("{}{} {};", local.kind, local.shape, local.name));
            if let Some(value) = local.value {
                output.push(format!("{} = {value};", local.name))
            }
        } else {
            output.push(line.to_owned())
        }
        if line.ends_with('{') {
            depth += 1
        }
    }
    Ok((decl, output.join("\n")))
}

pub fn rename(source: &str, aliases: &HashMap<String, String>) -> Result<String, String> {
    let mut out = String::new();
    let mut prev = 0;
    let mut rest = source.chars();
    let mut field = false;
    for token in stream(source)? {
        if !field && token.kind == Kind::Name {
            if let Some(alias) = aliases.get(token.text) {
                out.extend(rest.by_ref().take(token.start - prev));
                rest.by_ref().take(token.end - token.start).for_each(drop);
                out.push_str(alias);
                prev = token.end
            }
        }
        field = token.text == "."
    }
    out.push_str(rest.as_str());
    Ok(out)
}

pub fn default_value(kind: &str) -> Option<&'static str> {
    match kind {
        "bool" => Some("false"),
        "int" | "byte" => Some("0"),
        "fixed" => Some("0.0"),
        "string" => Some("\"\""),
        "text" => Some("StringToText(\"\")"),
        "point" | "playergroup" | "unit" | "unitgroup" | "soundlink" | "transmissionsource"
        | "camerainfo" | "color" | "timer" | "trigger" | "actor" | "bank" | "region" | "sound"
        | "wave" => Some("null"),
        _ => None,
    }
}
