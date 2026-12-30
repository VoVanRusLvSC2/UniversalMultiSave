//! Timer windows must have a proven creation site and an unambiguous owner.
//! Query disconnected actions only after removing live and private windows.
use super::{input, literal, objects::Objects, Analysis, Failure, Scalar};
use serde_json::{from_value, json};
use std::collections::BTreeMap;
use ums_galaxy::transfer::{
    window_owners::{self, Constructors},
    window_recipes::{self, Clocks, Templates},
    Names,
};

pub type Idle = BTreeMap<String, (String, String)>;
#[derive(Default)]
pub struct Windows {
    pub recipes: Templates,
    pub origins: Clocks,
    pub records: Clocks,
    pub direct: Constructors,
    pub timers: Names,
    pub retired: Names,
    pub checked: Clocks,
    pub idle: Idle,
}

fn invalid(e: serde_json::Error) -> Failure {
    Failure::Query(format!("Invalid timer window analysis: {e}"))
}
fn names(items: &Names) -> Scalar {
    let mut keys = items.iter().collect::<Vec<_>>();
    keys.sort();
    Scalar::Text(literal(&json!(keys)))
}
impl Windows {
    pub fn bind(&self, started: &Names) -> Result<(Clocks, Clocks), Failure> {
        window_owners::bind(
            &self.origins,
            &self.recipes,
            started,
            &self.records.keys().cloned().collect(),
        )
        .map_err(Failure::InvalidPlan)
    }
}
impl Analysis<'_> {
    pub fn window_templates(&mut self, source: &str) -> Result<Templates, Failure> {
        if !source.contains("TimerWindowCreate") {
            return Ok(Templates::new());
        }
        let rows = self.result(
            "umsWindowOrigins",
            &[
                Scalar::Text(input(source.into())),
                Scalar::Text(literal(&json!(window_recipes::PRESENTATION))),
            ],
        )?;
        if rows.is_null() {
            return Ok(Templates::new());
        }
        window_recipes::merge(from_value(rows).map_err(invalid)?).map_err(Failure::InvalidPlan)
    }

    pub fn window_origins(
        &mut self,
        source: &str,
        templates: &Templates,
        imports: &Names,
        members: bool,
    ) -> Result<(Clocks, Clocks), Failure> {
        let (plain, records) = window_owners::candidates(templates, imports, members);
        if plain.is_empty() && records.is_empty() {
            return Ok(Default::default());
        }
        let mut args = [
            Scalar::Text(input(source.into())),
            Scalar::Text(literal(&json!(plain))),
            names(imports),
        ];
        let rows: Vec<(String, String)> =
            from_value(self.result("umsOwnedWindows", &args)?).map_err(invalid)?;
        let mut origins: Clocks = rows.into_iter().collect();
        if records.is_empty() {
            return Ok((origins, Clocks::new()));
        }
        args[1] = Scalar::Text(literal(&json!(records)));
        let rows = from_value(self.result("umsRecordWindows", &args)?).map_err(invalid)?;
        let (recipes, owners) = window_owners::record_owners(rows, imports);
        origins.extend(owners);
        Ok((origins, recipes))
    }
    pub fn idle_windows(
        &mut self,
        source: &str,
        fields: &Names,
        excluded: &Names,
    ) -> Result<Idle, Failure> {
        if fields.is_empty()
            || excluded.contains("TimerWindowLastCreated")
            || excluded.contains("TriggerCreate")
        {
            return Ok(Idle::new());
        }
        let rows: Vec<(String, String, String)> = from_value(self.result(
            "umsUnusedTimerWindows",
            &[
                Scalar::Text(input(source.into())),
                names(fields),
                names(excluded),
            ],
        )?)
        .map_err(invalid)?;
        Ok(rows
            .into_iter()
            .map(|(field, owner, size)| (field, (owner, size)))
            .collect())
    }
    fn countdowns(&mut self, source: &str, retire: bool) -> Result<Constructors, Failure> {
        let rows: Vec<(String, Vec<String>)> =
            from_value(self.objects(source.into(), Objects::PrivateCountdown(retire))?)
                .map_err(invalid)?;
        Ok(rows.into_iter().collect())
    }
    pub fn timer_windows(
        &mut self,
        source: &str,
        imports: &Names,
        actions: &Names,
    ) -> Result<Windows, Failure> {
        if !source.contains("TimerWindowCreate") {
            return Ok(Windows::default());
        }
        let mut recipes = self.window_templates(source)?;
        let (origins, records) = self.window_origins(source, &recipes, imports, true)?;
        for (field, body) in &records {
            recipes.insert(field.clone(), Some(body.clone()));
        }
        let (direct, timers) = window_owners::direct(self.countdowns(source, false)?, imports)
            .map_err(Failure::InvalidPlan)?;
        let retired = if timers.is_empty() {
            Constructors::new()
        } else {
            self.countdowns(source, true)?
        };
        let (retired, checked) =
            window_owners::checked(&direct, &retired).map_err(Failure::InvalidPlan)?;
        let candidates = recipes
            .keys()
            .filter(|name| !origins.contains_key(*name) && !direct.contains_key(*name))
            .cloned()
            .collect();
        let idle = self.idle_windows(source, &candidates, &(imports | actions))?;
        Ok(Windows {
            recipes,
            origins,
            records,
            direct,
            timers,
            retired,
            checked,
            idle,
        })
    }
}
