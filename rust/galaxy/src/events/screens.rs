//! NativeLib owns these buttons. Keep their slot and callback stable and replay
//! only the last display variant, including the never-published state.
use crate::{calls::Syntax, frames::registrations::patch};
use std::collections::{BTreeMap, BTreeSet};

const SHOW: &str = "libNtve_gf_DisplayScreenButton";
const HIDE: &str = "libNtve_gf_HideScreenButton";
#[derive(Default)]
pub struct Screens {
    pub owners: BTreeSet<String>,
    pub code: String,
}

#[derive(Default)]
struct Slots {
    variants: BTreeMap<u32, BTreeSet<String>>,
    owners: BTreeMap<u32, String>,
    hidden: BTreeSet<u32>,
}

fn sites(s: &str, mut collect: Option<&mut Slots>, known: Option<&Slots>) -> Option<String> {
    let syntax = Syntax::parse(s).ok()?;
    let t = &syntax.items;
    let mut edits = vec![];
    for c in syntax
        .calls("libNtve_gf_")
        .filter(|c| c.name.contains("ScreenButton"))
    {
        if !matches!(c.name, SHOW | HIDE)
            || c.index == 0
            || !matches!(t[c.index - 1].text, "{" | ";" | "}")
            || t.get(c.after)?.text != ";"
        {
            return None;
        }
        let a = c
            .spans
            .iter()
            .map(|(start, end)| {
                let i = t.binary_search_by_key(start, |w| w.start).ok()?;
                let j = t.binary_search_by_key(end, |w| w.end).ok()?;
                Some(t[i..=j].iter().map(|w| w.text).collect::<Vec<_>>())
            })
            .collect::<Option<Vec<_>>>()?;
        let (slot, owner) = match a.as_slice() {
            [fade, slot] if c.name == HIDE && fade == &["false"] => (slot, None),
            [slot, text, w, h, anchor, x, y, owner]
                if c.name == SHOW
                    && matches!(text.as_slice(),["StringExternal","(",key,")"] if key.starts_with('"'))
                    && [w, h, x, y]
                        .iter()
                        .all(|arg| arg.len() == 1 && arg[0].parse::<i32>().is_ok())
                    && anchor.len() == 1
                    && anchor[0].starts_with("c_anchor")
                    && owner.len() == 1 =>
            {
                (slot, Some(owner[0]))
            }
            _ => return None,
        };
        if slot.len() != 1 {
            return None;
        }
        let id = slot[0].parse::<u32>().ok()?;
        let call = t[c.index..=c.after]
            .iter()
            .map(|w| w.text)
            .collect::<String>();
        if let Some(slots) = collect.as_deref_mut() {
            if let Some(name) = owner {
                if slots
                    .owners
                    .insert(id, name.into())
                    .is_some_and(|v| v != name)
                {
                    return None;
                }
                slots.variants.entry(id).or_default().insert(call.clone());
            } else {
                slots.hidden.insert(id);
            }
        }
        if let Some(slots) = known {
            let mode = if owner.is_some() {
                slots.variants.get(&id)?.iter().position(|v| v == &call)? + 1
            } else {
                0
            };
            let at = t[c.after].end;
            edits.push((
                at,
                at,
                format!(r#" DataTableSetInt(true,"UMS.button.{id}",{mode});"#),
            ));
        }
    }
    patch(s, edits).ok()
}

pub fn plan(
    original: &str,
    code: &mut String,
    frames: &mut String,
    libs: &[(String, String)],
) -> Option<Screens> {
    if !original.contains(SHOW)
        || original.contains("UMS_ButtonSlots")
        || original.contains("DialogDestroyAll")
        || libs.iter().any(|(_, s)| s.contains("ScreenButton"))
    {
        return None;
    }
    let mut slots = Slots::default();
    sites(original, Some(&mut slots), None)?;
    if slots.owners.is_empty() || slots.hidden.iter().any(|id| !slots.owners.contains_key(id)) {
        return None;
    }
    let mut lowered = Slots::default();
    sites(code, Some(&mut lowered), None)?;
    sites(frames, Some(&mut lowered), None)?;
    if lowered.variants != slots.variants || lowered.hidden != slots.hidden {
        return None;
    }
    let edited = sites(code, None, Some(&slots))?;
    let script = sites(frames, None, Some(&slots))?;
    let mut body = String::new();
    for (&id, name) in &slots.owners {
        let calls = &slots.variants[&id];
        let display = calls
            .iter()
            .enumerate()
            .map(|(i, c)| format!("        if (variant=={}) {{ {c} }}\n", i + 1))
            .collect::<String>();
        body.push_str(
            &galaxy!("ScreenVariants")
                .replace("@slot", &id.to_string())
                .replace("@owner", name)
                .replace("@limit", &calls.len().to_string())
                .replace("@calls", &display),
        );
    }
    *code = edited;
    *frames = script;
    Some(Screens{owners:slots.owners.into_values().collect(),code:format!("bool UMS_ButtonSlots(int mode) {{\n    int variant;\n    int id;\n    string key;\n{body}\n    return true;\n}}\n")})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_last_literal_button_on_same_owner_only() {
        let src = r#"void Run(){libNtve_gf_DisplayScreenButton(4,StringExternal("a"),4,4,c_anchorLeft,1,1,cb);
libNtve_gf_DisplayScreenButton(4,StringExternal("b"),4,4,c_anchorLeft,1,1,cb);
libNtve_gf_HideScreenButton(false,4);}"#;
        let mut code = src.to_string();
        let p = plan(src, &mut code, &mut String::new(), &[]).unwrap();
        assert_eq!(code.matches("DataTableSetInt").count(), 3);
        assert!(p.code.contains("variant==2"));
        for bad in [
            src.replacen(",cb)", ",other)", 1),
            src.replace("false,4", "true,4"),
            src.replace("StringExternal", "UserText"),
        ] {
            assert!(plan(&bad, &mut bad.clone(), &mut String::new(), &[]).is_none());
        }
    }
}
