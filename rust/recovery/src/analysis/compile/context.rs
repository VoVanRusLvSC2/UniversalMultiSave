//! Immutable per-source facts. Most workers do not need a full file tree.
//! Build each optional projection on demand and retain only the small index.
use super::{Analysis, Failure, Names};
use crate::{parse::decode, query::Session};
use std::collections::HashMap;
use std::sync::OnceLock;
use ums_galaxy::frames::{barriers::Constants, handoff::Scope};

#[derive(Default)]
pub(super) struct Facts {
    pub scope: Scope,
    pub constants: Constants,
    pub callbacks: Names,
    pub calls: HashMap<String, usize>,
}

pub struct Source {
    pub code: String,
    pub(super) validator: super::invocation::Validator,
    facts: OnceLock<Facts>,
    widths: OnceLock<HashMap<String, usize>>,
}

fn invalid() -> Failure {
    Failure::Query("Incomplete frame source index".into())
}

impl Source {
    pub fn new(code: String) -> Self {
        Self {
            code,
            validator: Default::default(),
            facts: OnceLock::new(),
            widths: OnceLock::new(),
        }
    }

    pub(super) fn facts(&self, ast: &Analysis<'_>) -> Result<&Facts, Failure> {
        if let Some(value) = self.facts.get() {
            return Ok(value);
        }
        let mut result = Facts::default();
        if self.code.is_empty() {
            return Ok(self.facts.get_or_init(|| result));
        }
        let mut syntax = Session::new(
            ast.frontend.bundle("project").map_err(Failure::Query)?,
            false,
        );
        let tree = decode(&syntax.tree(ast.cache, ast.policy, self.code.clone())?)?;
        let rows = |key: &str| tree[key].as_array().ok_or_else(invalid);
        let scope = &mut result.scope;
        scope.invalid = !rows("errors")?.is_empty();
        for row in rows("functions")? {
            scope
                .functions
                .insert(row[2].as_str().ok_or_else(invalid)?.into());
        }
        if scope.invalid {
            return Ok(self.facts.get_or_init(|| result));
        }
        for row in rows("calls")? {
            let name = row[3].as_str().ok_or_else(invalid)?;
            *result.calls.entry(name.into()).or_default() += 1;
            scope.calls.insert(name.into());
        }
        for row in tree["state"]["globals"].as_array().ok_or_else(invalid)? {
            let name = row[0].as_str().ok_or_else(invalid)?;
            let dims = if row[1] == "int" {
                Some(serde_json::from_value(row[2].clone()).map_err(|_| invalid())?)
            } else {
                None
            };
            if row[1] == "trigger" && row[2].as_array().is_some_and(Vec::is_empty) {
                result.callbacks.insert(name.into());
            }
            if scope.globals.insert(name.into(), dims).is_some() {
                scope.invalid = true;
            }
        }
        let events = decode(ast.frontend.events())?;
        for (name, kind) in events["constants"].as_object().ok_or_else(invalid)? {
            if kind == "int" {
                scope.constants.insert(name.clone());
            }
        }
        for row in rows("intConstants")? {
            if let (Some(name), Some(number)) = (row[0].as_str(), row[1].as_str()) {
                if number.len() <= 18 && number.bytes().all(|c| c.is_ascii_digit()) {
                    if let Ok(value) = number.parse() {
                        result.constants.insert(name.into(), value);
                    }
                }
            }
        }
        Ok(self.facts.get_or_init(|| result))
    }

    pub(super) fn widths(
        &self,
        ast: &mut Analysis<'_>,
    ) -> Result<&HashMap<String, usize>, Failure> {
        if let Some(value) = self.widths.get() {
            return Ok(value);
        }
        let mut widths = HashMap::new();
        let fields = ast
            .declarations(&self.code, vec![], false, true)?
            .ok_or_else(invalid)?;
        for (path, kind, dims) in fields {
            if kind == "timer" && dims.len() == 1 {
                widths.insert(path, dims[0].1.parse().map_err(|_| invalid())?);
            }
        }
        Ok(self.widths.get_or_init(|| widths))
    }
}
