//! Intersect undecomposed source writes with the emitted wait-frame roster.
//! A matching name is insufficient. Every publication needs the same owner,
//! literal cell, binding key and native type on both sides of lowering.
use crate::{
    inventory::widget_sites::Syntax,
    transfer::{
        owners::indexed,
        profiles,
        registry::{layout::declaration, subscriptions::Origin},
        Names,
    },
};
use std::collections::{BTreeMap, HashMap};

mod mixed;

#[derive(Default)]
pub struct Windows {
    split: HashMap<String, mixed::Split>,
    partial: HashMap<String, Member>,
    sources: HashMap<String, (String, Names)>,
    bound: HashMap<String, Member>,
    borrowers: HashMap<String, Vec<(String, String, String)>>,
}

#[derive(Clone, Debug)]
pub struct Member {
    pub site: u32,
    pub slot: usize,
    pub kind: String,
    pub bits: BTreeMap<String, u32>,
    pub sample: u32,
}

impl Windows {
    pub fn from_syntax(syntax: &Syntax) -> Self {
        let mut sources = HashMap::new();
        let mut rejected = Names::new();
        let literals: HashMap<_, _> = syntax
            .literals
            .iter()
            .map(|(f, index, pos)| ((f, pos), index))
            .collect();
        let mut owner = HashMap::new();
        for (f, kind, parent) in &syntax.owners {
            if kind != "Control"
                || parent == "?"
                || owner.insert(f, parent).is_some_and(|p| p != parent)
            {
                rejected.insert(f.clone());
            }
        }
        for (f, _, _) in &syntax.direct {
            rejected.insert(f.clone());
        }
        for (f, kind, pos) in &syntax.registrations {
            let Some(parent) = owner.get(f) else { continue };
            if kind != "Control" || syntax.invalid.contains(f) {
                rejected.insert(f.clone());
                continue;
            }
            let cell = if let Some(root) = f.strip_suffix("[]") {
                let Some(i) = literals.get(&(f, pos)) else {
                    rejected.insert(f.clone());
                    continue;
                };
                if root.contains('[') || i.parse::<usize>().is_err() {
                    rejected.insert(f.clone());
                    continue;
                }
                format!("{root}[{i}]")
            } else {
                f.clone()
            };
            let (_, cells) = sources
                .entry(f.clone())
                .or_insert_with(|| ((*parent).clone(), Names::new()));
            if !cells.insert(cell) {
                rejected.insert(f.clone());
            }
        }
        let mut borrowers = HashMap::<_, Vec<_>>::new();
        for ((callback, local), fields, private) in &syntax.borrowed {
            // A shared argument can also be fed from an unrelated family.
            // That needs a joint reconstruction proof before it can qualify.
            let ([field], [_, mailbox, name]) = (fields.as_slice(), private.as_slice()) else {
                rejected.extend(fields.iter().cloned());
                continue;
            };
            let pairs = borrowers.entry(field.clone()).or_default();
            if callback != name
                || !syntax.borrowed_only.contains(field)
                || pairs
                    .iter()
                    .any(|(cb, id, _)| cb == callback && id == local)
            {
                rejected.insert(field.clone());
            }
            pairs.push((callback.clone(), local.clone(), mailbox.clone()));
        }
        sources.retain(|f, _| {
            !rejected.contains(f)
                && (!syntax.borrowed_only.contains(f) || borrowers.contains_key(f))
        });
        Self {
            sources,
            split: mixed::candidates(syntax),
            borrowers,
            ..Default::default()
        }
    }

    pub fn bind(&mut self, notes: &[String]) {
        self.bind_with_workers(notes, &[]);
    }

