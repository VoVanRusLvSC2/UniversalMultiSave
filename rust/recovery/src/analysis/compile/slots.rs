//! Slot allocation depends on both the instruction and the values used to
//! recreate a control. Never recycle a local that the replay recipe reads.
use super::{Analysis, Failure, Frame, Names};
use ums_galaxy::{
    frames::{
        allocation::{self, Allocation, Lines},
        control_slots::{self, Cell, Explicit, Steps},
        planning::Slots,
    },
    liveness::{locals::Pair, Live},
    tokens, Kind,
};

pub(super) struct Space {
    pub data: Vec<Pair>,
    pub required: Live,
    pub borrowed: Vec<Pair>,
    pub models: bool,
    pub lines: Lines,
    pub banks: Lines,
    pub count: usize,
}

pub(super) struct Layout {
    pub plan: Allocation,
    pub live: Live,
    pub explicit: Explicit,
    pub inferred: Vec<Cell>,
    pub steps: Steps,
}

impl Space {
    pub fn assign(
        self,
        ast: &mut Analysis<'_>,
        frame: &mut Frame<'_>,
        decl: &str,
        initial: &str,
        actions: &str,
    ) -> Result<Layout, Failure> {
        let names = self
            .data
            .iter()
            .filter(|(kind, name)| kind == "region" && identifier(name))
            .map(|(_, n)| n.clone())
            .collect::<Vec<_>>();
        let geometry = if names.is_empty() {
            Default::default()
        } else {
            ast.local_shapes(
                (decl, initial, actions),
                names,
                frame.readers.take(),
                std::mem::take(&mut frame.shapes),
            )?
        };
        let mut handles = control_slots::Bindings::default();
        if let Some(registry) = frame.registry {
            if let Some(query) = registry
                .query(actions, decl, initial, &self.data, &frame.controls)
                .map_err(Failure::InvalidPlan)?
            {
                handles = ast.control_aliases(actions, query)?;
            }
        }
        let mut slots = Slots {
            data: self.data,
            geometry,
            controls: std::mem::take(&mut frame.controls),
            handles: handles.keys().cloned().collect(),
            lines: self.lines,
            count: self.count,
            required: self.required,
            models: self.models,
            borrowed: self.borrowed,
        };
        let (mut plan, mut live) = slots.assign(actions).map_err(Failure::InvalidPlan)?;
        if !live.is_empty() {
            let aliases = allocation::aliases(actions, &plan.fields);
            if !aliases.is_empty() {
                if let Some((source, roots)) = ast.unit_cells(actions, &aliases)? {
                    allocation::refine(
                        &source,
                        &roots,
                        &aliases,
                        &slots.lines,
                        &mut live,
                        &slots.required,
                    );
                }
            }
            slots.owners(&mut live);
        }
        control_slots::park(&mut plan, &slots, actions, &self.banks);
        let explicit = if frame.bind {
            control_slots::explicit(frame.owner, &plan.fields, &slots.controls)
                .map_err(Failure::InvalidPlan)?
        } else {
            vec![]
        };
        let inferred: Vec<_> = plan
            .fields
            .iter()
            .filter_map(|(var, cell)| Some((var.clone(), cell.clone(), handles.get(var)?.clone())))
            .collect();
        let steps = control_slots::steps(&inferred, &plan.active, slots.count);
        Ok(Layout {
            plan,
            live,
            explicit,
            inferred,
            steps,
        })
    }
}

fn identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c == '_' || c.is_alphabetic())
        && chars.all(|c| c == '_' || c.is_alphanumeric())
}

pub(super) fn variant_flags(locals: &[String], actions: &str) -> Result<Vec<String>, Failure> {
    if !actions.contains("UMSL48_OwnsChild(") {
        return Ok(vec![]);
    }
    let mut names = Names::new();
    for token in tokens(actions) {
        let t = token.map_err(|e| Failure::InvalidPlan(e.to_string()))?;
        if t.kind == Kind::Name {
            names.insert(t.text.into());
        }
    }
    Ok(locals
        .iter()
        .filter_map(|d| {
            let name = d.trim().strip_prefix("bool ")?.strip_suffix(';')?;
            let key = name.strip_prefix("lv_umsVariant50_")?;
            (key.len() == 16
                && key
                    .bytes()
                    .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
                && names.contains(name)
                && names.contains(&format!("gv_umsVariant50_{key}_0")))
            .then(|| name.into())
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variant_flags_require_real_paired_tokens() {
        let declarations = vec!["bool lv_umsVariant50_0123456789abcdef;".to_string()];
        let body = "UMSL48_OwnsChild(lv_umsVariant50_0123456789abcdef);";
        let owner = "gv_umsVariant50_0123456789abcdef_0";
        for tail in [
            format!("//{owner}"),
            format!("\"{owner}\";"),
            format!("{owner}_other = 1;"),
        ] {
            assert!(variant_flags(&declarations, &format!("{body} {tail}"))
                .unwrap()
                .is_empty());
        }
        assert_eq!(
            variant_flags(&declarations, &format!("{body} {owner}=2;")).unwrap(),
            ["lv_umsVariant50_0123456789abcdef"]
        );
    }
}
