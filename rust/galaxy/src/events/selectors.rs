//! Bind evaluated key and unit selectors only at unique startup registrations.
//! Recovery establishes ownership. The syntax index preserves the exact
//! operands and Unicode offsets in the rewritten component.
use crate::{calls::Syntax, frames::registrations::patch, vision::hooks::Site};
use std::collections::{BTreeMap, HashMap};

pub type Bindings = BTreeMap<String, (usize, String, String)>;
pub type Output = (String, String, Bindings, Bindings);
#[derive(Clone, Copy)]
pub enum Selector {
    Key,
    Unit,
}
struct Call {
    start: usize,
    event: String,
    tokens: Vec<String>,
    getter: Option<(usize, String)>,
}

impl Selector {
    pub fn events(self) -> Vec<String> {
        let mut events = vec![self.event().to_owned()];
        if matches!(self, Self::Unit) {
            events.extend([
                "TriggerAddEventUnitRangePoint".into(),
                "TriggerAddEventUnitDied".into(),
                "TriggerAddEventUnitCreated".into(),
                "TriggerAddEventUnitGainLevel".into(),
                "TriggerAddEventUnitDamaged".into(),
            ]);
        }
        events
    }
    pub fn event(self) -> &'static str {
        match self {
            Self::Key => "TriggerAddEventKeyPressed",
            Self::Unit => "TriggerAddEventUnitRegion",
        }
    }
    fn prefix(self) -> &'static str {
        match self {
            Self::Key => "UMSK50",
            Self::Unit => "UMSE50",
        }
    }
    pub fn eligible(self, source: &str, code: &str, runtime: &str, libs: &[String]) -> bool {
        let event = self.event();
        let symbols: &[&str] = match self {
            Self::Key => &["EventKeyPressed"],
            Self::Unit => &[
                "EventUnit",
                "UnitRefFromUnit",
                "RegionFromId",
                "EventUnitDamageEffect",
            ],
        };
        let group = matches!(self, Self::Unit) && code.contains("UnitGroupUnit");
        if !self.events().iter().any(|e| code.contains(e))
            || (!group && !code.replace(event, "").contains(symbols[0]))
        {
            return false;
        }
        let upper = format!("{}_", self.prefix());
        let lower = self.prefix().to_lowercase();
        ![source, code, runtime]
            .into_iter()
            .chain(libs.iter().map(String::as_str))
            .any(|s| s.contains(&upper) || s.contains(&lower))
            && !libs.iter().any(|s| {
                self.events().iter().any(|e| s.contains(e))
                    || symbols.iter().any(|v| s.contains(v))
                    || (group && s.contains("UnitGroupUnit"))
            })
    }
    fn index(
        self,
        source: &str,
        sites: Vec<Site>,
        plans: &BTreeMap<String, String>,
    ) -> Option<HashMap<String, Option<Call>>> {
        let syntax = Syntax::parse(source).ok()?;
        let mut found = HashMap::new();
        for (start, _, name) in sites {
            let i = syntax
                .items
                .binary_search_by_key(&start, |t| t.start)
                .ok()?;
            if !self.events().contains(&name)
                || syntax.items[i].text != name
                || syntax.items.get(i + 1)?.text != "("
            {
                return None;
            }
            let field = syntax.items.get(i + 2)?.text;
            if !plans.contains_key(field) {
                continue;
            }
            let args = syntax.items.get(i + 1..=syntax.closes[i + 1])?;
            let getter = if matches!(self, Self::Unit) {
                let mut getters = args.iter().filter(|t| {
                    t.text == "UnitGroupUnit"
                        || t.text == "EventUnitDamageEffect"
                        || (t.text == "EventUnit" && name != "TriggerAddEventUnitCreated")
                });
                let first = getters.next();
                if first.is_none() || getters.next().is_some() {
                    found.insert(field.to_owned(), None);
                    continue;
                }
                first.map(|t| (t.start, t.text.to_owned()))
            } else {
                None
            };
            let call = Call {
                start,
                event: name,
                tokens: args.iter().map(|t| t.text.to_owned()).collect(),
                getter,
            };
            found
                .entry(field.to_owned())
                .and_modify(|v| *v = None)
                .or_insert(Some(call));
        }
        Some(found)
    }
    pub fn apply(
        self,
        units: (&str, &mut String, &mut String, &[String]),
        plans: BTreeMap<String, String>,
        sites: (Vec<Site>, Vec<Site>),
    ) -> Result<Bindings, String> {
        let (original, code, runtime, libs) = units;
        let mut bindings = Bindings::new();
        let Some(before) = self.index(original, sites.0, &plans) else {
            return Ok(bindings);
        };
        let Some(after) = self.index(code, sites.1, &plans) else {
            return Ok(bindings);
        };
        let mut edits = vec![];
        let mut definitions = String::new();
        let prefix = self.prefix();
        for (field, callback) in plans {
            let (Some(Some(a)), Some(Some(b))) = (before.get(&field), after.get(&field)) else {
                continue;
            };
            if a.tokens != b.tokens
                || a.event != b.event
                || libs
                    .iter()
                    .any(|s| s.contains(&field) || s.contains(&callback))
            {
                continue;
            }
            let n = bindings.len() + 1;
            let group = b
                .getter
                .as_ref()
                .is_some_and(|(_, name)| name == "UnitGroupUnit");
            let effect = b.event == "TriggerAddEventUnitDamaged";
            let recipe = match self {
                Self::Key => galaxy!("KeyInput50"),
                Self::Unit if group => galaxy!("GroupInput"),
                Self::Unit if effect => galaxy!("EffectInput"),
                Self::Unit => galaxy!("UnitInput50"),
            };
            let (params, call) = match b.event.as_str() {
                "TriggerAddEventUnitRangePoint" => (
                    ",point center,fixed radius,bool enters",
                    "UMSX_TriggerAddEventUnitRangePoint(handler,selector,center,radius,enters)",
                ),
                "TriggerAddEventUnitDied" => ("", "TriggerAddEventUnitDied(handler,selector)"),
                "TriggerAddEventUnitGainLevel" => {
                    ("", "TriggerAddEventUnitGainLevel(handler,selector)")
                }
                "TriggerAddEventUnitDamaged" => (
                    ",int damageKind,int side,string effectName",
                    "TriggerAddEventUnitDamaged(handler,selector,damageKind,side,effectName)",
                ),
                "TriggerAddEventUnitCreated" => (
                    ",string abilityFilter,string unitFilter",
                    "TriggerAddEventUnitCreated(handler,selector,abilityFilter,unitFilter)",
                ),
                _ => (
                    ",region area,bool enters",
                    "UMSX_TriggerAddEventUnitRegion(handler,selector,area,enters)",
                ),
            };
            definitions.push_str(
                &recipe
                    .replace("@params", params)
                    .replace("@call", call)
                    .replace("@id", &n.to_string())
                    .replace("@field", &field),
            );
            edits.push((
                b.start,
                b.start + b.event.len(),
                format!("{prefix}_Listen{n}"),
            ));
            if let Some((at, getter)) = &b.getter {
                edits.push((*at, *at + getter.len(), format!("{prefix}_Unit{n}")));
            }
            let evidence = if group || effect || b.event == "TriggerAddEventUnitGainLevel" {
                format!("{}{}", b.event, b.tokens.concat())
            } else {
                b.tokens.concat()
            };
            bindings.insert(field, (n, callback, evidence));
        }
        if !edits.is_empty() {
            *code = patch(code, edits)?;
            runtime.insert_str(0, &definitions);
        }
        Ok(bindings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sites(s: &str, kind: Selector) -> Vec<Site> {
        let syntax = Syntax::parse(s).unwrap();
        syntax
            .calls(kind.event())
            .map(|c| (c.start, c.end, c.name.into()))
            .collect()
    }
    #[test]
    fn only_a_unique_unchanged_selector_can_capture_a_worker_slot() {
        for (kind, args, prefix) in [
            (Selector::Key, "p, EventKeyPressed(), true", "UMSK50"),
            (
                Selector::Unit,
                "UnitRefFromUnit(EventUnit()), RegionFromId(7), true",
                "UMSE50",
            ),
        ] {
            let original = format!("{}(listener, {args});", kind.event());
            for changed in [
                original.repeat(2),
                original.replace("true", "false"),
                original.replace("listener", "other"),
            ] {
                let mut code = changed.clone();
                let mut runtime = "original".to_owned();
                let found = kind
                    .apply(
                        (&original, &mut code, &mut runtime, &[]),
                        BTreeMap::from([("listener".into(), "callback".into())]),
                        (sites(&original, kind), sites(&changed, kind)),
                    )
                    .unwrap();
                assert!(found.is_empty());
                assert_eq!(code, changed);
                assert_eq!(runtime, "original");
            }
            let mut code = format!("/* мир 🌎 */ {}", original.replace(", ", ",/* note */"));
            let after = sites(&code, kind);
            let mut runtime = String::new();
            let found = kind
                .apply(
                    (&original, &mut code, &mut runtime, &[]),
                    BTreeMap::from([("listener".into(), "callback".into())]),
                    (sites(&original, kind), after),
                )
                .unwrap();
            assert_eq!(found["listener"].0, 1);
            assert!(code.starts_with(&format!(
                "/* мир 🌎 */ {prefix}_Listen1(listener,/* note */"
            )));
            assert!(runtime.contains(&format!("{prefix}_Listen1")));
            assert_eq!(
                code.contains("UMSE50_Unit1()"),
                matches!(kind, Selector::Unit)
            );
        }
    }
}
