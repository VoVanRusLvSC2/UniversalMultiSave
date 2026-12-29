//! Project the active panel family and its fade callbacks once per worker.
//! The parent can be retired only with a unique writer and literal member slots.
use crate::{
    calls::Syntax,
    keys::binding_key,
    source::ScalarText,
    templates::{render, sections},
    Kind,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;
static PARTS: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| sections(galaxy!("SequenceHooks50")));

fn decimal(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|c| c.is_ascii_digit())
}

pub fn fixed_key(address: &str) -> bool {
    let Ok(syntax) = Syntax::parse(address) else {
        return false;
    };
    let words = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let Some((&root, tail)) = words.split_first() else {
        return false;
    };
    root.len() == 19
        && root.starts_with("\"A")
        && root.ends_with('"')
        && root.as_bytes()[2..18]
            .iter()
            .all(|c| matches!(c,b'0'..=b'9'|b'a'..=b'f'))
        && tail
            .chunks(7)
            .all(|part| matches!(part,["+","\"_\"","+","IntToString","(",num,")"] if decimal(num)))
}

fn literal(field: &str) -> bool {
    let Ok(syntax) = Syntax::parse(field) else {
        return false;
    };
    let Some((head, mut tail)) = syntax.items.split_first() else {
        return false;
    };
    if head.kind != Kind::Name || !head.text.starts_with("gv_") {
        return false;
    }
    while !tail.is_empty() {
        tail = match tail {
            [dot, key, rest @ ..] if dot.text == "." && key.kind == Kind::Name => rest,
            [left, i, right, rest @ ..]
                if left.text == "[" && decimal(i.text) && right.text == "]" =>
            {
                rest
            }
            _ => return false,
        };
    }
    true
}

#[derive(Default)]
struct Family {
    writer: Option<String>,
    rejected: bool,
    children: BTreeMap<String, String>,
    addresses: HashSet<String>,
}

#[derive(Default)]
pub struct Hooks {
    families: BTreeMap<String, Family>,
    fades: BTreeMap<u32, Vec<(String, String)>>,
    pub parents: Vec<u32>,
}

fn template(name: &str, values: &[(&str, &str)]) -> String {
    render(PARTS[name], values)
}

impl Hooks {
    pub fn add(
        &mut self,
        owner: u32,
        source: &str,
        owns: &[String],
        needs: &[String],
    ) -> Result<(), String> {
        if !owns.is_empty() {
            self.parents.push(owner);
        }
        if owns.is_empty()
            && !source.contains("UMSW_ResumeFade50")
            && !source.contains("UMSW_ResumeLocal50")
        {
            return Ok(());
        }
        let syntax = Syntax::parse(source)?;
        if !owns.is_empty() {
            let body = syntax.items.iter().map(|t| t.text).collect::<String>();
            for parent in owns {
                let key = format!("\"{}\"", binding_key(parent, "Dialog"));
                let signature = template("signature", &[("parent", parent), ("key", &key)]);
                let family = self.families.entry(parent.clone()).or_default();
                if !literal(parent)
                    || body.matches(&signature).count() != 2
                    || family.writer.replace(key).is_some()
                {
                    family.rejected = true;
                }
            }
        }
        let text = ScalarText::new(source);
        for call in syntax
            .calls("UMSW_Resume")
            .filter(|c| matches!(c.name, "UMSW_ResumeFade50" | "UMSW_ResumeLocal50"))
        {
            let args = call
                .spans
                .iter()
                .map(|&(i, j)| text.slice(i, j).trim())
                .collect::<Vec<_>>();
            let [address, child, parent, step, slot] = args.as_slice() else {
                return Err("Invalid UI sequence arity".into());
            };
            if *slot != "uwSlot" || !fixed_key(address) {
                return Err("Invalid UI sequence slot".into());
            }
            if !decimal(step) || step.bytes().all(|c| c == b'0') {
                return Err("Invalid UI sequence phase".into());
            }
            self.fades
                .entry(owner)
                .or_default()
                .push((address.to_string(), step.to_string()));
            if call.name != "UMSW_ResumeFade50" || (owns.is_empty() && needs.is_empty()) {
                continue;
            }
            let key = Syntax::parse(address)?
                .items
                .iter()
                .map(|t| t.text)
                .collect::<String>();
            let family = self.families.entry(parent.to_string()).or_default();
            if !owns.iter().chain(needs).any(|s| s == parent)
                || !literal(child)
                || !family.addresses.insert(key.clone())
                || family.children.insert(child.to_string(), key).is_some()
            {
                family.rejected = true;
            }
        }
        Ok(())
    }