    pub fn bind_with_workers(&mut self, notes: &[String], local: &[String]) {
        self.bound.clear();
        self.partial.clear();
        let mut parents = HashMap::<String, String>::new();
        // Local callbacks and projected workers are published separately.
        // Every borrowed field needs a unique control codec for each reader.
        let mut waits = HashMap::new();
        for row in notes.iter().chain(local) {
            let Some(data) = row.strip_prefix("WaitControl48\t") else {
                continue;
            };
            let parts = data.split('\t').collect::<Vec<_>>();
            let [owner, callback, variable, slot] = parts.as_slice() else {
                continue;
            };
            if owner.parse::<u32>().is_ok_and(|n| n > 0)
                && slot
                    .strip_prefix("uwDatacontrol")
                    .and_then(|s| s.parse::<usize>().ok())
                    .is_some_and(|n| n > 0)
            {
                *waits.entry((*callback, *variable)).or_insert(0usize) += 1;
            }
        }

        let mut rejected = Names::new();
        for line in notes {
            let Some(data) = line.strip_prefix("WindowMember50\t") else {
                continue;
            };
            let parts = data.split('\t').collect::<Vec<_>>();
            let [owner, cell, parent, field, native, mask, key] = parts.as_slice() else {
                continue;
            };
            let f = declaration(field);
            let (source, cells, target) = if let Some((source, cells)) = self.sources.get(&f) {
                (source, cells, &mut self.bound)
            } else if let Some(split) = self.split.get(&f) {
                let source = parents
                    .entry(f.clone())
                    .or_insert_with(|| parent.to_string());
                (&*source, &split.cells, &mut self.partial)
            } else {
                continue;
            };
            let id = owner.parse::<u32>();
            let suffix = cell
                .strip_prefix("uwDataint")
                .and_then(|s| s.parse::<usize>().ok());
            let (Ok(site), Some(slot), Ok(bit)) = (id, suffix, mask.parse::<u32>()) else {
                continue;
            };
            let expected = member_key(field);
            let kind = format!("c_triggerControlType{native}");
            let m = target.entry(f.clone()).or_insert_with(|| Member {
                site,
                slot,
                kind: kind.clone(),
                bits: BTreeMap::new(),
                sample: 0,
            });
            if m.site != site
                || site == 0
                || m.slot != slot
                || slot == 0
                || kind != m.kind
                || !matches!(*native, "Image" | "Label")
                || source != *parent
                || !cells.contains(*field)
                || !bit.is_power_of_two()
                || bit > 1 << 27
                || expected != *key
                || m.bits.values().any(|b| *b == bit)
                || m.bits.insert(field.to_string(), bit).is_some()
            {
                rejected.insert(f);
            }
        }
        self.partial.retain(|f, m| {
            !rejected.contains(f) && self.split[f].parents.get(&parents[f]) == Some(&m.bits.len())
        });
        self.bound.retain(|f, m| {
            !rejected.contains(f)
                && self.sources[f].1.len() == m.bits.len()
                && self.borrowers.get(f).is_none_or(|pairs| {
                    pairs
                        .iter()
                        .all(|(cb, local, _)| waits.get(&(cb.as_str(), local.as_str())) == Some(&1))
                })
        });
    }

    pub fn borrow_record(
        &self,
        path: &str,
        accepted: impl Fn(&str, &str) -> bool,
    ) -> Option<String> {
        let key = declaration(path);
        self.bound.get(&key)?;
        let pairs = self.borrowers.get(&key)?;
        if !pairs.iter().all(|(cb, id, _)| accepted(cb, id)) {
            return None;
        }
        let descriptors = pairs
            .iter()
            .map(|(cb, local, mailbox)| format!("{cb}:{local}:{mailbox}"))
            .collect::<Vec<_>>()
            .join(",");
        Some(format!(
            "FrameBorrow50\tControl\t{path}\t{}\t{descriptors}",
            pairs.len()
        ))
    }

    pub fn resolve(
        &self,
        path: &str,
        axes: &[(String, String)],
        origin: &Origin,
    ) -> Option<Member> {
        let key = declaration(path);
        Self::typed(path, axes, origin, self.bound.get(&key)?)
    }

    pub fn subset(
        &self,
        path: &str,
        axes: &[(String, String)],
        origin: &Origin,
        occupied: &Names,
    ) -> Option<Member> {
        let key = declaration(path);
        let m = self.partial.get(&key)?;
        if !self.split.get(&key)?.eligible(path, axes, occupied)
            || m.bits.keys().any(|id| occupied.contains(id))
        {
            return None;
        }
        Self::typed(path, axes, origin, m)
    }

