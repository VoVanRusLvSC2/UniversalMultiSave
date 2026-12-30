//! Evidence about the implicit last-created dialog/control cursors.
//! A matching signature can prove that a call preserves an identity.
//! It never grants permission to replay the call or its arguments.
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::LazyLock;

pub const RULES: &str = include_str!("dialog_rules.json");
static DATA: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(RULES).expect("checked dialog rules"));

// Retain the original SDK column for diagnostics. A discrepancy is resolved
// only while both observations still match the independently audited pair.
static EVIDENCE: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("signature_evidence.json"))
        .expect("client signature evidence")
});

fn corroborated(name: &str, row: &Value) -> bool {
    let Some(proof) = EVIDENCE["records"].get(name) else {
        return false;
    };
    proof["client"] == row["editor97563"] && proof["sdk"] == row["sdk"]
}

pub(crate) fn confirmed<'a>(name: &str, row: &'a Value) -> Option<&'a Value> {
    let sig = &row["editor97563"];
    (sig.as_array().is_some_and(|t| !t.is_empty())
        && (*sig == row["sdk"] || corroborated(name, row)))
    .then_some(sig)
}

fn words(value: &Value) -> impl Iterator<Item = &str> {
    value.as_str().unwrap_or("").split_whitespace()
}
fn matches(sig: &Value, signature: &str) -> bool {
    sig.as_array().is_some_and(|args| {
        !args.is_empty()
            && args
                .iter()
                .map(Value::as_str)
                .eq(signature.split_whitespace().map(Some))
    })
}
fn contains(items: &Value, name: &str) -> bool {
    items
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item == name))
}

pub struct Catalog<'a> {
    core: &'a Value,
    editor: &'a Value,
    messages: &'a Value,
}

impl<'a> Catalog<'a> {
    pub fn new(core: &'a Value, editor: &'a Value, messages: &'a Value) -> Self {
        Self {
            core,
            editor,
            messages,
        }
    }