    pub fn stage(&self, io: &str) -> Result<String, String> {
        if self.fades.is_empty() {
            return Ok(io.into());
        }
        let mut captures = vec![];
        let mut branches = vec![];
        for (owner, items) in &self.fades {
            let statements = |name| {
                items
                    .iter()
                    .map(|(key, step)| template(name, &[("step", step), ("address", key)]))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            let id = owner.to_string();
            captures.push(template(
                "save",
                &[("owner", &id), ("writes", &statements("write"))],
            ));
            branches.push(template(
                "load",
                &[("owner", &id), ("reads", &statements("read"))],
            ));
        }
        let mut out = io.to_owned();
        for (marker, rows, kind) in [
            ("            UMSW_Fields(i,k,true);", captures, "save"),
            ("                UMSW_Fields(i,k,false);", branches, "load"),
        ] {
            if out.matches(marker).count() != 1 {
                return Err(format!("Missing or repeated frame {kind} for UI sequence"));
            }
            out = out.replace(marker, &format!("{}\n{marker}", rows.join("\n")));
        }
        Ok(format!("{}\n{out}", galaxy!("SequenceFade50")))
    }

    pub fn vacancy(&self) -> (String, String) {
        let mut saves = vec![];
        let mut drops = vec![];
        for (parent, family) in &self.families {
            let Some(key) = &family.writer else { continue };
            if family.rejected || family.children.is_empty() {
                continue;
            }
            let mut absent = vec![template("absentParent", &[("parent", parent)])];
            let mut expired = vec![template(
                "expiredParent",
                &[("key", key), ("parent", parent)],
            )];
            let mut clears = vec![];
            for (child, slot) in &family.children {
                absent.push(template("absentChild", &[("child", child)]));
                expired.push(template(
                    "expiredChild",
                    &[("child", child), ("slot", slot), ("parent", parent)],
                ));
                clears.push(render(
                    galaxy!("SequenceDetach50"),
                    &[("child", child), ("slot", slot), ("parent", parent)],
                ));
            }
            // Stale nonzero IDs alone cannot prove that a later dialog is ours.
            let empty = template(
                "empty",
                &[
                    ("absent", &absent.join(" && ")),
                    ("expired", &expired.join(" && ")),
                ],
            );
            saves.push(render(
                galaxy!("SequenceAbsent50"),
                &[("empty", &empty), ("key", key)],
            ));
            drops.push(render(
                galaxy!("SequenceDrop50"),
                &[
                    ("key", key),
                    ("parent", parent),
                    ("clears", &clears.join("\n")),
                ],
            ));
        }
        (saves.join("\n"), drops.join("\n"))
    }

    pub fn bind(&self, io: &str) -> Result<String, String> {
        let (save, drop) = self.vacancy();
        if save.is_empty() {
            return Ok(io.into());
        }
        let start = "    UMS_SaveInt(\"UWNext\",uwNextId);";
        let end="    if (uwRestored!=n) { DataTableSetString(true,\"UMS.Block\",\"Missing continuation reference\"); return false; }";
        if io.matches(start).count() != 1 || io.matches(end).count() != 1 {
            return Err("Missing sequence vacancy hooks".into());
        }
        let body = io
            .replace(start, &format!("{start}\n{save}"))
            .replace(end, &format!("{end}\n{drop}"));
        Ok(format!("{}\n{body}", galaxy!("SequenceRetired50")))
    }

    pub fn runtime(&self, screen: bool) -> Result<(String, String), String> {
        let mut io = self.stage(galaxy!("WaitIO"))?;
        if !self.parents.is_empty() {
            io = self.bind(&io)?;
        }
        let mut safety = galaxy!("WaitSafety").to_string();
        if screen {
            let lines = galaxy!("ScreenHooks50").lines().collect::<Vec<_>>();
            let [check, save, load] = lines.as_slice() else {
                return Err("Invalid screen hooks".into());
            };
            fn before(src: &mut String, marker: &str, hook: &str) -> Result<(), String> {
                if src.matches(marker).count() != 1 {
                    return Err("Missing or repeated screen checkpoint hook".into());
                }
                *src = src.replace(marker, &format!("    {hook}\n{marker}"));
                Ok(())
            }
            before(&mut safety, "    @joinPrepare", check)?;
            before(&mut io, "    @joinNumber", save)?;
            before(&mut io, "    @joinClear", load)?;
        }
        Ok((io, safety))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_use_only_literal_indices() {
        let key = r#""Aabcdef0123456789"+"_"+IntToString(1)"#;
        assert!(fixed_key(key));
        assert!(!fixed_key(&key.replace("(1)", "(Player())")));
        assert!(!fixed_key(&key.replace("(1)", "(-1)")));
        assert!(literal("gv_player[2].card[1]"));
        assert!(!literal("gv_player[2].card[Next()]"));
        assert!(!literal("gv_player[2] + field"));
    }
    #[test]
    fn release_is_scoped_to_the_parent_of_each_child() {
        let mut hooks = Hooks::default();
        for parent in ["gv_A", "gv_B"] {
            let key = format!("\"{}\"", binding_key(parent, "Dialog"));
            let create = template("signature", &[("parent", parent), ("key", &key)]);
            let source=format!("{create} {create} UMSW_ResumeFade50(\"Aabcdef0123456789\",{parent}_button,{parent},1,uwSlot);");
            hooks.add(1, &source, &[parent.to_string()], &[]).unwrap();
        }
        let (_, drop) = hooks.vacancy();
        for parent in ["gv_A", "gv_B"] {
            assert!(drop.contains(&format!(
                "UMSL48_OwnsChild(\"Aabcdef0123456789\",{parent}_button,{parent})"
            )));
        }
        assert!(!drop.contains("@parent"));
    }

    #[test]
    fn no_generation_for_comments_or_ambiguous_hooks() {
        let mut plan = Hooks::default();
        plan.add(1, "// UMSW_ResumeFade50(unknown)", &[], &[])
            .unwrap();
        assert_eq!(plan.stage("original").unwrap(), "original");
        let call = r#"UMSW_ResumeFade50("Aabcdef0123456789",gv_a,gv_parent,2,uwSlot);"#;
        plan.add(3, call, &[], &[]).unwrap();
        assert!(plan.stage("missing").is_err());
        assert!(plan
            .add(4, &call.replace("2,uwSlot", "0,uwSlot"), &[], &[])
            .is_err());
        let (io, _) = plan.runtime(true).unwrap();
        assert_eq!(io.matches("if (uwOwner[i]==3)").count(), 1);
    }
}
