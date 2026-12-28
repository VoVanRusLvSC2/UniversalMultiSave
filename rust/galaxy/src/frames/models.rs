//! Store realized constructor arguments rather than invoking a map's
//! selection or reward code again. Model order contributes to the schema.
use super::{sections, slots::storage_type};
use crate::source::ScalarText;
use crate::{
    calls::Syntax,
    liveness::{
        after_wait,
        locals::{indices, Pair},
    },
    tokens, Kind,
};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub mod borrowed;
mod factory;
mod timed;

static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FrameModels")));
pub type Timed = HashMap<String, (Vec<String>, usize)>;

struct Variant {
    line: usize,
    inputs: Vec<Pair>,
    call: String,
}
struct Named {
    key: String,
    color: String,
    choices: Vec<(usize, String, String)>,
}
#[derive(Default)]
struct Model {
    variants: Vec<Variant>,
    named: Option<Named>,
}

#[derive(Default)]
pub struct Plan {
    order: Vec<String>,
    models: HashMap<String, Model>,
    locals: Vec<String>,
    cells: Vec<Pair>,
}

fn discriminator(line: usize) -> String {
    format!("uwModel47_kind{line}")
}
fn live(source: &str) -> Result<HashSet<String>, String> {
    Ok(after_wait(source)?.into_values().flatten().collect())
}
fn row(lines: &mut [String], line: usize) -> Result<&mut String, String> {
    lines
        .get_mut(line.wrapping_sub(1))
        .ok_or_else(|| format!("invalid visual action line {line}"))
}

impl Plan {
    fn slot(&mut self, var: &str) -> &mut Model {
        self.models.entry(var.into()).or_insert_with(|| {
            self.order.push(var.into());
            Model::default()
        })
    }
    fn add(&mut self, var: &str, line: usize, inputs: Vec<Pair>, call: String) {
        self.slot(var).variants.push(Variant { line, inputs, call })
    }
    pub fn names(&self) -> Vec<String> {
        self.order.clone()
    }
    pub fn storage(&self, fields: &[Pair]) -> Result<(Vec<String>, Vec<Pair>), String> {
        let mut locals = self.locals.clone();
        let mut cells = self.cells.clone();
        for var in &self.order {
            if !fields.iter().any(|(t, key)| t == "actor" && key == var) {
                return Err("unbound visual constructor".into());
            }
            let variants = &self.models[var].variants;
            if variants.len() > 1 {
                let key = discriminator(variants[0].line);
                locals.push(format!("int {key};"));
                cells.push(("int".into(), key));
            }
            for variant in variants {
                for (kind, name) in &variant.inputs {
                    if !name.contains('[') {
                        locals.push(format!("{} {name};", storage_type(kind)))
                    }
                    cells.push((kind.clone(), name.clone()))
                }
            }
        }
        Ok((locals, cells))
    }

    pub fn replay(&self, fields: &[Pair]) -> Result<Vec<String>, String> {
        let mut result = vec![];
        for var in &self.order {
            let slot = fields
                .iter()
                .rev()
                .find(|f| &f.0 == var)
                .map(|p| &p.1)
                .ok_or("missing visual slot")?;
            let model = &self.models[var];
            if let Some(named) = &model.named {
                for (line, ctor, lookup) in &named.choices {
                    result.push(
                        PARTS["choice"]
                            .replace("$slot", slot)
                            .replace("$key", &named.key)
                            .replace("$line", &line.to_string())
                            .replace("$var", var)
                            .replace("$color", &named.color)
                            .replace("$lookup", lookup)
                            .replace("$constructor", ctor),
                    );
                }
            }
            for (i, v) in model.variants.iter().enumerate() {
                let mut test = format!("{slot}Saved[uwSlot]");
                for (kind, name) in &v.inputs {
                    if kind == "until" {
                        test.push_str(&format!(" && {name}>GameGetMissionTime()"))
                    }
                }
                if model.variants.len() > 1 {
                    test.push_str(&format!(
                        " && {}=={}",
                        discriminator(model.variants[0].line),
                        i + 1
                    ))
                }
                let host = v
                    .inputs
                    .first()
                    .filter(|p| p.0 == "visualunit")
                    .or_else(|| v.inputs.get(1).filter(|p| p.0 == "point"));
                if let Some((_, key)) = host {
                    test.push_str(&format!(" && {key}!=null"))
                }
                result.push(
                    PARTS["model"]
                        .replace("$test", &test)
                        .replace("$slot", slot)
                        .replace("$var", var)
                        .replace("$call", &v.call),
                )
            }
        }
        Ok(result)
    }
}

pub fn lower(
    actions: &str,
    declarations: &str,
    candidates: &str,
    offsets: &str,
    timed: &Timed,
) -> Result<(String, Plan), String> {
    let mut plan = Plan::default();
    let mut source = actions.to_owned();
    if candidates != "[]" || offsets != "[]" {
        let mut lines = source.lines().map(String::from).collect::<Vec<_>>();
        let names = live(actions)?;
        let shapes = factory::declarations(declarations)?;
        plan.factories(&mut lines, &names, &shapes, candidates)?;
        plan.offsets(&mut lines, &names, &shapes, offsets)?;
        for model in plan.models.values() {
            if model.variants.len() > 1 {
                let key = discriminator(model.variants[0].line);
                for (i, v) in model.variants.iter().enumerate() {
                    row(&mut lines, v.line)?.push_str(&format!("\n{key}={};", i + 1))
                }
            }
        }
        source = lines.join("\n")
    }
    if source.contains("UMSW47_CleanupOwner(") {
        source = plan.cleanup(&source)?
    }
    if timed.keys().any(|name| source.contains(name)) {
        source = plan.timed(&source, timed)?
    }
    Ok((source, plan))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constructor_arguments_evaluated_once() {
        let src="libNtve_gf_CreateModelAtPoint(label,NextPoint());\na=libNtve_gf_ActorLastCreated();\nWait(1,c_timeGame);\nUse(a);";
        let facts =
            r#"[["a",1,"libNtve_gf_CreateModelAtPoint",["label","NextPoint()"],[],"a",0,[]]]"#;
        let (body, plan) = lower(src, "actor a;", facts, "[]", &Timed::new()).unwrap();
        assert_eq!(body.matches("NextPoint()").count(), 1);
        let replay = plan.replay(&[("a".into(), "uwDataactor1".into())]).unwrap();
        assert_eq!(replay.len(), 1);
        assert!(replay[0].contains("uwModel47_1_1!=null"));
        assert!(!replay[0].contains("NextPoint()"));
    }
    #[test]
    fn timed_model_does_not_restart_expired_effect() {
        let source = "a=Make(name,ttl);\nWait(1,c_timeGame);\nUse(a);";
        let timed = Timed::from([("Make".into(), (vec!["string".into(), "fixed".into()], 1))]);
        let (_, plan) = lower(source, "actor a;", "[]", "[]", &timed).unwrap();
        let code = plan.replay(&[("a".into(), "slot".into())]).unwrap();
        assert!(code[0].contains("until>GameGetMissionTime()"));
        assert!(code[0].contains("until-GameGetMissionTime()"));
        assert!(lower(
            &source.replace("ttl", "Random()"),
            "actor a;",
            "[]",
            "[]",
            &timed
        )
        .is_err());
    }
}
