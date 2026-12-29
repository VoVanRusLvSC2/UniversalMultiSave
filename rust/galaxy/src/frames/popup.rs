//! A private popup can be recreated only from its verified constructor.
//! Use the same projection for live inputs and replay to keep both in sync.
use super::resume::{DialogGroup, Image};
use crate::{
    calls::Syntax,
    liveness::locals::Pair,
    templates::{fill, sections},
};
use serde_json::Value;
use std::{collections::HashMap, sync::LazyLock};

static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FrameEntry")));

pub type Parent = (Vec<String>, Option<String>);
pub struct Popup {
    pub owner: String,
    pub inputs: Vec<Pair>,
    pub replay: DialogGroup,
}

impl Popup {
    pub fn from_query(mut record: Value) -> Result<Self, String> {
        if !record.is_object() {
            return Err("Invalid dialog group".into());
        }
        let (owner, inputs, recipe, blend, fade, dialogs) = serde_json::from_value(Value::Array(
            ["owner", "inputs", "recipe", "blend", "fade", "dialogs"]
                .map(|key| record[key].take())
                .into(),
        ))
        .map_err(|e| format!("Invalid dialog group: {e}"))?;
        Ok(Self {
            owner,
            inputs,
            replay: (recipe, blend, fade, dialogs),
        })
    }
}

pub struct FloatingImage {
    pub parent: Option<String>,
    pub inputs: Vec<String>,
    pub replay: Image,
}

impl FloatingImage {
    pub fn from_query(mut record: Value, source: &str) -> Result<Self, String> {
        if !record.is_object() {
            return Err("Invalid image plan".into());
        }
        let (id, inputs, parent, steps): (String, Vec<String>, String, Vec<String>) =
            serde_json::from_value(Value::Array(
                ["id", "inputs", "parent", "recreate"]
                    .map(|key| record[key].take())
                    .into(),
            ))
            .map_err(|e| format!("Invalid image plan: {e}"))?;
        let registered = destroys_parent(source, &parent)?;
        Ok(Self {
            parent: registered.then_some(parent),
            inputs,
            replay: (steps, id, false),
        })
    }
    pub fn register(&mut self, recipe: Option<Parent>) -> Result<(), String> {
        let parent = self.parent.as_deref().ok_or("unexpected image parent")?;
        let (mut build, claim) = recipe
            .filter(|(lines, _)| !lines.is_empty())
            .ok_or("temporary image parent may be destroyed")?;
        let ownership = claim.map_or_else(String::new, |claim| {
            fill(
                PARTS["image_claim"],
                &[("claim", &claim), ("parent", parent)],
            )
        });
        let guard = fill(
            PARTS["image_guard"],
            &[("parent", parent), ("ownership", &ownership)],
        );
        build.insert(0, guard);
        build.push("}".into());
        build.append(&mut self.replay.0);
        self.replay.0 = build;
        self.replay.2 = true;
        Ok(())
    }
}

fn destroys_parent(source: &str, parent: &str) -> Result<bool, String> {
    if !source.contains("DialogDestroy") {
        return Ok(false);
    }
    let syntax = Syntax::parse(source)?;
    for call in syntax.calls("") {
        match call.name.strip_prefix("UMSL47_").unwrap_or(call.name) {
            "DialogDestroyAll" => return Ok(true),
            "DialogDestroy" => {
                // Parentheses, comments and multiline arguments are legal.
                if syntax.items[call.index + 2..call.after - 1]
                    .iter()
                    .any(|t| t.text == parent)
                {
                    return Ok(true);
                }
            }
            _ => {}
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn record() -> Value {
        json!({"id":"item","inputs":["x"],"parent":"box","recreate":["Make(box);"]})
    }

    #[test]
    fn only_a_real_destroy_can_require_an_ownership_stamp() {
        let text = r#"// DialogDestroyAll()
          Print("DialogDestroy(box)"); DialogDestroy(box2); MyDialogDestroy(box);"#;
        let item = FloatingImage::from_query(record(), text).unwrap();
        assert_eq!(
            item.replay,
            (vec!["Make(box);".into()], "item".into(), false)
        );
    }
    #[test]
    fn replay_owned_parent_before_child() {
        let mut item =
            FloatingImage::from_query(record(), "UMSL47_DialogDestroy /* old */ (\n(box));")
                .unwrap();
        assert_eq!(item.parent.as_deref(), Some("box"));
        item.register(Some((vec!["Create();".into()], Some("key".into()))))
            .unwrap();
        let (steps, _, registered) = item.replay;
        assert!(registered);
        assert!(steps[0].ends_with(r#" || !UMSL47_Owns("key",false,box)) {"#));
        assert_eq!(steps[1..], ["Create();", "}", "Make(box);"]);
    }
    #[test]
    fn reject_unproven_parent_or_incomplete_recipe() {
        let source = "DialogDestroyAll();";
        let mut item = FloatingImage::from_query(record(), source).unwrap();
        assert!(item.register(None).is_err());
        assert!(Popup::from_query(json!({"owner":"window"})).is_err());
    }
}
