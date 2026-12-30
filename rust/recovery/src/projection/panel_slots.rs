//! Join lifetime evidence before editing the include. A panel proof is
//! valid only for the exact writers and offsets of the current syntax tree.
use super::{name, number, rows, Failure, Value};
use ums_galaxy::{
    inventory::widget_sites::{panels, Assignments, State, Syntax},
    transfer::{
        registered::panels::{
            hosts::{Inventory, Shell},
            Evidence,
        },
        Routes,
    },
    widgets::Lifetimes,
};
fn decode<T: serde_core::de::DeserializeOwned>(v: &Value) -> Result<T, Failure> {
    serde_json::from_value(v.clone())
        .map_err(|e| Failure::Query(format!("Invalid UI slot evidence: {e}")))
}
#[derive(Default)]
pub struct Slots {
    pub evidence: Evidence,
    pub inventory: Inventory,
    pub isolated: Routes,
    pub notes: Vec<String>,
}
#[derive(Default)]
pub(super) struct Lifespan {
    proof: Lifetimes,
    opaque: bool,
}
impl Lifespan {
    pub fn add(&mut self, i: usize, w: &Value) -> Result<(), Failure> {
        let late: Vec<usize> = decode(&w["late"])?;
        if w["all"] != false || i == 0 && !late.is_empty() {
            self.opaque = true;
        }
        let mut escaped: Vec<String> = decode(&w["escaped"])?;
        escaped.extend(decode::<Vec<String>>(&w["destroyed"])?);
        self.proof.add(i, decode(&w["made"])?, escaped, late);
        Ok(())
    }
    pub fn guarded(self, i: usize, source: &mut String) -> Result<Routes, Failure> {
        if self.opaque {
            return Ok(Default::default());
        }
        let (pairs, mut guards) = self.proof.resolve();
        if guards.len() != 1 || !guards.contains_key(&i) || pairs.is_empty() {
            return Ok(Default::default());
        }
        *source = ums_galaxy::widgets::guard(
            source,
            guards.remove(&i).unwrap_or_default(),
            include_str!("../../../../src/ums_scenario/galaxy/DialogTombstone.galaxy").trim(),
        )
        .map_err(Failure::InvalidPlan)?;
        Ok(pairs.into_iter().collect())
    }
}

impl Slots {
    pub(super) fn bind(
        w: &Value,
        syntax: &Syntax,
        state: &State,
        out: &mut Assignments,
        others: &[String],
        notes: Vec<String>,
    ) -> Result<Self, Failure> {
        let mut input = panels::Input {
            sites: decode(&w["panelSites"])?,
            roots: decode(&w["panelRoots"])?,
            ..Default::default()
        };
        if !input.sites.is_empty()
            && ["unknownRetirement", "opaqueRetirement", "all"]
                .iter()
                .all(|k| w[*k] == false)
        {
            for row in rows(w, "panelShells")? {
                input.shells.push((
                    name(&row[0])?,
                    name(&row[1])?,
                    name(&row[2])?,
                    name(&row[3])?,
                ));
            }
            if !input.shells.is_empty() {
                for row in rows(w, "windowEffects")? {
                    input.effects.push((
                        name(&row[0])?,
                        number(&row[1])?,
                        decode(&row[2])?,
                        decode(&row[3])?,
                        !decode::<Vec<String>>(&row[4])?.is_empty(),
                    ));
                }
                for group in rows(w, "panelRows")? {
                    input.rows.push(
                        group
                            .as_array()
                            .ok_or_else(|| Failure::Query("Missing panel row".into()))?
                            .iter()
                            .map(|r| name(&r[0]))
                            .collect::<Result<_, _>>()?,
                    );
                }
            }
        }
        let bound = input.bind(syntax, state, out, others);
        let mut inventory = Inventory::default();
        for (host, (index, cell)) in bound.shells {
            let row = &w["panelShells"][index];
            inventory.shells.insert(
                host,
                Shell {
                    panel: name(&row[0])?,
                    cell,
                    modal: name(&row[4])?,
                    before: decode(&row[5])?,
                    after: decode(&row[6])?,
                },
            );
        }
        for (host, (index, waits)) in bound.plans {
            inventory.grids.insert(
                host,
                (decode(&w["panelRows"][index])?, waits.into_iter().collect()),
            );
        }
        let evidence = Evidence {
            templates: bound.templates,
            roots: bound.roots,
            branches: out.counts.clone().into_iter().collect(),
            cells: state.cells.clone(),
            direct: state.claimed.clone(),
            borrowed: state.borrowed.clone(),
            ..Default::default()
        };
        Ok(Self {
            inventory,
            evidence,
            isolated: state.guarded.clone(),
            notes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn foreign_escape_excludes_the_child_but_keeps_its_window() {
        let mut life = Lifespan::default();
        life.add(
            0,
            &json!({"made":[],"late":[],"escaped":["record"],"destroyed":[],"all":false}),
        )
        .unwrap();
        life.add(1,&json!({"made":[["host","Dialog",""],["record.button","Control","host"]],"late":[2],"escaped":[],"destroyed":[],"all":false})).unwrap();
        let mut text = "  DialogDestroy(DialogLastCreated());".to_owned();
        let guards = life.guarded(1, &mut text).unwrap();
        assert_eq!(guards.len(), 1);
        assert_eq!(guards["host"], "host");
        assert_eq!(text.matches("DialogDestroy(").count(), 1);
        assert_eq!(text.matches("UMS.ui.retired.").count(), 1);
    }
    #[test]
    fn unknown_retirement_keeps_source_unchanged() {
        let mut life = Lifespan::default();
        life.add(1,&json!({"made":[["host","Dialog",""]],"late":[0],"escaped":[],"destroyed":[],"all":true})).unwrap();
        let mut text = "DialogDestroy(host);".to_owned();
        assert!(life.guarded(1, &mut text).unwrap().is_empty());
        assert_eq!(text, "DialogDestroy(host);");
    }
}
