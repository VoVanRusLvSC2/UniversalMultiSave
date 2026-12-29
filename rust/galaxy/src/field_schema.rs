//! Stable UMS12 field signatures. A tag wraps all preceding sections in
//! a tuple. Emit the opening parentheses together so deeply nested layouts
//! need neither recursive formatting nor a growing chain of temporary strings.
use crate::{keys::fingerprint, schema::quoted};
use std::fmt::Write;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Value {
    Null,
    Bool(bool),
    Integer(i128),
    Text(String),
    Tuple(Vec<Value>),
    List(Vec<Value>),
    Map(Vec<(Value, Value)>),
    Record(String, Vec<(String, Value)>),
}

impl Value {
    fn write(&self, out: &mut String) {
        use Value::*;
        match self {
            Null => out.push_str("None"),
            Bool(b) => out.push_str(if *b { "True" } else { "False" }),
            Integer(n) => write!(out, "{n}").unwrap(),
            Text(text) => quoted(out, text),
            Tuple(values) | List(values) => {
                let tuple = matches!(self, Tuple(_));
                out.push(if tuple { '(' } else { '[' });
                for (i, item) in values.iter().enumerate() {
                    if i != 0 {
                        out.push_str(", ");
                    }
                    item.write(out);
                }
                if tuple && values.len() == 1 {
                    out.push(',');
                }
                out.push(if tuple { ')' } else { ']' });
            }
            Map(items) => {
                out.push('{');
                for (i, (k, v)) in items.iter().enumerate() {
                    if i != 0 {
                        out.push_str(", ");
                    }
                    k.write(out);
                    out.push_str(": ");
                    v.write(out);
                }
                out.push('}');
            }
            Record(name, items) => {
                out.push_str(name);
                out.push('(');
                for (i, (k, v)) in items.iter().enumerate() {
                    if i != 0 {
                        out.push_str(", ");
                    }
                    out.push_str(k);
                    out.push('=');
                    v.write(out);
                }
                out.push(')');
            }
        }
    }

    pub fn sorted(self) -> Result<Vec<Self>, String> {
        let mut items = match self {
            Self::Map(pairs) => pairs
                .into_iter()
                .map(|(k, v)| Self::Tuple(vec![k, v]))
                .collect(),
            Self::List(items) | Self::Tuple(items) => items,
            _ => return Err("Expected a sequence or mapping for ordered schema entries".into()),
        };
        items.sort();
        Ok(items)
    }

    /// Replay order is part of the live region plan. Only the handler map
    /// inside a batch is canonicalized for the bank.
    pub fn region_batches(mut self) -> Result<Self, String> {
        let Self::List(groups) = &mut self else {
            return Err("Expected a list of region batches".into());
        };
        for group in groups {
            let Self::Tuple(parts) = group else {
                return Err("Invalid batch".into());
            };
            let [_, _, Self::Map(bindings)] = parts.as_mut_slice() else {
                return Err("Missing region handler bindings".into());
            };
            bindings.sort();
        }
        Ok(self)
    }
}

#[derive(Clone, Default)]
pub struct Schema {
    body: String,
    depth: usize,
}

impl Schema {
    pub fn start(rows: Value, bindings: Option<[Value; 3]>) -> Result<Self, String> {
        let mut plan = Self::default();
        if let Some(bindings) = bindings {
            let mut base = vec![rows];
            for v in bindings {
                base.push(Value::List(v.sorted()?));
            }
            Value::Tuple(base).write(&mut plan.body);
        } else {
            rows.write(&mut plan.body);
        }
        Ok(plan)
    }

    pub fn add(&mut self, tag: &str, values: &[Value]) {
        self.depth += 1;
        self.body.push_str(", ");
        quoted(&mut self.body, tag);
        for value in values {
            self.body.push_str(", ");
            value.write(&mut self.body);
        }
        self.body.push(')');
    }

