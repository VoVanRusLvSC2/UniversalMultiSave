//! Match SDK observations to editor registrations and construct immutable
//! Recovery inputs. Only the vendored code in the host SDK directory runs.
use crate::{
    bundle,
    catalog::{self, Catalog},
};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fmt::Write,
    path::{Path, PathBuf},
    sync::LazyLock,
};

pub const MESSAGES: &str = include_str!("cursor_messages.json");
pub const READS: &str = include_str!("control_reads.json");
static RULES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("startup_rules.json")).expect("startup rules")
});
pub static WRAPPERS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(MESSAGES).expect("message catalog"));
static CONTROLS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(READS).expect("control read catalog"));

// Preserve the existing query identities. These data-only SDK tables use
// strings, integers, booleans and lists. Also escape JS line separators.
pub(crate) fn literal(v: &Value) -> String {
    fn emit(v: &Value, out: &mut String) {
        match v {
            Value::Object(object) => {
                out.push('{');
                for (i, (key, val)) in object.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    quoted(key, out);
                    out.push_str(": ");
                    emit(val, out);
                }
                out.push('}');
            }
            Value::Array(values) => {
                out.push('[');
                for (i, val) in values.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    emit(val, out);
                }
                out.push(']');
            }
            Value::String(s) => quoted(s, out),
            _ => write!(out, "{v}").unwrap(),
        }
    }
    fn quoted(s: &str, out: &mut String) {
        for unit in serde_json::to_string(s).unwrap().encode_utf16() {
            if unit < 127 {
                out.push(unit as u8 as char);
            } else {
                write!(out, "\\u{unit:04x}").unwrap();
            }
        }
    }
    let mut output = String::new();
    emit(v, &mut output);
    output
}

fn rules(group: &str) -> BTreeSet<&'static str> {
    RULES[group]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect()
}

fn startup(core: &Value, editor: &Value) -> Result<String, String> {
    let allowed = rules("constructors");
    let mut events = json!({});
    let mut constructors = json!({});
    let mut borrowed = json!({});
    for (name, row) in editor.as_object().ok_or("missing editor declarations")? {
        let Some(sig) = catalog::confirmed(name, row) else {
            continue;
        };
        if name.starts_with("TriggerAddEvent")
            && !matches!(
                name.as_str(),
                "TriggerAddEventTimeElapsed" | "TriggerAddEventTimePeriodic"
            )
            && sig[0] == "void"
            && sig[1] == "trigger"
        {
            events[name] = json!(sig.as_array().unwrap()[2..]);
        }
        if allowed.contains(name.as_str()) {
            constructors[name] = sig.clone();
        }
        // Only an audited signature may borrow a trigger outside slot zero.
        if name == "TriggerSkippableBegin"
            && *sig == json!(["void", "playergroup", "int", "trigger", "bool", "bool"])
        {
            borrowed[name] = json!([5, 2]);
        }
    }
    let mut constants = json!({});
    for (name, kind) in core.as_object().ok_or("missing SDK constants")? {
        if name.starts_with("c_")
            && matches!(kind.as_str(), Some("int" | "fixed" | "bool" | "string"))
        {
            constants[name] = kind.clone();
        }
    }
    Ok(literal(
        &json!({"events":events,"constants":constants,"constructors":constructors,"borrowed":borrowed}),
    ))
}

pub struct Frontend {
    root: PathBuf,
    base: String,
    symbols: Value,
    records: Value,
    events: String,
    board_names: BTreeSet<String>,
    boards: String,
}

impl Frontend {
    pub(crate) fn sdk_functions(
        &self,
    ) -> Result<std::collections::HashSet<String>, crate::Failure> {
        let records = self
            .records
            .as_object()
            .ok_or_else(|| crate::Failure::Query("Missing SDK declarations".into()))?;
        Ok(records
            .iter()
            .filter(|(_, r)| r["sdk"].as_array().is_some_and(|s| !s.is_empty()))
            .map(|(key, _)| key.clone())
            .collect())
    }

    pub(crate) fn cursor_actions(&self) -> Result<Vec<(String, usize)>, crate::Failure> {
        let catalog = Catalog::new(&self.symbols["core"], &self.records, &WRAPPERS);
        serde_json::from_value(
            catalog
                .evidence("startup_actions")
                .expect("startup actions"),
        )
        .map_err(|e| crate::Failure::Query(e.to_string()))
    }

