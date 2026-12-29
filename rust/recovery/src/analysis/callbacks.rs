//! Preparation of an editable callback is atomic. The caller only publishes
//! its source edits after every registration has a compiled worker.
use super::Analysis;
use crate::Failure;
use ums_galaxy::{
    effects::Effects,
    frames::{
        barriers::Constants,
        registrations::{
            local::{Edits, Local},
            Index, Names,
        },
    },
};

pub struct Callbacks {
    pub targets: Vec<Local>,
    pub constants: Constants,
    pub helpers: Names,
}

impl Callbacks {
    pub fn prepare(
        &self,
        ast: &mut Analysis<'_>,
        effects: &Effects,
        registry: &Index,
        id: usize,
        first: usize,
    ) -> Result<Edits, Failure> {
        let f = self
            .targets
            .get(id)
            .ok_or_else(|| Failure::InvalidPlan("unknown local callback".into()))?;
        f.verify(registry, first).map_err(Failure::InvalidPlan)?;
        let (split, entry) = match f.separate(&self.constants).map_err(Failure::InvalidPlan)? {
            Some(parts) => (parts, None),
            None => {
                let (kind, args, body) = &f.definition;
                let (actions, p) = ast.guarded_entry(kind, args, body)?;
                let checks = format!("{}\n{}", p.1, p.2);
                ((p.4.clone(), actions, checks), Some(p))
            }
        };
        f.edits(effects, &self.helpers, first, split, entry)
            .map_err(Failure::InvalidPlan)
    }
}