    /// The field inventory can still gain implicit parents or be retyped
    /// after a section has been planned. Attach sections to the final rows.
    pub fn append(&mut self, tail: &Schema) {
        self.depth += tail.depth;
        self.body.push_str(&tail.body);
    }

    pub fn encode(&self) -> String {
        let mut out = String::with_capacity(self.depth + self.body.len());
        out.extend(std::iter::repeat_n('(', self.depth));
        out.push_str(&self.body);
        out
    }

    pub fn key(&self) -> String {
        fingerprint(&self.encode())
    }
}

// A field's position in this plan is significant even if its value is
// independent of preceding fields. Sort identities, never constructor order.
impl Value {
    pub fn present(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(b) => *b,
            Self::Integer(n) => *n != 0,
            Self::Text(s) => !s.is_empty(),
            Self::List(items) | Self::Tuple(items) => !items.is_empty(),
            Self::Map(items) => !items.is_empty(),
            Self::Record(..) => true,
        }
    }
}

impl Schema {
    pub fn flag(&mut self, name: &str, enabled: bool) {
        if enabled {
            self.add(name, &[]);
        }
    }
    pub fn optional(&mut self, name: &str, v: Value) {
        if v.present() {
            self.add(name, &[v]);
        }
    }
    pub fn entries(&mut self, name: &str, v: Value) -> Result<(), String> {
        if v.present() {
            self.add(name, &[Value::List(v.sorted()?)]);
        }
        Ok(())
    }
    pub fn slots(&mut self, name: &str, v: Value) -> Result<(), String> {
        if v.present() {
            self.add(name, &[Value::Tuple(v.sorted()?)]);
        }
        Ok(())
    }
    pub fn roots(&mut self, data: Roots) -> Result<(), String> {
        self.entries("empty-controls50", data.empty_controls)?;
        self.optional("camera-box49", data.camera_sites);
        self.optional("table-literals47", data.declarations);
        self.optional("table-families47", data.families);
        self.entries("eventless47", data.immediate)?;
        self.entries("trigger-factories47", data.managed)?;
        self.entries("event-token", data.clicks)?;
        self.entries("control-alias-presence47", data.aliases)?;
        self.entries("occupancy30", data.sparse)?;
        self.flag("rgba-change-mask47", data.color_runs);
        self.entries("external-ui47", data.external)?;
        self.entries("live-ui", data.isolated)?;
        self.entries("registered-ui", data.observed)
    }
    pub fn handles(&mut self, data: Handles) -> Result<(), String> {
        self.entries("observed-cells48", data.cells)?;
        if data.scalar.present() {
            self.entries("registered-scalar47", data.scalar)?;
            self.optional("delayed-siblings49", data.siblings);
        }
        self.entries("inherited-label47", data.labels)?;
        if let Some(plan) = data.family_plan {
            self.add("widget-slot48", &[plan]);
        }
        self.entries("unit-derived47", data.derived)?;
        self.entries("private-shapes47", data.geometries)?;
        for (path, witness) in data.witnesses {
            self.add("rectangle-witness50", &[Value::Text(path), witness]);
        }
        self.entries("literal-handles47", data.literals)?;
        if data.triggers.present() {
            self.add(
                "library-startup47",
                &[
                    Value::List(data.triggers.sorted()?),
                    Value::List(data.modes.sorted()?),
                ],
            );
        }
        self.entries("region-alias50", data.areas)?;
        self.entries("reference-targets47", data.refs)?;
        self.entries("identity47", data.bindings)?;
        self.flag("sound-ref47", data.sound);
        self.flag("actor-table47", data.actor_table);
        if let Some(paths) = data.actor_paths {
            self.add("visual-ref47-speed", &[Value::List(paths.sorted()?)]);
        }
        Ok(())
    }
    pub fn events(&mut self, data: Events) -> Result<(), String> {
        self.optional("trigger-tables47", data.tables);
        self.entries("event-units47", data.units)?;
        self.entries("trigger-clocks47", data.clocks)?;
        if data.batches.present() {
            self.add(
                "region-batches49-bounds1",
                &[data.batches.region_batches()?],
            );
        }
        self.optional("startup-regions47", data.startup);
        self.entries("region-args49", data.regions)?;
        self.entries("placed-fields47", data.placed)?;
        self.optional("placed-motion47", data.motion);
        self.flag("vision-cursor50", data.vision);
        self.flag("vision-durations50", data.vision && data.durations);
        self.flag("playable-vision50", data.vision && data.playable);
        self.flag("vision-table47", data.vision_table);
        self.optional("user-data47", data.user);
        self.flag("board-appearance50", data.board);
        self.slots("private-board47", data.boards)?;
        self.entries("window-vacancy49", data.windows)?;
        self.slots("private-window47", data.checked)?;
        self.optional("stock-routes47", data.routes);
        Ok(())
    }
}