    pub fn load(root: &Path, sdk: &str, catalog: &str) -> Result<Self, String> {
        fn parse(data: &str) -> Result<Value, String> {
            serde_json::from_str(data).map_err(|e| e.to_string())
        }
        let records = parse(catalog)?;
        let mut symbols = parse(sdk)?;
        // Native signatures can replace entries. Observe SDK constants first.
        let events = startup(&symbols["core"], &records)?;
        catalog::merge(&mut symbols, &records)?;
        let core = symbols["core"].as_object().ok_or("missing core")?;
        // These are permitted in the original construction sequence only.
        // In particular BankSave must never be repeated by a restore.
        let mut board_names: BTreeSet<_> = rules("board_actions")
            .into_iter()
            .map(str::to_owned)
            .collect();
        board_names.extend(core.keys().filter(|n| n.starts_with("Board")).cloned());
        let mut boards = vec![];
        for name in &board_names {
            if let Some(sig) = core.get(name) {
                let arity = sig
                    .as_array()
                    .and_then(|a| a.len().checked_sub(1))
                    .ok_or_else(|| format!("invalid board operation {name}"))?;
                boards.push(json!([name, arity]));
            }
        }
        Ok(Self {
            root: root.to_owned(),
            base: bundle::sdk(root)?.join("\n"),
            symbols,
            records,
            events,
            board_names,
            boards: literal(&Value::Array(boards)),
        })
    }
    pub(crate) fn arity(&self, name: &str) -> Option<usize> {
        self.symbols["core"][name].as_array()?.len().checked_sub(1)
    }
    pub(crate) fn core_symbols(&self) -> impl Iterator<Item = &str> {
        self.symbols["core"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(key, _)| key.as_str())
    }
    pub(crate) fn native_names(&self) -> impl Iterator<Item = &str> {
        self.symbols["core"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(name, spec)| spec.is_array() && !name.starts_with("lib"))
            .map(|(name, _)| name.as_str())
    }
    pub(crate) fn symbols(&self) -> &Value {
        &self.symbols
    }
    pub fn signatures(&self) -> String {
        literal(&self.symbols)
    }
    pub fn events(&self) -> &str {
        &self.events
    }
    pub fn boards(&self, excluded: &[String]) -> Option<&str> {
        (!excluded.iter().any(|name| self.board_names.contains(name))).then_some(&self.boards)
    }

    pub fn bundle(&self, role: &str) -> Result<String, String> {
        let mut result = self.base.clone();
        if matches!(role, "project" | "worker") {
            let worker = role == "worker";
            let catalog = Catalog::new(&self.symbols["core"], &self.records, &WRAPPERS);
            let declarations = catalog.prelude(&CONTROLS, worker)?;
            for row in declarations.as_array().ok_or("invalid Recovery prelude")? {
                let name = row[0].as_str().ok_or("missing symbol")?;
                let constructor = row[1].as_str().ok_or("missing constructor")?;
                let data = literal(&row[2]);
                write!(result, "\nconst {name} = ").unwrap();
                match constructor {
                    "" => result.push_str(&data),
                    "Set" | "Map" => write!(result, "new {constructor}({data})").unwrap(),
                    _ => return Err(format!("invalid prelude constructor {constructor}")),
                }
                result.push(';');
            }
            result.push_str(&bundle::rules(&self.root, worker)?);
        } else {
            // Standalone tools must stay independent of the full map rules.
            let modules: &[&str] = match role {
                "call_sites" => &["analysis_file", "call_sites"],
                "worker_analysis" | "entry_point" | "scroll_targets" | "variant_panels"
                | "vision_grid" | "vision_id" | "native_panels" | "parked_parent"
                | "rectangle_sites" | "startup_grids" => &[role],
                _ => return Err(format!("unknown Recovery bundle {role}")),
            };
            for module in modules {
                result.push('\n');
                result.push_str(&bundle::read(&self.root.join(format!("{module}.js")))?);
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_literals() {
        assert_eq!(
            literal(&json!({"x":["a\"b", "🚀\u{2028}",false,0]})),
            r#"{"x": ["a\"b", "\ud83d\ude80\u2028", false, 0]}"#
        );
    }
    #[test]
    fn ambiguous_bindings_are_not_replayable() {
        let sig = json!(["void", "trigger", "int"]);
        let pair = json!({"sdk":sig,"editor97563":sig});
        let data = startup(
            &json!({"c_ok":"int","c_bad":"unit"}),
            &json!({
                "TriggerAddEventTimePeriodic":pair,"TriggerAddEventX":pair,
                "TriggerAddEventY":{"sdk":sig,"editor97563":["void","trigger"]},
                "TriggerSkippableBegin":pair, "UnitFromId":{"sdk":["unit","int"]}
            }),
        )
        .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&data).unwrap(),
            json!({
                "events":{"TriggerAddEventX":["int"]},"constants":{"c_ok":"int"},"borrowed":{},"constructors":{}
            })
        );
    }
}
