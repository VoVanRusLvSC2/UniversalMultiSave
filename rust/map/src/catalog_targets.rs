//! Match catalog writes to upgrade effects without evaluating Galaxy operands.
//! Only simple scalar selectors may run early. Nested paths and link changes
//! continue through the runtime journal.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::{calls::Syntax, transfer::user_selectors::Site, Kind};
use unicode_casefold::UnicodeCaseFold;

pub const WRITERS: &[&str] = &[
    "CatalogLinkReplace",
    "CatalogFieldValueSet",
    "CatalogReferenceSet",
    "CatalogFieldValueModify",
    "CatalogReferenceModify",
    "libNtve_gf_CatalogFieldValueSetAsReal",
    "libNtve_gf_CatalogReferenceSetAsReal",
    "libNtve_gf_CatalogFieldValueModifyBasedOnDefaultValue",
    "libNtve_gf_CatalogReferenceModifyBasedOnDefaultValue",
];

type Key = [String; 3];
#[derive(Debug)]
pub struct Write {
    owner: String,
    name: String,
    player: String,
    target: Key,
    args: Vec<String>,
}

fn literal(value: &str) -> Option<&str> {
    let syntax = Syntax::parse(value).ok()?;
    let [token] = syntax.items.as_slice() else {
        return None;
    };
    if token.kind != Kind::String || token.text != value {
        return None;
    }
    value.strip_prefix('"')?.strip_suffix('"')
}

fn catalog(value: &str) -> Option<&str> {
    let syntax = Syntax::parse(value).ok()?;
    let [token] = syntax.items.as_slice() else {
        return None;
    };
    if token.kind != Kind::Name || token.text != value {
        return None;
    }
    value.strip_prefix("c_gameCatalog")
}

pub fn writes(sites: Vec<Site>) -> Vec<Write> {
    let mut rows = Vec::new();
    for (owner, name, args) in sites {
        let native = name.strip_prefix("UMSX_").unwrap_or(&name);
        if owner == format!("UMSX_{native}")
            || matches!(owner.as_str(), "UMSX_RewindFields" | "UMSX_LoadFields")
        {
            continue;
        }
        let mut target = Key::default();
        let mut player = String::new();
        if native.contains("Reference") && args.len() >= 2 {
            player.clone_from(&args[1]);
            if let Some(key) = literal(&args[0]) {
                let fields: Vec<_> = key.split(',').map(str::trim).map(str::to_string).collect();
                if let Ok(components) = fields.try_into() {
                    target = components;
                }
            }
        } else if native.contains("FieldValue") && args.len() >= 4 {
            player.clone_from(&args[3]);
            target[0] = catalog(&args[0]).unwrap_or_default().into();
            for index in [1, 2] {
                target[index] = literal(&args[index]).unwrap_or_default().into();
            }
        }
        rows.push(Write {
            owner,
            name,
            player,
            target,
            args,
        });
    }
    rows
}

impl Write {
    pub fn report(&self) -> Value {
        json!({"owner":self.owner,"call":self.name,"player":self.player,"target":self.target,"args":self.args})
    }
}

fn fold(value: &str) -> String {
    value.case_fold().collect()
}

pub fn overlaps(rows: &[Write], effects: Vec<(String, String)>) -> Value {
    let mut references: BTreeMap<Key, BTreeSet<String>> = BTreeMap::new();
    let mut paths = BTreeSet::new();
    for (reference, upgrade) in effects {
        let fields: Vec<_> = reference.splitn(3, ',').map(str::trim).map(fold).collect();
        if fields.len() == 3 && fields.iter().all(|s| !s.is_empty()) {
            paths.insert((fields[0].clone(), fields[2].clone()));
            references
                .entry(fields.try_into().unwrap())
                .or_default()
                .insert(upgrade);
        }
    }
    let mut sites = Vec::new();
    let mut counts = BTreeMap::new();
    for row in rows {
        let mut site = row.report();
        let key = row.target.each_ref().map(|s| fold(s));
        let level = if row.name.contains("LinkReplace") {
            "link"
        } else if let Some(candidates) = references.get(&key) {
            site["candidateUpgrades"] = json!(candidates);
            "literalOverlap"
        } else if key.iter().any(String::is_empty) {
            let [catalog, _, field] = key;
            if paths.contains(&(catalog, field)) {
                "computedEntrySameField"
            } else {
                "computed"
            }
        } else {
            "noExplicitMatch"
        };
        *counts.entry(level).or_insert(0usize) += 1;
        site["match"] = json!(level);
        sites.push(site);
    }
    json!({"parsed":true,"counts":counts,"sites":sites})
}

fn primitive(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub fn prime(rows: &[Write], sdk: &Value) -> (Vec<String>, Vec<String>) {
    let mut slots: BTreeMap<&Key, BTreeSet<Option<u8>>> = BTreeMap::new();
    let mut review = BTreeMap::new();
    if rows.is_empty() {
        return Default::default();
    }
    for row in rows {
        let constant = format!("c_gameCatalog{}", row.target[0]);
        if !row.target.iter().all(|s| primitive(s)) || sdk["core"][constant] != "int" {
            *review.entry(&row.name).or_insert(0usize) += 1;
            continue;
        }
        let player = &row.player;
        let seat = if player.len() <= 2 && player.bytes().all(|b| b.is_ascii_digit()) {
            player.parse::<u8>().ok().filter(|&p| p < 16)
        } else {
            None
        };
        slots.entry(&row.target).or_default().insert(seat);
    }
    let mut lines = vec![];
    for ([cat, entry, path], seats) in slots {
        let mut add = |first: &str, last: &str| {
            let code = include_str!("../../../src/ums_scenario/galaxy/PrimeCatalog.galaxy")
                .trim()
                .replace("{cat}", cat)
                .replace("{entry}", entry)
                .replace("{path}", path)
                .replace("{first}", first)
                .replace("{last}", last);
            lines.push(format!("    {code}"));
        };
        // One dynamic player subsumes all constant players for this cell.
        if seats.contains(&None) {
            add("0", "c_maxPlayers-1");
        } else {
            for seat in seats.into_iter().flatten() {
                let s = seat.to_string();
                add(&s, &s);
            }
        }
    }
    let mut report = vec![format!(
        "CatalogProbe\t{}\tNumeric scalar candidates checked at capture",
        lines.len()
    )];
    for (name, n) in review {
        report.push(format!(
            "CatalogReview\t{name}\t{n} computed, nested or link targets use runtime journal"
        ));
    }
    (lines, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_dynamic_selector_subsumes_constant_seats_without_replay() {
        let call = |p: &str| {
            (
                "Buy".into(),
                "CatalogReferenceSet".into(),
                vec!["\"Unit,A,Speed\"".into(), p.into(), "2".into()],
            )
        };
        let rows = writes(vec![call("1"), call("SelectPlayer()"), call("1")]);
        let (lines, _) = prime(&rows, &json!({"core":{"c_gameCatalogUnit":"int"}}));
        assert_eq!(lines.len(), 1);
        assert!(lines[0].ends_with(",0,c_maxPlayers-1);"));
        assert!(!lines[0].contains("SelectPlayer"));
    }
    #[test]
    fn literals_require_single_nodes() {
        assert_eq!(literal("\"b\"+f()"), None);
        assert_eq!(catalog("c_gameCatalogUnit+1"), None);
        assert_eq!(literal("\"a,b,c\""), Some("a,b,c"));
    }
}