    fn typed(path: &str, axes: &[(String, String)], origin: &Origin, m: &Member) -> Option<Member> {
        let (native, changes, initial) = origin;
        if native != &m.kind {
            return None;
        }
        let writes: Names = changes.iter().cloned().collect();
        let mut supported = profiles::registered(
            native.strip_prefix("c_triggerControlType")?,
            &writes,
            &initial.iter().cloned().collect(),
        );
        // Only stamped factory children have a reset path for these
        // setter-only properties when the checkpoint has no override.
        supported.extend(profiles::window_resets());
        let mut result = m.clone();
        if !writes.is_subset(&supported) {
            let kind = native.strip_prefix("c_triggerControlType")?;
            result.sample = profiles::samples(
                kind,
                &[format!("libNtve_gf_CreateDialogItem{kind}")],
                &writes,
                Some(&supported),
            );
            if result.sample == 0 {
                return None;
            }
        }
        match axes {
            [] if m.bits.len() == 1 && m.bits.contains_key(path) => {}
            [(axis, size)] if axis == "i0" && path.ends_with("[i0]") => {
                let count = size.parse::<usize>().ok()?;
                for id in m.bits.keys() {
                    if index(id)?.parse::<usize>().ok()? >= count {
                        return None;
                    }
                }
            }
            _ => return None,
        }
        Some(result)
    }
}

fn index(field: &str) -> Option<&str> {
    field.strip_suffix(']')?.split_once('[').map(|p| p.1)
}
pub fn member_key(field: &str) -> String {
    let path = declaration(field).replace("[]", "[i0]");
    let axes = index(field)
        .map(|i| vec![i.to_string()])
        .unwrap_or_default();
    indexed(&path, "Control", &axes)
}

impl Member {
    pub fn dispatch(&self, action: impl Fn(u32) -> String) -> String {
        let fallback = action(0);
        self.dispatch_or(action, &fallback)
    }