    fn arity(&self, name: &str) -> Option<usize> {
        self.core[name].as_array()?.len().checked_sub(1)
    }
    fn checked(&self, name: &str) -> bool {
        let row = &self.editor[name];
        self.arity(name).is_some()
            && self.core[name] == row["sdk"]
            && row["sdk"] == row["editor97563"]
    }
    fn native(&self, name: &str) -> bool {
        self.checked(name) && contains(&self.editor[name]["sources"], "natives.galaxy")
    }
    fn arities<'s>(&self, names: impl IntoIterator<Item = &'s str>) -> Value {
        Value::Array(
            names
                .into_iter()
                .filter_map(|name| Some(json!([name, self.arity(name)?])))
                .collect(),
        )
    }

    fn exact(&self, group: &str) -> Option<Value> {
        let requirements = DATA["arities"][group].as_object()?;
        Some(self.arities(requirements.iter().filter_map(|(name, sig)| {
            matches(&self.core[name], sig.as_str()?).then_some(name.as_str())
        })))
    }
    fn subscriptions(&self) -> Value {
        let mut names = BTreeSet::new();
        if let Some(editor) = self.editor.as_object() {
            for (name, row) in editor {
                if !name.starts_with("TriggerAddEvent") {
                    continue;
                }
                let Some(sig) = confirmed(name, row) else {
                    continue;
                };
                if self.core[name] != *sig || !(self.native(name) || corroborated(name, row)) {
                    continue;
                }
                if sig[0] == "void"
                    && sig[1] == "trigger"
                    && !sig
                        .as_array()
                        .unwrap()
                        .iter()
                        .skip(2)
                        .any(|s| s == "trigger")
                    && contains(&row["guiFlags"], "Native")
                    && contains(&row["guiFlags"], "Event")
                {
                    names.insert(name.as_str());
                }
            }
        }
        self.arities(names)
    }

    fn natives(&self) -> Value {
        let mut out = Vec::new();
        for (prefix, members) in DATA["families"].as_object().unwrap() {
            for suffix in words(members) {
                let name = format!("{prefix}{suffix}");
                if self.native(&name) {
                    out.push(json!([name, self.arity(&name)]));
                }
            }
        }
        Value::Array(out)
    }

    /// The reviewed NativeLib bodies form a graph. A missing leaf must
    /// invalidate every parent, including helpers shared between families.
    fn helpers(&self) -> Value {
        let mut bodies = self.messages.as_object().cloned().unwrap_or_default();
        for (key, value) in DATA["reviewed_bodies"].as_object().unwrap() {
            bodies.insert(key.clone(), value.clone());
        }
        let mut result = Vec::new();
        'root: for root in bodies.keys() {
            let mut pending = vec![root.as_str()];
            let mut dependencies = BTreeSet::new();
            while let Some(short) = pending.pop() {
                let (name, sig) = if let Some(row) = bodies.get(short) {
                    let name = format!("libNtve_gf_{short}");
                    if dependencies.contains(&name) {
                        continue;
                    }
                    pending.extend(words(&row[1]));
                    (name, &row[0])
                } else {
                    (short.to_string(), &DATA["reviewed_signatures"][short])
                };
                if !matches(&self.core[&name], sig.as_str().unwrap_or("")) {
                    continue 'root;
                }
                dependencies.insert(name);
            }
            let name = format!("libNtve_gf_{root}");
            result.push(json!([name, [self.arity(&name), dependencies]]));
        }
        Value::Array(result)
    }

    fn swarm(&self) -> Value {
        let mut out = Vec::new();
        for (short, row) in DATA["swarm_actions"].as_object().unwrap() {
            let name = format!("libHots_gf_{short}");
            let mut deps = vec![name.as_str()];
            deps.extend(words(&row[1]));
            // Hidden NativeLib wrapper 8457B54F forwards to SoundPlayForPlayer.
            if deps.contains(&"SoundPlay") {
                if !matches(
                    &self.core["SoundPlay"],
                    "void soundlink playergroup fixed fixed",
                ) {
                    continue;
                }
                deps.push("SoundPlayForPlayer");
            }
            if deps
                .iter()
                .skip(1)
                .all(|s| *s == "SoundPlay" || self.checked(s))
            {
                out.push(json!([name, [row[0], deps]]));
            }
        }
        Value::Array(out)
    }
    pub fn evidence(&self, group: &str) -> Option<Value> {
        Some(match group {
            "cursor_helpers" => self.helpers(),
            "cursor_native" => self.natives(),
            "swarm_cursor_actions" => self.swarm(),
            "startup_actions" => self.arities(
                [
                    "UnitInventoryContainer",
                    "UnitInventoryContainerOpen",
                    "UnitInventoryCreate",
                    "UnitInventoryLastCreated",
                    "UnitInventoryMove",
                    "UnitInventoryRemove",
                    "UnitInventorySlot",
                    "UnitGroupIssueOrder",
                ]
                .into_iter()
                .filter(|n| self.native(n)),
            ),
            "trigger_subscriptions" => self.subscriptions(),
            "cursor_factories" => {
                // CampaignLib creates a grid item before applying any style.
                // This fact alone cannot reconstruct dimensions or contents.
                let name = "DialogControlCreate";
                if self.checked(name) && matches(&self.core[name], "int int int") {
                    json!([[
                        "libCamp_gf_CreateDialogItemInGrid",
                        ["TriggerLibs/CampaignLib", 8, 1, name]
                    ]])
                } else {
                    json!([])
                }
            }
            _ => return self.exact(group),
        })
    }

    /// Return a deterministic sequence of data-only JS declarations.
    pub fn prelude(&self, reads: &Value, worker: bool) -> Result<Value, String> {
        let symbols = self.core.as_object().ok_or("missing SDK symbols")?;
        let mut output = Vec::new();
        let controls = symbols.keys().map(String::as_str).filter(|n| {
            self.core[*n][1] == "int"
                && [
                    "DialogControlSet",
                    "DialogControlIs",
                    "DialogControlGet",
                    "DialogControlFade",
                    "DialogControlCreateInPanel",
                    "libNtve_gf_SetDialogItem",
                ]
                .iter()
                .any(|prefix| n.starts_with(prefix))
        });
        output.push(json!(["umsControlArities", "Map", self.arities(controls)]));
        let mut borrowed = Vec::new();
        for (helper, row) in reads.as_object().ok_or("missing control read catalog")? {
            let Some(sig) = self.core[helper].as_array() else {
                continue;
            };
            let Some(native) = row[0].as_str() else {
                continue;
            };
            let Some(prop) = row[1].as_str() else {
                continue;
            };
            if sig.len() == 3
                && sig[1] == "int"
                && sig[2] == "int"
                && self.core[prop] == "int"
                && self.core[native] == json!([sig[0], "int", "int", "int"])
            {
                borrowed.push(helper);
            }
        }
        output.push(json!(["umsUIReads", "Set", borrowed]));
        let constants: Vec<_> = symbols
            .keys()
            .filter(|n| n.starts_with("c_") && self.core[*n] == "int")
            .collect();
        output.push(json!(["umsUIConstants", "Set", constants]));
        let entry = |name: &str, group: &str| -> Result<Value, String> {
            let value = self
                .evidence(group)
                .ok_or_else(|| format!("unknown SDK rule set {group}"))?;
            Ok(json!([name, "Map", value]))
        };
        output.push(entry("umsDimensionReads", "dimension")?);
        output.push(entry("umsControlTail", "control_tail")?);
        output.push(entry("umsControlArguments", "control_argument")?);
        output.push(entry("umsOwnerNeutral", "owner")?);
        let list = |key: &str| {
            DATA[key]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
        };
        let cursors: Vec<_> = list("cursors")
            .filter(|n| matches(&self.core[*n], "int"))
            .collect();
        output.push(json!(["umsPlacementCursors", "Set", cursors]));
        output.push(json!([
            "umsDialogNeutral",
            "Map",
            self.arities(list("neutral"))
        ]));
        let ui = symbols.keys().map(String::as_str).filter(|n| {
            *n == "libNtve_gf_DialogItemIsChecked"
                || [
                    "Dialog",
                    "libNtve_gf_CreateDialogItem",
                    "libNtve_gf_SetDialogItem",
                    "libNtve_gf_GetDialogItem",
                ]
                .iter()
                .any(|prefix| n.starts_with(prefix))
        });
        output.push(json!(["umsUIArities", "Map", self.arities(ui)]));
        if !worker {
            output.push(entry("umsHandoffReads", "handoff_read")?);
        }
        // Both AST passes must agree on whether a branch hands off the
        // implicit control cursor. Only project analysis consumes handoff reads.
        {
            output.push(entry("umsTriggerSubscriptions", "trigger_subscriptions")?);
            let sound = self.checked("SoundWait")
                && matches(&self.core["SoundWait"], "void sound fixed int");
            output.push(json!(["umsCursorSoundWait", "", sound]));
            for (name, group) in [
                ("umsCursorFactories", "cursor_factories"),
                ("umsSwarmActions", "swarm_cursor_actions"),
                ("umsCursorHelpers", "cursor_helpers"),
                ("umsCursorNatives", "cursor_native"),
                ("umsFlowCalls", "flow"),
                ("umsDispatchCursorTail", "dispatch_tail"),
                ("umsUnitCursorTail", "unit_tail"),
            ] {
                output.push(entry(name, group)?);
            }
            output.push(json!([
                "umsGameplayCursor",
                "Map",
                self.arities(list("gameplay"))
            ]));
            output.push(json!([
                "umsCursorIndependent",
                "Map",
                self.arities(list("cursor_independent"))
            ]));
        }
        Ok(Value::Array(output))
    }
}

