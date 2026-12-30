//! A localized region name can be absent from the editor's index. Record the
//! object returned at startup, preserving duplicates and authored directions.
use crate::{
    calls::Syntax, frames::registrations::patch, schema::quoted, source::ScalarText,
    vision::hooks::Site,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub const EVENT: &str = "TriggerAddEventUnitRegion";
pub const WRAPPED: &str = "UMSX_TriggerAddEventUnitRegion";
pub type Bindings = BTreeMap<String, (usize, String, usize, String)>;
pub type Output = (String, String, Bindings);

pub fn eligible(original: &str, code: &str, runtime: &str, libs: &[String], ids: &[i64]) -> bool {
    (1..=512).contains(&ids.len())
        && original.contains("RegionFromName")
        && original.contains(EVENT)
        && ![original, code, runtime]
            .into_iter()
            .chain(libs.iter().map(String::as_str))
            .any(|s| s.contains("UMSN50_") || s.contains("umsn50"))
        && !libs.iter().any(|s| {
            [EVENT, "RegionFromName", "RegionFromId"]
                .iter()
                .any(|v| s.contains(v))
        })
}
#[derive(Debug)]
struct Row {
    literal: String,
    enter: String,
    span: (usize, usize),
}
impl Row {
    fn key(&self) -> (&str, &str) {
        (&self.literal, &self.enter)
    }
    fn label(&self) -> &str {
        &self.literal[1..self.literal.len() - 1]
    }
}

// UMS12 fingerprints the historical tuple spelling, including the comma
// for a single registration. This must remain compatible across compilers.
fn digest(rows: &[Row]) -> String {
    let mut repr = String::from("(");
    for (i, row) in rows.iter().enumerate() {
        if i != 0 {
            repr.push_str(", ");
        }
        repr.push('(');
        quoted(&mut repr, &row.literal);
        repr.push_str(", ");
        quoted(&mut repr, &row.enter);
        repr.push(')');
    }
    if rows.len() == 1 {
        repr.push(',');
    }
    repr.push(')');
    format!("{:x}", Sha256::digest(repr))
}

#[derive(Default)]
pub struct Groups(BTreeMap<String, Vec<Row>>);
impl Groups {
    pub fn parse(source: &str, mut calls: Vec<Site>) -> Option<Self> {
        let syntax = Syntax::parse(source).ok()?;
        let mut groups = Self::default();
        calls.sort_unstable();
        for (start, _, name) in calls {
            let i = syntax
                .items
                .binary_search_by_key(&start, |t| t.start)
                .ok()?;
            if !matches!(name.as_str(), EVENT | WRAPPED) || syntax.items[i].text != name {
                return None;
            }
            let end = syntax.closes.get(i + 1).copied()?;
            let Some(tokens) = syntax.items.get(i + 1..=end + 1) else {
                continue;
            };
            let words = tokens.iter().map(|t| t.text).collect::<Vec<_>>();
            if let ["(", field, ",", "null", ",", "RegionFromName", "(", literal, ")", ",", enter @ ("true" | "false"), ")", ";"] =
                words.as_slice()
            {
                if literal.len() >= 2 && literal.starts_with('"') && literal.ends_with('"') {
                    groups.0.entry((*field).into()).or_default().push(Row {
                        literal: (*literal).into(),
                        enter: (*enter).into(),
                        span: (tokens[5].start, tokens[9].start),
                    });
                }
            }
        }
        Some(groups)
    }
    pub fn labels(&self) -> BTreeSet<String> {
        self.0
            .values()
            .flatten()
            .map(|r| r.label().into())
            .collect()
    }
    pub fn bind(
        &self,
        calls: Vec<Site>,
        code: &mut String,
        runtime: &mut String,
        libs: &[String],
        regions: (&[i64], &BTreeSet<String>),
        owners: &BTreeMap<String, String>,
    ) -> Result<Bindings, String> {
        let Some(after) = Self::parse(code, calls) else {
            return Ok(Bindings::new());
        };
        let (ids, missing) = regions;
        let mut bindings = Bindings::new();
        let mut definitions = String::new();
        let mut edits = vec![];
        let text = ScalarText::new(code);
        for (field, rows) in &self.0 {
            let (Some(callback), Some(current)) = (owners.get(field), after.0.get(field)) else {
                continue;
            };
            if rows.len() > 80
                || !rows.iter().any(|r| missing.contains(r.label()))
                || libs
                    .iter()
                    .any(|s| s.contains(field) || s.contains(callback))
                || !rows.iter().map(Row::key).eq(current.iter().map(Row::key))
            {
                continue;
            }
            let n = bindings.len() + 1;
            definitions.push_str(
                &galaxy!("NamedInput50")
                    .replace("@id", &n.to_string())
                    .replace("@field", field)
                    .replace("@size", &rows.len().to_string()),
            );
            for row in current {
                let (start, end) = row.span;
                edits.push((
                    start,
                    end,
                    format!("UMSN50_Read{n}({field},{})", text.slice(start, end)),
                ));
            }
            bindings.insert(
                field.clone(),
                (n, callback.clone(), rows.len(), digest(rows)),
            );
        }
        if !bindings.is_empty() {
            let resolver = ids
                .iter()
                .map(|i| {
                    galaxy!("NamedAreaRow50")
                        .trim_end()
                        .replace("@index", &i.to_string())
                        .replace("@code", &(i128::from(*i) + 2).to_string())
                })
                .collect::<Vec<_>>()
                .join("\n");
            *code = patch(code, edits)?;
            runtime.insert_str(
                0,
                &(galaxy!("NamedAreas50").replace("@ids", &resolver) + &definitions),
            );
        }
        Ok(bindings)
    }
    pub fn owners(&self, plans: &serde_json::Value) -> BTreeMap<String, String> {
        self.0
            .iter()
            .filter_map(|(field, rows)| {
                let [callback, events] = plans.get(field)?.as_array()?.as_slice() else {
                    return None;
                };
                let events = events.as_array()?;
                (events.len() == rows.len() && events.iter().all(|v| v == EVENT))
                    .then_some((field.clone(), callback.as_str()?.into()))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sites(s: &str) -> Vec<Site> {
        let syntax = Syntax::parse(s).unwrap();
        syntax
            .calls("")
            .filter(|c| matches!(c.name, EVENT | WRAPPED))
            .map(|c| (c.start, c.end, c.name.into()))
            .collect()
    }
    #[test]
    fn selector_order_and_digest_survive_localization_and_wrappers() {
        let one = r#"TriggerAddEventUnitRegion(t,null,RegionFromName("Север"),true);"#;
        let two = one.replace("true", "false");
        let text = format!("{one}{two}");
        let single = Groups::parse(one, sites(one)).unwrap();
        assert_eq!(
            digest(&single.0["t"]),
            "7b90eb21261418be16d6e25b18af0777605812fdb94649b8ba0de89bb463a31d"
        );
        let before = Groups::parse(&text, sites(&text)).unwrap();
        let owners = before.owners(&serde_json::json!({"t":["watch",[EVENT,EVENT]]}));
        let missing = before.labels();
        assert!(before
            .owners(&serde_json::json!({"t":["watch",[EVENT]]}))
            .is_empty());
        for (mut code, expected) in [
            (format!("{two}{one}"), 0),
            (text.repeat(2), 0),
            (text.replace("Север", "Юг"), 0),
            (text.replace(EVENT, WRAPPED), 1),
        ] {
            let previous = code.clone();
            let mut runtime = String::new();
            let bindings = before
                .bind(
                    sites(&code),
                    &mut code,
                    &mut runtime,
                    &[],
                    (&[4, 9], &missing),
                    &owners,
                )
                .unwrap();
            assert_eq!(bindings.len(), expected);
            if expected == 0 {
                assert_eq!(code, previous);
                assert!(runtime.is_empty());
            } else {
                assert_eq!(code.matches("UMSN50_Read1(t,").count(), 2);
                assert_eq!(bindings["t"].2, 2);
            }
        }
    }
}
