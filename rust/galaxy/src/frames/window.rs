//! Build a timer-independent dialog factory only when both stamped controls
//! belong to the same local window. Decorative images do not take a mask bit.
use super::Windows;
use crate::{
    positions::Coordinates,
    templates::{render, sections},
};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

pub mod members;

static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("WindowChild49")));

#[derive(Default)]
pub struct WindowsPlan {
    pub bindings: Windows,
    pub factories: Vec<(u32, String)>,
    pub notes: Vec<String>,
}

fn invalid() -> String {
    "Invalid local window recipe".into()
}
fn text(value: &Value) -> Result<&str, String> {
    value.as_str().ok_or_else(invalid)
}
fn arguments(value: &Value, count: usize) -> Result<String, String> {
    let list = value
        .as_array()
        .filter(|v| v.len() == count)
        .ok_or_else(invalid)?;
    Ok(list
        .iter()
        .map(text)
        .collect::<Result<Vec<_>, _>>()?
        .join(","))
}

fn emit(value: &Value, owner: u32, cell: &str, keys: [&str; 2]) -> Result<(usize, String), String> {
    let entries = value["children"].as_array().ok_or_else(invalid)?;
    let (mut samples, mut checks, mut clears, mut builds) = (vec![], vec![], vec![], vec![]);
    let mut reuse = Vec::new();
    let pair = keys.map(|key| format!("\"{key}\""));
    let site = owner.to_string();
    let mut required = 0u32;
    let mut bit = 1u32;
    for child in entries {
        let kind = text(&child["kind"])?;
        let n = match kind {
            "Image" => 11,
            "Label" => 9,
            _ => return Err(invalid()),
        };
        let args = arguments(&child["args"], n)?;
        if let Some(op) = child.get("opacity") {
            builds.push(render(
                PARTS["decoration"],
                &[
                    ("kind", kind),
                    ("args", &args),
                    ("site", &site),
                    ("opacity", text(op)?),
                ],
            ));
            continue;
        }
        if bit > 1 << 27 {
            return Err(invalid());
        }
        let field = text(&child["field"])?;
        let key = text(&child["key"])?;
        if pair.iter().any(|k| k == key) {
            required |= bit;
        }
        let mask = bit.to_string();
        let data: [(&str, &str); 6] = [
            ("kind", kind),
            ("args", &args),
            ("site", &site),
            ("field", field),
            ("key", key),
            ("bit", &mask),
        ];
        samples.push(render(PARTS["sample"], &data));
        checks.push(render(PARTS["check"], &data));
        reuse.push(render(PARTS["reuse"], &data));
        clears.push(render(PARTS["clear"], &data));
        builds.push(render(PARTS["named"], &data));
        bit <<= 1;
    }
    if required.count_ones() != 2 || keys[0] == keys[1] {
        return Err("Missing mandatory local window children".into());
    }
    let code = render(
        galaxy!("WindowRecipe49"),
        &[
            ("cell", cell.strip_prefix("uwData").ok_or_else(invalid)?),
            ("site", &site),
            ("limit", &(bit - 1).to_string()),
            ("required", &required.to_string()),
            ("args", &arguments(&value["args"], 6)?),
            ("back", text(&value["back"])?),
            ("visible", text(&value["visible"])?),
            ("sample", &samples.join("\n")),
            ("check", &checks.join("\n")),
            ("reuse", &reuse.join("\n")),
            ("clear", &clears.join("\n")),
            ("build", &builds.join("\n")),
        ],
    );
    Ok((entries.len(), code))
}