    pub fn dispatch_or(&self, action: impl Fn(u32) -> String, fallback: &str) -> String {
        let mut code = String::new();
        for (id, bit) in &self.bits {
            let Some(i) = index(id) else {
                return action(*bit);
            };
            code.push_str(&format!("if (i0=={i}) {{ {} }} else ", action(*bit)));
        }
        format!("{code}{{ {fallback} }}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source() -> Syntax {
        let mut syntax = Syntax::default();
        for n in 1..=2 {
            syntax
                .owners
                .push(("gv_badges[]".into(), "Control".into(), "lv_dialog".into()));
            syntax
                .registrations
                .push(("gv_badges[]".into(), "Control".into(), n));
            syntax
                .literals
                .push(("gv_badges[]".into(), n.to_string(), n));
        }
        syntax
    }

    fn rows() -> Vec<String> {
        [1, 2]
            .into_iter()
            .map(|n| {
                let id = format!("gv_badges[{n}]");
                format!(
                    "WindowMember50\t123\tuwDataint2\tlv_dialog\t{id}\tImage\t{n}\t{}",
                    member_key(&id)
                )
            })
            .collect()
    }

    #[test]
    fn every_borrower_requires_a_unique_lowered_control_slot() {
        let mut syntax = source();
        syntax.borrowed_only.insert("gv_badges[]".into());
        for reader in ["move", "hide"] {
            syntax.borrowed.push((
                (reader.into(), "arg".into()),
                vec!["gv_badges[]".into()],
                vec!["call".into(), format!("mail_{reader}"), reader.into()],
            ));
        }
        let mut plan = Windows::from_syntax(&syntax);
        let mut notes = rows();
        notes.push("WaitControl48\t12\tmove\targ\tuwDatacontrol1".into());
        let local = "WaitControl48\t13\thide\targ\tuwDatacontrol2".to_owned();
        for worker in [
            vec![],
            vec![local.clone(), local.clone()],
            vec![local.replace("arg", "other")],
            vec![local.replace("control", "int")],
        ] {
            plan.bind_with_workers(&notes, &worker);
            assert!(plan.bound.is_empty());
        }
        plan.bind_with_workers(&notes, &[local]);
        assert_eq!(plan.bound["gv_badges[]"].bits.len(), 2);
        assert!(plan
            .borrow_record("gv_badges[i0]", |cb, _| cb == "move")
            .is_none());
        assert_eq!(
            plan.borrow_record("gv_badges[i0]", |_, _| true).unwrap(),
            "FrameBorrow50\tControl\tgv_badges[i0]\t2\tmove:arg:mail_move,hide:arg:mail_hide"
        );
    }

    #[test]
    fn split_cells_require_unique_bounded_writers_and_disjoint_factories() {
        let path = "gv_badges[i0]";
        let origin: Origin = (
            "c_triggerControlTypeImage".into(),
            vec!["DialogControlFadeTransparency".into()],
            vec![],
        );
        let mut syntax = source();
        syntax.owners[1].2 = "window".into();
        let occupied = Names::from(["gv_badges[2]".into()]);
        let axes = [("i0".into(), "3".into())];
        let bind = |s: &Syntax| {
            let mut windows = Windows::from_syntax(s);
            windows.bind(&rows()[..1]);
            assert!(windows.resolve(path, &axes, &origin).is_none());
            windows
        };
        let plan = bind(&syntax);
        let mut overrides = origin.clone();
        overrides.1.extend([
            "libNtve_gf_SetDialogItemStyle".into(),
            "libNtve_gf_SetDialogItemRenderPriority".into(),
        ]);
        let picked = plan.subset(path, &axes, &overrides, &occupied).unwrap();
        assert_eq!(
            picked.dispatch_or(|bit| bit.to_string(), "live"),
            "if (i0==1) { 1 } else { live }"
        );
        assert!(plan
            .subset(path, &axes, &origin, &Names::from(["gv_badges[1]".into()]))
            .is_none());
        assert!(plan
            .subset(path, &[("i0".into(), "2".into())], &origin, &occupied)
            .is_none());
        let mut unknown = origin.clone();
        unknown.1.push("UnknownAction".into());
        assert!(plan.subset(path, &axes, &unknown, &occupied).is_none());
        syntax.literals[1].1 = "1".into();
        assert!(bind(&syntax)
            .subset(path, &axes, &origin, &occupied)
            .is_none());
        syntax.literals.pop();
        assert!(bind(&syntax)
            .subset(path, &axes, &origin, &occupied)
            .is_none());
    }

    #[test]
    fn every_cell_requires_its_own_claim_and_exact_frame_recipe() {
        let path = "gv_badges[i0]";
        let axes = [("i0".into(), "3".into())];
        let mut origin: Origin = (
            "c_triggerControlTypeImage".into(),
            vec!["DialogControlFadeTransparency".into()],
            vec![],
        );
        let mut plan = Windows::from_syntax(&source());
        let mut lines = rows();
        plan.bind(&lines);
        let m = plan.resolve(path, &axes, &origin).unwrap();
        assert_eq!(
            m.dispatch(|bit| bit.to_string()),
            "if (i0==1) { 1 } else if (i0==2) { 2 } else { 0 }"
        );
        assert!(plan
            .resolve(path, &[("i0".into(), "2".into())], &origin)
            .is_none());
        origin
            .1
            .push("libNtve_gf_SetDialogItemDesaturationColor".into());
        assert_eq!(plan.resolve(path, &axes, &origin).unwrap().sample, 32768);
        origin.1.push("UnknownAction".into());
        assert!(plan.resolve(path, &axes, &origin).is_none());
        origin.1.pop();
        let second = lines.pop().unwrap();
        plan.bind(&lines);
        assert!(plan.resolve(path, &axes, &origin).is_none());
        for bad in [
            second.replace("123", "124"),
            second.replace("uwDataint2", "uwDataint1"),
            second.replace("lv_dialog", "lv_sibling"),
            second.replace("Image", "Label"),
            second.replace("IntToString(2)", "IntToString(1)"),
            second.replace("Image\t2", "Image\t1"),
        ] {
            plan.bind(&[lines[0].clone(), bad]);
            assert!(plan.resolve(path, &axes, &origin).is_none());
        }
        let mut other = source();
        other.owners[1].2 = "lv_other".into();
        let mut plan = Windows::from_syntax(&other);
        plan.bind(&rows());
        assert!(plan.resolve(path, &axes, &origin).is_none());
    }
}
