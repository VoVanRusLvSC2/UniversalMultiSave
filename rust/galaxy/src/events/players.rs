//! Bind startup EventPlayer reads to the existing per-listener seat journal.
//! Match exact operands in both the lowered map and the final linked script.
use crate::{
    calls::Syntax,
    field_schema::{Schema, Value},
    frames::registrations::patch,
    keys::binding_key,
    packed::{delimiters, positions, tokens, Words},
};
use std::collections::BTreeMap;

const HELPERS: &str = galaxy!("PlayerSelectors");
const PROPERTY: &str = "TriggerAddEventPlayerPropChange";
const PREFIX: &str = "PlayerBinding\t";

#[derive(Default)]
struct PlayerSites<'a> {
    sites: BTreeMap<&'a str, Vec<Vec<String>>>,
    receipts: Vec<&'a str>,
    wrappers: bool,
}

impl<'a> PlayerSites<'a> {
    fn parse(rows: &'a [String]) -> Result<Self, String> {
        let mut plan = Self::default();
        for row in rows.iter().filter_map(|s| s.strip_prefix(PREFIX)) {
            let mut fields = row.split('\t');
            let (Some(owner), Some(_), Some(selectors)) =
                (fields.next(), fields.next(), fields.next())
            else {
                return Err("Malformed player binding".into());
            };
            for item in selectors.split(';') {
                let mut parts = item.splitn(3, ',');
                let (Some(event), Some("EventPlayer()"), Some(args)) =
                    (parts.next(), parts.next(), parts.next())
                else {
                    continue;
                };
                let arity = match event {
                    PROPERTY => 1,
                    "TriggerAddEventKeyPressed" => 5,
                    "TriggerAddEventPlayerEffectUsed" => 1,
                    _ => return Err(format!("Unknown player selector {event}")),
                };
                if args.split('|').count() != arity || args.is_empty() {
                    return Err("Invalid selector arguments".into());
                }
                plan.wrappers |= event != PROPERTY;
                let expression =
                    format!("{event}({owner},EventPlayer(),{});", args.replace('|', ","));
                plan.sites.entry(owner).or_default().push(
                    tokens(&expression)?
                        .into_iter()
                        .map(str::to_string)
                        .collect(),
                );
            }
            if plan.sites.contains_key(owner) {
                plan.receipts.push(row);
            }
        }
        Ok(plan)
    }

    fn match_sites(&self, words: Words, linked: bool) -> Result<Vec<usize>, String> {
        let ends = delimiters(words)?;
        let mut seen = BTreeMap::new();
        let mut wrap = Vec::new();
        for (i, w) in words.windows(7).enumerate() {
            let name = w[0].strip_prefix("UMSX_").unwrap_or(w[0]);
            if !name.starts_with("TriggerAddEvent")
                || w[1] != "("
                || w[3..7] != [",", "EventPlayer", "(", ")"]
            {
                continue;
            }
            let Some(sequence) = self.sites.get(w[2]) else {
                continue;
            };
            let index = seen.entry(w[2]).or_insert(0usize);
            let mismatch = || format!("Player registration changed for {}", w[2]);
            let expected = sequence.get(*index).ok_or_else(mismatch)?;
            if name != expected[0]
                || words
                    .get(i + 1..ends[i + 1] + 2)
                    .is_none_or(|args| args != &expected[1..])
            {
                return Err(mismatch());
            }
            if linked && w[0] == name {
                return Err(mismatch());
            }
            // Property listeners already go through the native observer.
            if !linked && name != PROPERTY {
                if w[0] != name {
                    return Err(mismatch());
                }
                wrap.push(i);
            }
            *index += 1;
        }
        for (owner, sequence) in &self.sites {
            if seen.get(owner) != Some(&sequence.len()) {
                return Err(format!("Missing player registrations for {owner}"));
            }
        }
        Ok(wrap)
    }
}

pub fn install(
    code: &mut String,
    runtime: &mut String,
    rows: &[String],
    schema: &mut Schema,
) -> Result<(), String> {
    let plan = PlayerSites::parse(rows)?;
    if plan.sites.is_empty() {
        return Ok(());
    }
    let src = code.trim_start_matches('\u{feff}');
    let offset = code[..code.len() - src.len()].chars().count();
    let syntax = Syntax::parse(src)?;
    let words = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let edits = plan
        .match_sites(&words, false)?
        .into_iter()
        .map(|i| {
            let t = &syntax.items[i];
            (t.start + offset, t.end + offset, format!("UMSX_{}", t.text))
        })
        .collect();
    *code = patch(code, edits)?;
    if plan.wrappers {
        runtime.push('\n');
        runtime.push_str(HELPERS);
        runtime.push('\n');
    }
    for receipt in plan.receipts {
        schema.add("startup-player-v1", &[Value::Text(receipt.into())]);
    }
    Ok(())
}

pub fn verify(words: Words, rows: &[String]) -> Result<(), String> {
    let plan = PlayerSites::parse(rows)?;
    if plan.sites.is_empty() {
        return Ok(());
    }
    plan.match_sites(words, true)?;
    let unique = |code: &str| -> Result<(), String> {
        if positions(words, &tokens(code)?).count() != 1 {
            return Err(format!("Missing or repeated player proof {code}"));
        }
        Ok(())
    };
    if plan.wrappers {
        unique(HELPERS)?;
    }
    for receipt in plan.receipts {
        let mut fields = receipt.split('\t');
        let owner = fields.next().unwrap();
        let callback = fields.next().unwrap();
        let n = fields.next().unwrap().split(';').count();
        let key = binding_key(owner, "trigger");
        for save in [true, false] {
            unique(&format!(
                r#"UMSX_PlayerEventSnapshot(k,{owner},"{callback}",{n},{save})"#
            ))?;
        }
        if !words.contains(&format!("\"{key}\"").as_str()) {
            return Err(format!("Missing trigger key for {owner}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_operands_order_and_multiplicity_are_required_after_lowering() {
        let rows=vec!["PlayerBinding\towner\tCallback\tTriggerAddEventPlayerEffectUsed,EventPlayer(),\"health\";TriggerAddEventKeyPressed,EventPlayer(),c_key9|true|1|1|1".into()];
        let source="// λ\nvoid Init(){TriggerAddEventPlayerEffectUsed(owner, EventPlayer(), \"health\"); TriggerAddEventKeyPressed(owner,EventPlayer(),c_key9,true,1,1,1);}";
        let mut code = source.to_owned();
        let mut runtime = String::new();
        install(&mut code, &mut runtime, &rows, &mut Schema::default()).unwrap();
        assert_eq!(code.matches("EventPlayer()").count(), 2);
        assert_eq!(
            runtime
                .matches("UMSX_RecordPlayerEvent(handler,seat);")
                .count(),
            2
        );
        let plan = PlayerSites::parse(&rows).unwrap();
        assert!(plan.match_sites(&tokens(&code).unwrap(), true).is_ok());
        for bad in [
            source.into(),
            code.replace("true,1", "false,1"),
            code.replace("health", "mana"),
            code.replace("EventPlayer()", "1"),
            code.replace("owner", "other"),
            format!("{code}{code}"),
        ] {
            assert!(plan.match_sites(&tokens(&bad).unwrap(), true).is_err());
        }
    }
}