/// Keep the SDK fallback for unresolved declarations. Signature evidence
/// alone does not grant a replay strategy or property read permission.
pub fn merge(types: &mut Value, records: &Value) -> Result<(), String> {
    let records = records.as_object().ok_or("missing editor declarations")?;
    let core = types
        .get_mut("core")
        .and_then(Value::as_object_mut)
        .ok_or("SDK is missing core")?;
    for (name, row) in records {
        if let Some(sig) = confirmed(name, row) {
            core.insert(name.clone(), sig.clone());
        } else if let Some(sig) = [&row["sdk"], &row["editor97563"]]
            .into_iter()
            .find(|s| s.as_array().is_some_and(|v| !v.is_empty()))
        {
            core.insert(name.clone(), sig.clone());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signatures_and_event_provenance_are_required() {
        let core =
            json!({"TriggerAddEventX":["void","trigger","unit"],"UnitRemove":["void","unit"]});
        let mut editor = json!({"TriggerAddEventX":{"guiFlags":["Native","Event"],"sources":["natives.galaxy"],
            "sdk":["void","trigger","unit"],"editor97563":["void","trigger","unit"]}});
        let cat = Catalog::new(&core, &editor, &Value::Null);
        assert_eq!(cat.evidence("unit_tail"), Some(json!([["UnitRemove", 1]])));
        assert_eq!(cat.subscriptions(), json!([["TriggerAddEventX", 2]]));
        editor["TriggerAddEventX"]["editor97563"] = json!(["int", "trigger", "unit"]);
        assert_eq!(
            Catalog::new(&core, &editor, &Value::Null).subscriptions(),
            json!([])
        );
    }
    #[test]
    fn incomplete_native_library_dependencies_are_rejected() {
        let core = json!({"libNtve_gf_Outer":["void"],"libNtve_gf_Inner":["void"]});
        let mut messages = json!({"Outer":["void","Inner"],"Inner":["void","Outer"]});
        let cat = Catalog::new(&core, &Value::Null, &messages);
        assert_eq!(cat.helpers().as_array().unwrap().len(), 2);
        messages["Inner"][1] = json!("UnknownLeaf");
        assert_eq!(
            Catalog::new(&core, &Value::Null, &messages).helpers(),
            json!([])
        );
    }
    #[test]
    fn compiler_signatures_preserve_unrelated_symbols() {
        let mut data = json!({"core":{"X":"int"}});
        let records =
            json!({"Y":{"sdk":["bool"],"editor97563":["void"]},"Z":{"editor97563":["int"]}});
        merge(&mut data, &records).unwrap();
        assert_eq!(data["core"], json!({"X":"int","Y":["bool"],"Z":["int"]}));
    }
    #[test]
    fn client_confirmation_is_exact_and_preserves_the_original_sdk_evidence() {
        let records: Value = serde_json::from_str(include_str!(
            "../../../src/ums_scenario/catalog/signatures.json"
        ))
        .unwrap();
        let mut data = json!({"core":{}});
        merge(&mut data, &records).unwrap();
        for (name, row) in EVIDENCE["records"].as_object().unwrap() {
            assert_eq!(data["core"][name], row["client"]);
            assert_eq!(records[name]["sdk"], row["sdk"]);
            let mut changed = records[name].clone();
            changed["sdk"] = json!(["fixed", "int"]);
            assert!(confirmed(name, &changed).is_none());
            changed = records[name].clone();
            changed["editor97563"] = json!(["unit"]);
            assert!(confirmed(name, &changed).is_none());
            assert!(confirmed("Other", &records[name]).is_none());
        }
        let cat = Catalog::new(&data["core"], &records, &Value::Null);
        let subscriptions = cat.subscriptions();
        for (name, n) in [
            ("TriggerAddEventGameTimeEvent", 2),
            ("TriggerAddEventUnitSpendVital", 3),
        ] {
            assert!(subscriptions
                .as_array()
                .unwrap()
                .contains(&json!([name, n])));
        }
    }
}
