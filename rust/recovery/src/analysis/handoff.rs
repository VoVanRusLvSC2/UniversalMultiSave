//! Recovery proves each local statement pair. The continuation inventory
//! establishes scope, ownership and which values are available on resume.
use super::{input, Analysis, Failure, Scalar};
use std::collections::HashMap;
use ums_galaxy::{
    frames::{
        continuation::{edit::statement, Banks, Program},
        handoff::{
            self,
            stage::{self, Case},
            Inputs, Pending,
        },
    },
    liveness::locals::Pair,
};

fn arg(s: String) -> Scalar {
    Scalar::Text(input(s))
}
fn decode_error(e: serde_json::Error) -> Failure {
    Failure::Query(e.to_string())
}

impl Analysis<'_> {
    pub fn bank_barriers(&mut self, actions: &str) -> Result<Banks, Failure> {
        if !actions.contains("BankWait") {
            return Ok(Banks::new());
        }
        let Some(raw) = self.request(
            "umsBankBarriers",
            &[Scalar::Text(format!("bool Test(){{\n{actions}\n}}"))],
        )?
        else {
            return Ok(Banks::new());
        };
        let pairs: Vec<(usize, String)> = serde_json::from_str(&raw).map_err(decode_error)?;
        Ok(pairs.into_iter().collect())
    }

    pub fn pending(
        &mut self,
        p: &mut Program,
        code: &str,
        name: &str,
        input: Inputs,
    ) -> Result<Pending, Failure> {
        let mut plans = Pending::default();
        let create = input.scope.factories() && !code.contains("uwHandoff");
        let profiles = input.scope.profiles();
        if code.is_empty() || !(create || profiles) {
            return Ok(plans);
        }
        let mut setters = vec![];
        for block in p.blocks().map_err(Failure::InvalidPlan)? {
            for (j, group) in block.windows(3).enumerate() {
                let (prev, i, next) = (group[0], group[1], group[2]);
                let (pc, tag, delay) = &p.rows[i];
                if tag != "game" || delay.len() != 1 || !statement(&p.rows[prev]) {
                    continue;
                }
                let first = &p.rows[prev].1;
                if create && first.contains("Dialog") {
                    if let Some(end) = handoff::tail(p, &block[j + 2..]) {
                        let rest = if end == next {
                            p.rows[next].1.clone()
                        } else {
                            format!("{}\n{}", p.rows[next].1, p.rows[end].1)
                        };
                        let script = arg(format!("void Pending(){{\n{first}\n{rest}\n}}"));
                        if let Some(raw) =
                            self.request("umsPendingUI", &[script, arg(delay[0].clone())])?
                        {
                            let plan = serde_json::from_str(&raw).map_err(decode_error)?;
                            plans.bind(p, &input, (prev, i, end), plan);
                            continue;
                        }
                    }
                }
                let (end, branch, args) = &p.rows[next];
                if !profiles
                    || !matches!(delay[0].as_str(), "0" | "0.0")
                    || !first.contains("BankLoad")
                    || !args.is_empty()
                    || *end == 0
                    || !branch.starts_with("if")
                {
                    continue;
                }
                let script = arg(format!("void Check(){{\n{first}\n{branch}{{}}\n}}"));
                if let Some(raw) = self.request("umsProfileRead", &[script])? {
                    let pair: Pair = serde_json::from_str(&raw).map_err(decode_error)?;
                    if input.integer(&pair.1) {
                        plans.profiles.push((*pc, pair));
                        if *end == next + 2 && statement(&p.rows[next + 1]) {
                            setters.push(next + 1)
                        }
                    }
                }
            }
        }
        if setters.is_empty() || plans.targets.is_empty() || code.contains("uwProfileResume") {
            return Ok(plans);
        }
        let raw = self.result(
            "umsDialogBuilders",
            &[
                arg(code.into()),
                Scalar::Boolean(true),
                Scalar::Text("[]".into()),
                Scalar::Boolean(false),
                Scalar::Text("[]".into()),
                Scalar::Boolean(true),
            ],
        )?;
        let labels: Vec<Pair> = serde_json::from_value(raw).map_err(decode_error)?;
        let mut matching = labels.into_iter().filter(|(owner, _)| owner == name);
        let Some((_, label)) = matching.next() else {
            return Ok(plans);
        };
        if matching.next().is_some()
            || !plans
                .targets
                .iter()
                .any(|(_, (dest, child))| *child && dest == &label)
        {
            return Ok(plans);
        }
        for i in setters {
            let script = arg(format!("void Setter(){{\n{}\n}}", p.rows[i].1));
            if let Some(setter) =
                self.request("umsProfileSetter", &[script, Scalar::Text(label.clone())])?
            {
                if !setter.is_empty() {
                    plans.setter(p, i, label, &setter);
                    break;
                }
            }
        }
        Ok(plans)
    }

    pub fn staged(
        &mut self,
        plans: &Pending,
        slots: &HashMap<String, String>,
        body: &str,
    ) -> Result<Vec<Case>, Failure> {
        let mut fixed = HashMap::new();
        if !body.is_empty() && plans.items.iter().any(|(_, info)| !info.3.is_empty()) {
            let wrapper = arg(format!(
                "bool Frame(bool testConds,bool runActions){{\n{body}\n}}"
            ));
            let rows = self.result("umsFrameIndices", &[wrapper])?;
            let indices: Vec<Pair> = serde_json::from_value(rows).map_err(decode_error)?;
            fixed.extend(indices)
        }
        stage::cases(&plans.items, slots, &fixed).map_err(Failure::InvalidPlan)
    }
}
