//! Plan scalar controls as families. Alias safety must be settled before
//! assigning ownership or trusting handler evidence from any sibling.
use super::{retirement, Families};
use crate::{
    inventory::{
        dialogs::{Claim, Control, Ownership, Staged, Workers},
        policy::Field,
    },
    keys::binding_key,
    templates::render,
    transfer::{copies, Names, Routes},
};

#[derive(Default)]
pub struct Inputs {
    pub builders: Names,
    pub specialized: Names,
    pub shared: Names,
    pub imports: Names,
    pub families: Families,
    pub parents: Routes,
    pub copies: Routes,
    pub image_candidates: Names,
    pub initializers: Routes,
    pub flags: Vec<Control>,
    pub images: Vec<Staged>,
    pub workers: Workers,
    pub moving: Names,
    pub positioned: Names,
    pub factories: Vec<(String, bool, String)>,
    pub rebuild: bool,
    pub forget: bool,
    pub guards: Vec<String>,
}

pub struct Plan {
    pub eligible: Names,
    pub children: Names,
    pub private: Names,
    pub discard: Names,
    pub direct: Vec<Claim>,
    pub staged: Vec<Claim>,
    pub panels: Families,
    pub extra: Vec<String>,
    pub lines: Vec<String>,
    pub notes: Vec<String>,
}

impl Inputs {
    pub fn plan(mut self, fields: &[Field]) -> Plan {
        let mut eligible = Names::new();
        let mut available = Names::new();
        for field in fields {
            match field.kind.as_str() {
                "Dialog" => {
                    eligible.insert(field.path.clone());
                }
                "Control" if field.axes.is_empty() => {
                    available.insert(field.path.clone());
                }
                _ => {}
            }
        }
        self.parents.retain(|name, parent| {
            eligible.contains(parent)
                && self.builders.contains(parent)
                && available.contains(name)
                && !self.specialized.contains(name)
                && !self.shared.contains(name)
        });
        let children: Names = self.parents.keys().cloned().collect();
        let (invalid, discard) = copies::filter(
            &self.copies,
            &available,
            &self.families.iter().map(|(key, _)| key.clone()).collect(),
            &self.parents,
            &self.imports,
            &self.shared,
            &self.image_candidates,
        );
        self.families.retain(|(owner, _)| !invalid.contains(owner));
        let retired = retirement(
            self.families,
            &children,
            &self.imports,
            &Routes::new(),
            false,
        );
        let policy = Ownership {
            initializers: self.initializers,
            children: self.parents,
            private: retired.owners,
            imports: self.imports,
        };
        let direct = policy.direct(self.flags);
        let staged = policy.staged(&self.images, &self.workers);
        let mut lines = vec![];
        let preflight = self.rebuild || !self.factories.is_empty();
        if preflight {
            lines.push(galaxy!("WidgetPreflight").into());
        }
        lines.extend(self.guards);
        for (name, control, body) in self.factories {
            let key = binding_key(&name, if control { "Control" } else { "Dialog" });
            lines.push(render(
                galaxy!("ScalarFactory").trim_end(),
                &[("key", &key), ("body", &body)],
            ));
        }
        if preflight || self.forget || !children.is_empty() {
            lines.push(galaxy!("ForgetControl").into());
        }
        lines.extend(retired.code);
        let mut notes = retired.notes;
        notes.extend(staged.notes);
        if !staged.controls.is_empty() {
            let mut moving: Vec<_> = staged
                .controls
                .iter()
                .map(|(key, _)| key)
                .filter(|key| self.moving.contains(*key))
                .collect();
            moving.sort_unstable();
            moving.dedup();
            if !moving.is_empty() && self.positioned.is_empty() {
                lines.push(galaxy!("StockPosition").into());
            }
            for key in moving {
                self.positioned.insert(key.clone());
                notes.push(format!("StagedPosition\tControl\t{key}"));
            }
            lines.push(galaxy!("CheckStartupImage").into());
        }
        // Constructors do not capture later anchor changes or inherited sizes.
        let mut extra: Vec<_> = children.difference(&self.positioned).cloned().collect();
        extra.sort_unstable();
        if !extra.is_empty() && self.positioned.is_empty() {
            lines.push(galaxy!("StockPosition").into());
        }
        notes.extend(
            extra
                .iter()
                .map(|key| format!("StockPosition\tControl\t{key}")),
        );
        Plan {
            eligible,
            children,
            private: policy.private,
            discard,
            direct,
            staged: staged.controls,
            panels: staged.panels,
            extra,
            lines,
            notes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::dialogs::Edge;
    fn fixture() -> (Inputs, Vec<Field>) {
        let control = Control {
            child: "icon".into(),
            callback: "create".into(),
            trigger: "start".into(),
            kind: "Image".into(),
            writes: 4,
        };
        let input = Inputs {
            builders: Names::from(["panel".into()]),
            parents: Routes::from([
                ("icon".into(), "panel".into()),
                ("label".into(), "panel".into()),
            ]),
            families: vec![("panel".into(), vec!["icon".into(), "label".into()])],
            initializers: Routes::from([("start".into(), "create".into())]),
            flags: vec![control],
            ..Default::default()
        };
        let fields = [
            ("panel", "Dialog"),
            ("icon", "Control"),
            ("label", "Control"),
        ]
        .into_iter()
        .map(|(path, kind)| Field {
            path: path.into(),
            kind: kind.into(),
            axes: vec![],
        })
        .collect();
        (input, fields)
    }
    #[test]
    fn incomplete_family_cannot_certify_a_sibling() {
        for case in 0..5 {
            let (mut input, mut fields) = fixture();
            match case {
                0 => fields[2].axes.push(("i".into(), "4".into())),
                1 => {
                    input.shared.insert("label".into());
                }
                2 => {
                    input.specialized.insert("label".into());
                }
                3 => {
                    input.builders.clear();
                }
                _ => {
                    input.copies.insert("unknown".into(), "label".into());
                }
            }
            let plan = input.plan(&fields);
            assert!(plan.direct.is_empty() && plan.private.is_empty());
            assert_eq!(plan.discard.contains("unknown"), case == 4);
        }
    }

    #[test]
    fn moving_and_stock_controls_share_one_position_helper() {
        let (mut input, fields) = fixture();
        input.workers.record(
            "start".into(),
            vec![Edge::Parent("panel".into()), Edge::Child("icon".into())],
        );
        input.images.push(Staged {
            control: input.flags.pop().unwrap(),
            members: vec!["icon".into()],
            profile: vec![],
            fade: false,
        });
        input.moving.extend(["icon".into(), "label".into()]);
        let plan = input.plan(&fields);
        assert_eq!(plan.staged.len(), 1);
        assert_eq!(plan.extra, ["label"]);
        assert_eq!(
            plan.lines
                .iter()
                .filter(|s| s.as_str() == galaxy!("StockPosition"))
                .count(),
            1
        );
    }
    #[test]
    fn keep_prior_layout_and_literal_markers() {
        let (mut input, fields) = fixture();
        input.positioned.insert("label".into());
        input
            .factories
            .push(("icon".into(), true, "Use(\"@key\");".into()));
        let plan = input.plan(&fields);
        assert_eq!(plan.direct.len(), 1);
        assert_eq!(plan.extra, ["icon"]);
        assert!(plan.lines.iter().any(|s| s.contains("Use(\"@key\");")));
        assert!(!plan.lines.iter().any(|s| s == galaxy!("StockPosition")));
    }
}
