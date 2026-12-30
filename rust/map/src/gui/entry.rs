//! One paired input for Galaxy and editable triggers. Installation is only
//! requested for private build staging. Direct CLI compilation is read-only.
use super::{stage, startup};
use crate::{map_info, xml};
use std::{collections::BTreeSet, fs, path::Path};
use ums_galaxy::effects::Effects;
use ums_recovery::{analysis::Analysis, Failure};

pub struct Entry {
    pub document: String,
    pub source: String,
    pub trigger: usize,
    pub action: usize,
    pub id: String,
    pub review: String,
    pub slots: Vec<u8>,
}

fn invalid(e: std::io::Error) -> Failure {
    Failure::InvalidPlan(e.to_string())
}

pub fn players(folder: &Path, overrides: Option<&[i32]>) -> Result<Vec<u8>, String> {
    if let Some(list) = overrides {
        if list.is_empty() || list.iter().any(|n| !(1..=15).contains(n)) {
            return Err("Specify human slots from 1 to 15.".into());
        }
        let unique: BTreeSet<_> = list.iter().map(|n| *n as u8).collect();
        return Ok(unique.into_iter().collect());
    }
    let path = folder.join("MapInfo");
    if !path.is_file() {
        return Err("Missing MapInfo. Specify human slots with --players 1,2.".into());
    }
    map_info::human_slots(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| format!("{e} Confirm the human slots with --players 1,2."))
}

pub fn prepare(
    ast: &Analysis<'_>,
    effects: &Effects,
    folder: &Path,
    install: Option<(&str, &str)>,
    overrides: Option<&[i32]>,
) -> Result<Entry, Failure> {
    let slots = players(folder, overrides).map_err(Failure::InvalidPlan)?;
    let path = folder.join("MapScript.galaxy");
    let (xml, source) = match install {
        Some((id, title)) => stage::compose(ast, effects, folder, id, title)?,
        None => (
            xml::read(&folder.join("Triggers")).map_err(invalid)?,
            xml::read(&path).map_err(invalid)?,
        ),
    };
    let plan = startup::prepare(&xml, &source, &slots).map_err(Failure::InvalidPlan)?;
    let document = plan.changes.apply(&xml).map_err(Failure::InvalidPlan)?;
    // Later include resolution reads Galaxy from the staging directory.
    if install.is_some() {
        xml::write(&path, &source).map_err(invalid)?;
    }
    Ok(Entry {
        document,
        source,
        trigger: plan.trigger,
        action: plan.installed_action,
        id: plan.map_id,
        review: plan.review,
        slots,
    })
}
