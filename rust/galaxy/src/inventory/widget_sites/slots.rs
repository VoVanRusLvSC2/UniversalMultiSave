//! Indexed UI owners and anonymous children share a single publication plan.
//! Validate every span before exposing generated handles to the compiler.
use super::{escapes, root, Names, Publication, Sites, Syntax};
use crate::{
    keys::{binding_key, fingerprint},
    source::ScalarText,
};
use std::collections::{HashMap, HashSet};
pub type Constructor = (String, String, Vec<String>, String, usize, String);
pub type Effects = (String, Vec<String>, Vec<String>);
pub struct Child {
    pub creator: String,
    pub args: Vec<String>,
    pub start: usize,
    pub end: usize,
    pub stop: usize,
    pub mode: String,
    pub proof: Option<Vec<String>>,
}
pub struct Family {
    pub owner: String,
    pub index: String,
    pub decl: usize,
    pub size: String,
    pub sites: Vec<Child>,
    pub transfers: Vec<(String, String)>,
    pub private: Vec<String>,
}
#[derive(Default)]
pub struct Candidates {
    pub recipes: Vec<Constructor>,
    pub families: Vec<Family>,
    pub unbound: Names,
}
#[derive(Default)]
pub struct Plan {
    pub edits: Sites,
    pub suffixes: Sites,
    pub recipes: Vec<Constructor>,
    // Dict updates must preserve AST order even for elements 10 and above.
    pub anonymous: Vec<(String, Publication)>,
    pub effects: Vec<(String, Effects)>,
    pub images: Vec<(String, String)>,
    pub transfers: Vec<(String, String)>,
}

fn claim(key: &str, kind: &str, index: &str, target: &str) -> String {
    let key = binding_key(key, kind);
    format!(
        " UMSL47_Claim(\"{key}_\"+IntToString({index}),{},{target});",
        kind == "Control"
    )
}

