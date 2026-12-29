//! A suspended anonymous image loop stores its factory recipe and the slot
//! identifying the panel. The UMS12 fingerprint includes the exact recipe,
//! even if two different constructors share the same frame slot layout.
use crate::{schema::quoted, templates::render};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn invalid() -> String {
    "Invalid anonymous overlay recipe".into()
}

fn list<const N: usize>(value: &Value) -> Result<[&str; N], String> {
    let items = value.as_array().ok_or_else(invalid)?;
    let mut result = [""; N];
    if items.len() != N {
        return Err(invalid());
    }
    for (dst, src) in result.iter_mut().zip(items) {
        *dst = src.as_str().ok_or_else(invalid)?;
    }
    Ok(result)
}

struct Recipe<'a> {
    dialog: [&'a str; 6],
    back: &'a str,
    visible: &'a str,
    image: [&'a str; 12],
    size: u64,
}

fn quoted_list(out: &mut String, items: &[&str]) {
    out.push('[');
    for (i, s) in items.iter().enumerate() {
        if i != 0 {
            out.push_str(", ");
        }
        quoted(out, s);
    }
    out.push(']');
}

impl<'a> Recipe<'a> {
    fn parse(value: &'a Value) -> Result<Self, String> {
        if value.as_object().map(|map| map.len()) != Some(5) {
            return Err(invalid());
        }
        Ok(Self {
            dialog: list(&value["dialog"])?,
            back: value["back"].as_str().ok_or_else(invalid)?,
            visible: value["visible"].as_str().ok_or_else(invalid)?,
            image: list(&value["image"])?,
            size: value["size"]
                .as_u64()
                .filter(|n| (2..=64).contains(n))
                .ok_or_else(invalid)?,
        })
    }

    fn fingerprint(&self) -> String {
        // Fixed order matches the original overlay.js projection. Never
        // fingerprint the JSON encoding or the order of a host dictionary.
        let mut text = String::from("{'dialog': ");
        quoted_list(&mut text, &self.dialog);
        text.push_str(", 'back': ");
        quoted(&mut text, self.back);
        text.push_str(", 'visible': ");
        quoted(&mut text, self.visible);
        text.push_str(", 'image': ");
        quoted_list(&mut text, &self.image);
        text.push_str(&format!(", 'size': {}}}", self.size));
        format!("{:x}", Sha256::digest(text.as_bytes()))
    }
}

pub fn bind(
    raw: &str,
    fields: &[(String, String)],
    worker: &mut String,
) -> Result<(String, String), String> {
    let source: Value = serde_json::from_str(raw).map_err(|_| invalid())?;
    let recipe = Recipe::parse(&source[1])?;
    let slot = fields
        .iter()
        .rev()
        .find(|(name, _)| name == "uwOverlay48")
        .and_then(|(_, value)| value.strip_prefix("uwData"))
        .filter(|slot| slot.starts_with("int"))
        .ok_or("unbound anonymous overlay")?;
    let digest = recipe.fingerprint();
    worker.insert_str(0, &format!("// Overlay recipe {digest}\n"));
    Ok((source[1].to_string(), slot.into()))
}

pub fn emit(plans: BTreeMap<u32, String>) -> Result<String, String> {
    let mut groups = [String::new(), String::new(), String::new()];
    let parts = galaxy!("WaitOverlayFactory48")
        .split("// split")
        .collect::<Vec<_>>();
    assert_eq!(groups.len(), parts.len());
    for (owner, json) in plans {
        let value: Value = serde_json::from_str(&json).map_err(|_| invalid())?;
        let plan = Recipe::parse(&value)?;
        let params: [(&str, &str); 6] = [
            ("owner", &owner.to_string()),
            ("dialog", &plan.dialog.join(", ")),
            ("image", &plan.image.join(", ")),
            ("back", plan.back),
            ("visible", plan.visible),
            ("size", &plan.size.to_string()),
        ];
        for (out, template) in groups.iter_mut().zip(&parts) {
            out.push_str(&render(template, &params));
        }
    }
    Ok(render(
        galaxy!("WaitOverlay48"),
        &[
            ("dialogs", &groups[0]),
            ("images", &groups[1]),
            ("limits", &groups[2]),
        ],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_ums12_recipe_and_single_pass_artwork() {
        let raw = r#"["",{"dialog":["1","2","c_anchorCenter","4","5","false"],"back":"false","visible":"true","image":["panel","2","3","c_anchorCenter","x","4","StringToText(\"\")","\"🔥@owner\\a.dds\"","8","false","Color(1,2,3)","11"],"size":4}]"#;
        let mut worker = String::from("Body();");
        assert!(bind(raw, &[], &mut worker).is_err());
        assert_eq!(worker, "Body();");
        let (json, cell) = bind(
            raw,
            &[("uwOverlay48".into(), "uwDataint2".into())],
            &mut worker,
        )
        .unwrap();
        assert_eq!(cell, "int2");
        assert_eq!(worker,"// Overlay recipe 9c535c13c8505b53ba26922b68e3a6218508a61ae9c66de42492596f55bf4eed\nBody();");
        let script = emit([(8, json.clone()), (2, json.clone())].into()).unwrap();
        assert!(script.find("owner==2").unwrap() < script.find("owner==8").unwrap());
        assert_eq!(script.matches("🔥@owner").count(), 2);
        for bad in [json.replace("\"size\":4", "\"size\":65"), "{}".into()] {
            assert!(emit([(1, bad)].into()).is_err());
        }
    }
}
