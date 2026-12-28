//! Borrow the current main actor from a live unit on restore. Do not retain
//! a raw engine handle or resend messages whose branch was never reached.
use super::{Pair, Value};

#[derive(Default)]
pub struct Borrowed {
    pub source: String,
    pub origins: Vec<Pair>,
    pub declarations: Vec<String>,
    pub cells: Vec<Pair>,
    pub replay: Vec<String>,
}

fn text<'a>(item: &'a Value, key: &str) -> Result<&'a str, String> {
    item[key]
        .as_str()
        .ok_or_else(|| format!("missing actor {key}"))
}

pub fn lower(
    actions: &str,
    declarations: &str,
    raw: &str,
    offset: usize,
) -> Result<Borrowed, String> {
    let mut plans: Vec<Value> = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let mut output = Borrowed::default();
    let mut lines = actions.lines().map(String::from).collect::<Vec<_>>();
    let reserved = |name: &str| actions.contains(name) || declarations.contains(name);
    let size = lines.len();
    let at = |line: usize| {
        line.checked_sub(offset)
            .filter(|i| *i < size)
            .ok_or("invalid actor binding span")
    };
    for (i, item) in plans.iter_mut().enumerate() {
        let origins: Vec<(usize, usize)> =
            serde_json::from_value(item["origins"].take()).map_err(|e| e.to_string())?;
        let messages: Vec<Vec<Value>> =
            serde_json::from_value(item["messages"].take()).map_err(|e| e.to_string())?;
        if messages.is_empty() || messages.len() > 30 || origins.is_empty() {
            return Err("invalid actor message count".into());
        }
        let name = text(item, "name")?;
        let synthetic = item["synthetic"].as_bool().unwrap_or(false);
        let unit = if synthetic {
            let key = format!("uwHost47_{i}");
            if reserved(&key) {
                return Err("reserved actor unit name".into());
            }
            output.declarations.push(format!("unit {key};"));
            key
        } else {
            text(item, "unit")?.to_owned()
        };
        let mask = format!("uwBorrowed47_{i}");
        if reserved(&mask) {
            return Err("reserved actor mask name".into());
        }
        output.origins.push((name.into(), unit.clone()));
        for (_, line) in origins {
            let target = &mut lines[at(line)?];
            if synthetic {
                if target.matches("UnitLastCreated()").count() != 1 {
                    return Err("ambiguous actor unit origin".into());
                }
                *target = format!(
                    "{unit}=UnitLastCreated();\n{}",
                    target.replace("UnitLastCreated()", &unit)
                )
            }
            target.push_str(&format!("\n{mask}=0;"));
        }
        let begin = super::PARTS["borrow"]
            .replace("$unit", &unit)
            .replace("$name", name);
        output.replay.extend(begin.lines().map(String::from));
        for (n, args) in messages.iter().enumerate() {
            let [line, message, computed @ ..] = args.as_slice() else {
                return Err("missing actor message".into());
            };
            let pos = line
                .as_u64()
                .and_then(|v| usize::try_from(v).ok())
                .ok_or("invalid actor line")?;
            let target = &mut lines[at(pos)?];
            let mut statement = message.as_str().ok_or("invalid actor message")?.to_owned();
            if target.trim() != statement {
                return Err("ambiguous actor message statement".into());
            }
            if let Some(expr) = computed.first() {
                let key = format!("uwMsg47_{i}_{n}");
                if reserved(&key) {
                    return Err("reserved actor message name".into());
                }
                let value = expr.as_str().ok_or("invalid actor message value")?;
                output.declarations.push(format!("string {key};"));
                output.cells.push(("string".into(), key.clone()));
                statement = format!("ActorSend({name},{key});");
                *target = format!("{key}={value};\n{statement}");
            }
            let bit = 1u32 << n;
            target.push_str(&format!("\n{mask}={mask}|{bit};"));
            output.replay.push(
                super::PARTS["replay"]
                    .replace("$mask", &mask)
                    .replace("$bit", &bit.to_string())
                    .replace("$message", &statement),
            )
        }
        output.replay.push("}".into());
        output.cells.push(("unit".into(), unit));
        output.declarations.push(format!("int {mask};"));
        output.cells.push(("int".into(), mask));
    }
    output.source = lines.join("\n");
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_replays_realized_values_on_live_unit() {
        let plan = r#"[{"name":"a","synthetic":true,"origins":[[2,3]],"messages":[[4,"ActorSend(a,Scale());","Scale()"]]}]"#;
        let src = "a=libNtve_gf_MainActorofUnit(UnitLastCreated());\nActorSend(a,Scale());";
        let result = lower(src, "", plan, 3).unwrap();
        assert_eq!(result.source.matches("UnitLastCreated()").count(), 1);
        assert_eq!(result.source.matches("Scale()").count(), 1);
        let replay = result.replay.join("\n");
        assert!(!replay.contains("Scale()"));
        assert!(replay.contains("UnitIsAlive(uwHost47_0)") && replay.contains("uwBorrowed47_0&1"));
        assert!(lower(src, "", plan, 4).is_err());
    }
}