impl Plan {
    fn family(&mut self, source: &str, family: Family, stem: &str) -> Result<(), String> {
        let Family {
            owner,
            index,
            decl,
            size,
            sites,
            transfers,
            ..
        } = family;
        let view = ScalarText::new(source);
        let len = source.chars().count();
        if decl == 0 || decl > len || view.slice(decl - 1, decl) != ";" {
            return Err(format!("Bad dialog declaration span for {owner}"));
        }
        let mut previous = decl;
        let mut line = 1;
        let mut cursor = 0;
        for (ordinal, child) in sites.into_iter().enumerate() {
            let Child {
                creator,
                args,
                start,
                end,
                stop,
                mode,
                proof,
            } = child;
            if !(previous <= start
                && start < end
                && end < stop
                && stop <= len
                && view.slice(start, end).starts_with(&creator)
                && view.slice(end - 1, end) == ")"
                && view.slice(stop - 1, stop) == ";")
            {
                return Err(format!("Bad anonymous control span for {owner}"));
            }
            previous = stop;
            line += view
                .slice(cursor, start)
                .bytes()
                .filter(|b| *b == b'\n')
                .count();
            cursor = start;
            let name = format!("{stem}{ordinal}");
            let key = format!("{name}[i0]");
            let field = format!("{name}[]");
            let target = format!("{name}[{index}]");
            self.edits
                .entry(decl)
                .or_default()
                .push_str(&format!(" int[{size}] {name};"));
            self.edits
                .entry(start)
                .or_default()
                .push_str(&format!("{target}=UMSL47_RegisterControl("));
            self.edits.entry(end).or_default().push(')');
            self.edits
                .entry(stop)
                .or_default()
                .push_str(&claim(&key, "Control", &index, &target));
            self.anonymous
                .push((field.clone(), (owner.clone(), creator.clone(), line)));
            if !mode.is_empty() {
                if creator == "libNtve_gf_CreateDialogItemImage"
                    && matches!(mode.as_str(), "fixed" | "fade")
                {
                    let effects = if mode == "fade" {
                        vec!["DialogControlFadeTransparency".into()]
                    } else {
                        vec![]
                    };
                    self.effects.push((
                        field.clone(),
                        ("c_triggerControlTypeImage".into(), effects, vec![]),
                    ));
                }
                self.images.push((key, mode));
            } else if let Some(effects) = proof {
                if let Some(kind @ ("Label" | "Image")) =
                    creator.strip_prefix("libNtve_gf_CreateDialogItem")
                {
                    self.effects.push((
                        field.clone(),
                        (
                            format!("c_triggerControlType{kind}"),
                            effects.clone(),
                            effects,
                        ),
                    ));
                }
            }
            self.recipes
                .push((field, owner.clone(), args, index.clone(), stop, creator));
        }
        self.transfers.extend(transfers);
        Ok(())
    }
}
impl Candidates {
    pub fn plan(
        self,
        syntax: &Syntax,
        source: &str,
        others: &[String],
        direct: &Names,
        observed: &Names,
    ) -> Result<Plan, String> {
        let mut plan = Plan::default();
        let mut offsets = HashMap::new();
        // Keep source order for overlapping sibling hit tests. Duplicate rows
        // for the same key retain the final recipe at its original position.
        for recipe in self.recipes {
            let key = &recipe.0;
            if direct.contains(key) || !observed.contains(key) || escapes(root(key), others) {
                continue;
            }
            if let Some(&slot) = offsets.get(key) {
                plan.recipes[slot] = recipe;
            } else {
                offsets.insert(key.clone(), plan.recipes.len());
                plan.recipes.push(recipe);
            }
        }
        let mut roots = Names::new();
        let mut named_children = Names::new();
        for (key, parent, ..) in &plan.recipes {
            if parent.is_empty() {
                roots.insert(key.clone());
            } else {
                named_children.insert(parent.clone());
            }
        }
        let mut seen = HashSet::new();
        let mut repeated = Names::new();
        for family in &self.families {
            if !seen.insert(family.owner.clone()) {
                repeated.insert(family.owner.clone());
            }
        }
        let mut unbound = self.unbound;
        for family in self.families {
            let owner = &family.owner;
            if repeated.contains(owner)
                || !roots.contains(owner)
                || named_children.contains(owner)
                || family.sites.is_empty()
                || family.private.iter().any(|name| escapes(name, others))
            {
                continue;
            }
            // A stable UMS12 key may never depend on source lines or offsets.
            let stem = format!("gv_umsAnon48_{}_", fingerprint(owner));
            if source.contains(&stem) || escapes(&stem, others) {
                continue;
            }
            unbound.remove(owner);
            plan.family(source, family, &stem)?;
        }
        // Never reconstruct a bare dialog if its children cannot follow it.
        roots.retain(|name| !unbound.contains(name));
        plan.recipes.retain(|(key, parent, ..)| {
            !unbound.contains(key) && (parent.is_empty() || roots.contains(parent))
        });
        let index: HashMap<_, _> = plan
            .recipes
            .iter()
            .map(|(key, _, _, slot, end, _)| (key, (slot, *end)))
            .collect();
        for (field, kind, _) in &syntax.registrations {
            let Some(&(slot, end)) = index.get(field) else {
                continue;
            };
            let text = claim(
                &field.replace("[]", "[i0]"),
                kind,
                slot,
                &field.replace("[]", &format!("[{slot}]")),
            );
            if plan
                .suffixes
                .insert(end, text.clone())
                .is_some_and(|prior| prior != text)
            {
                return Err(format!("Conflicting dialog assignments at {end}"));
            }
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input(offset: usize) -> Candidates {
        Candidates {
            recipes: vec![(
                "w[]".into(),
                "".into(),
                vec![],
                "i".into(),
                offset + 2,
                "DialogCreate".into(),
            )],
            families: vec![Family {
                owner: "w[]".into(),
                index: "i".into(),
                decl: offset + 2,
                size: "4".into(),
                sites: vec![Child {
                    creator: "f".into(),
                    args: vec![],
                    start: offset + 2,
                    end: offset + 5,
                    stop: offset + 6,
                    mode: String::new(),
                    proof: None,
                }],
                transfers: vec![],
                private: vec!["mailbox".into()],
            }],
            unbound: Names::from(["w[]".into()]),
        }
    }
    fn plan(input: Candidates, text: &str, others: &[String]) -> Result<Plan, String> {
        input.plan(
            &Syntax::default(),
            text,
            others,
            &Names::new(),
            &Names::from(["w[]".into()]),
        )
    }
    #[test]
    fn line_offsets_do_not_affect_keys() {
        let a = plan(input(0), "x;f();", &[]).unwrap();
        let b = plan(input(5), "// 🪐\nx;f();", &[]).unwrap();
        assert_eq!(a.edits[&6], b.edits[&11]);
        assert_eq!(b.anonymous[0].1 .2, 2);
        assert_eq!(b.recipes.len(), 2);
    }
    #[test]
    fn ambiguous_and_external_families_never_replay_empty_owners() {
        let mut multiple = input(0);
        multiple.families.extend(input(0).families);
        assert!(plan(multiple, "x;f();", &[]).unwrap().recipes.is_empty());
        let plan = plan(input(0), "x;f();", &["mailbox=7;".into()]).unwrap();
        assert!(plan.recipes.is_empty() && plan.edits.is_empty());
    }
    #[test]
    fn reject_invalid_or_overlapping_sites() {
        assert!(plan(input(0), "x;g();", &[]).is_err());
        let mut duplicate = input(0);
        duplicate.families[0]
            .sites
            .extend(input(0).families.pop().unwrap().sites);
        assert!(plan(duplicate, "x;f();", &[]).is_err());
    }
    #[test]
    fn double_digit_siblings_keep_constructor_order() {
        let mut group = input(0);
        let sites = &mut group.families[0].sites;
        sites.clear();
        for i in 0..12 {
            let start = 2 + i * 4;
            sites.push(Child {
                creator: "f".into(),
                args: vec![],
                start,
                end: start + 3,
                stop: start + 4,
                mode: "fixed".into(),
                proof: None,
            });
        }
        let result = plan(group, &format!("x;{}", "f();".repeat(12)), &[]).unwrap();
        for (i, (field, _)) in result.images.iter().enumerate() {
            assert!(field.ends_with(&format!("_{i}[i0]")));
            assert!(result.anonymous[i].0.ends_with(&format!("_{i}[]")));
        }
        assert_eq!(result.images.len(), 12);
    }
}