pub struct Window {
    pub local: String,
    cell: String,
    keys: [String; 2],
    pos: usize,
}
impl Window {
    pub fn resolve(
        raw: &Value,
        body: &str,
        parsed: &str,
        name: &str,
        width: usize,
    ) -> Result<Self, String> {
        let local = text(&raw[0])?.to_owned();
        let cell = text(&raw[1])?.to_owned();
        let invalid_layout = || format!("Bad window frame layout for {name}");
        let offset = raw[2]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(invalid_layout)?;
        let pos = Coordinates::new(body, parsed)
            .byte(offset, 0)
            .ok_or_else(invalid_layout)?;
        let slot = cell
            .strip_prefix("uwDataint")
            .and_then(|s| s.parse::<usize>().ok())
            .ok_or_else(invalid_layout)?;
        if !body[..pos].ends_with(';') || !(1..=width).contains(&slot) {
            return Err(invalid_layout());
        }
        let keys = [text(&raw[3][0])?.into(), text(&raw[4][0])?.into()];
        Ok(Self {
            local,
            cell,
            keys,
            pos,
        })
    }

    pub fn bind(
        self,
        owner: u32,
        body: &mut String,
        recipe: Option<Value>,
        plans: &mut WindowsPlan,
    ) -> Result<(), String> {
        let Self {
            local,
            cell,
            keys: [first, second],
            pos,
        } = self;
        let mut tag = render(
            PARTS["tag"],
            &[("local", &local), ("site", &owner.to_string())],
        );
        if let Some(recipe) = recipe {
            let (n, factory) = emit(&recipe, owner, &cell, [&first, &second])?;
            plans.factories.push((owner, factory));
            tag.push_str(PARTS["members"]);
            tag.push('\n');
            plans
                .notes
                .push(format!("WindowRecipe49\t{owner}\t{cell}\t{n}"));
            // The bit order must match emit(). Anonymous decorations never
            // own a field or consume a bit in the active frame's roster.
            let mut bit = 1u32;
            for child in recipe["children"].as_array().ok_or_else(invalid)? {
                if child.get("opacity").is_some() {
                    continue;
                }
                let field = text(&child["field"])?;
                let kind = text(&child["kind"])?;
                let key = text(&child["key"])?;
                plans.notes.push(format!(
                    "WindowMember50\t{owner}\t{cell}\t{local}\t{field}\t{kind}\t{bit}\t{key}"
                ));
                bit <<= 1;
            }
        }
        body.insert_str(pos, &tag);
        plans.notes.push(format!(
            "WaitWindow49\t{owner}\t{local}\t{cell}\t{first}\t{second}"
        ));
        plans
            .bindings
            .entry(cell)
            .or_default()
            .push((owner, first, second));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn comment_offsets_and_factory_membership() {
        let text = "// 🛰\nlocal=DialogLastCreated();\nDestroy(local);";
        let offset = text.split_once('\n').unwrap().0.encode_utf16().count()
            + "\nlocal=DialogLastCreated();".len();
        let data = json!([
            "local",
            "uwDataint2",
            offset,
            ["left", "field1"],
            ["right", "field2"]
        ]);
        assert!(Window::resolve(&data, text, text, "g", 1).is_err());
        let plan = Window::resolve(&data, text, text, "g", 2).unwrap();
        let mut body = text.to_owned();
        let mut record = WindowsPlan::default();
        plan.bind(3, &mut body, None, &mut record).unwrap();
        assert!(body.contains("LastCreated(); UMSW49_TagWindow(local,3);\nDestroy"));
        let named = |key: &str| json!({"kind":"Label","args":vec!["1";9],"field":key,"key":format!("\"{key}\"")});
        let recipe = json!({"args":vec!["0";6],"back":"false","visible":"true",
            "children":[named("left"),json!({"kind":"Image","args":vec!["@site";11],"opacity":"0.0"}),named("right")]});
        let (n, factory) = emit(&recipe, 3, "uwDataint2", ["left", "right"]).unwrap();
        assert_eq!(n, 3);
        assert!(factory.contains("mask>3 || (mask & 3)!=3"));
        assert!(factory.contains("panel,@site,@site"));
        assert!(emit(&recipe, 3, "uwDataint2", ["left", "missing"]).is_err());
    }
}