pub struct Roots {
    pub empty_controls: Value,
    pub camera_sites: Value,
    pub declarations: Value,
    pub families: Value,
    pub immediate: Value,
    pub managed: Value,
    pub clicks: Value,
    pub aliases: Value,
    pub sparse: Value,
    pub color_runs: bool,
    pub external: Value,
    pub isolated: Value,
    pub observed: Value,
}
pub struct Handles {
    pub cells: Value,
    pub scalar: Value,
    pub siblings: Value,
    pub labels: Value,
    pub family_plan: Option<Value>,
    pub derived: Value,
    pub geometries: Value,
    pub witnesses: std::collections::BTreeMap<String, Value>,
    pub literals: Value,
    pub triggers: Value,
    pub modes: Value,
    pub areas: Value,
    pub refs: Value,
    pub bindings: Value,
    pub sound: bool,
    pub actor_table: bool,
    pub actor_paths: Option<Value>,
}
pub struct Events {
    pub tables: Value,
    pub units: Value,
    pub clocks: Value,
    pub batches: Value,
    pub startup: Value,
    pub regions: Value,
    pub placed: Value,
    pub motion: Value,
    pub vision: bool,
    pub durations: bool,
    pub playable: bool,
    pub vision_table: bool,
    pub user: Value,
    pub board: bool,
    pub boards: Value,
    pub windows: Value,
    pub checked: Value,
    pub routes: Value,
}

#[cfg(test)]
mod tests {
    use super::{Schema, Value::*};
    #[test]
    fn golden_storage() {
        let mut s = Schema::start(
            List(vec![]),
            Some([
                Map(vec![(Integer(11), Bool(false)), (Integer(2), Null)]),
                Map(vec![]),
                List(vec![]),
            ]),
        )
        .unwrap();
        s.add("sound-ref47", &[]);
        s.add(
            "click",
            &[Tuple(vec![Text("a'b".into())]), Text("\n".into())],
        );
        assert_eq!(
            s.encode(),
            r#"((([], [(2, None), (11, False)], [], []), 'sound-ref47'), 'click', ("a'b",), '\n')"#
        );
    }

    #[test]
    fn deep_layout_keeps_insertion_order() {
        let mut s = Schema::start(List(vec![]), None).unwrap();
        for n in 0..4096 {
            s.add("rectangle-witness50", &[Integer(n)]);
        }
        let text = s.encode();
        assert_eq!(text.matches("rectangle-witness50").count(), 4096);
        assert!(text.contains("[], 'rectangle-witness50', 0)"));
        assert!(text.ends_with("4095)"));
    }

    #[test]
    fn canonical_handlers_preserve_replay_order() {
        let a = (Text("a".into()), Integer(0));
        let b = (Text("b".into()), Integer(1));
        let batch = |n, pairs| Tuple(vec![Integer(n), List(vec![]), Map(pairs)]);
        let src = List(vec![batch(2, vec![b.clone(), a.clone()]), batch(1, vec![])]);
        assert_eq!(
            src.region_batches().unwrap(),
            List(vec![batch(2, vec![a, b]), batch(1, vec![])])
        );
    }
}
