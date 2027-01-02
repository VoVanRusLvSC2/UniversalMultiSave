//! Source-level ownership for the window emitters. Record constructors and
//! private countdowns have different proof requirements from scalar layouts.
use super::window_recipes::{Clocks, Templates};
use crate::transfer::Names;
use std::collections::BTreeMap;

pub type Constructors = BTreeMap<String, Vec<String>>;

fn root(path: &str) -> &str {
    path.split(['[', '.']).next().unwrap()
}

pub fn candidates(
    recipes: &Templates,
    imported: &Names,
    members: bool,
) -> (Vec<String>, Vec<String>) {
    let mut plain = vec![];
    let mut records = vec![];
    if !imported.contains("TimerWindowLastCreated") && !imported.contains("TimerWindowDestroyAll") {
        for (path, recipe) in recipes {
            if recipe.as_ref().is_some_and(|s| !s.is_empty())
                && !imported.contains(path.split('[').next().unwrap())
            {
                plain.push(path.clone());
            }
            // Only the record query can reconcile different equivalent
            // constructors on two branches. Keep these even for None recipes.
            if members
                && (path.contains('.') || path.ends_with("[]"))
                && !imported.contains(root(path))
            {
                records.push(path.clone());
            }
        }
    }
    (plain, records)
}

pub fn record_owners(rows: Vec<(String, String, String)>, imported: &Names) -> (Clocks, Clocks) {
    let mut records = Clocks::new();
    let mut owners = Clocks::new();
    for (family, timer, recipe) in rows {
        if !imported.contains(root(&timer)) {
            records.insert(family.clone(), recipe);
            owners.insert(family, timer);
        }
    }
    (records, owners)
}

pub fn direct(mut private: Constructors, imports: &Names) -> Result<(Constructors, Names), String> {
    let mut timers = Names::new();
    private.retain(|name, _| !imports.contains(name));
    for args in private.values() {
        let clock = args
            .first()
            .filter(|clock| !clock.is_empty())
            .ok_or("Missing private window timer")?;
        if !imports.contains(clock) {
            timers.insert(clock.clone());
        }
    }
    private.retain(|_, args| timers.contains(&args[0]));
    Ok((private, timers))
}

pub fn checked(private: &Constructors, retired: &Constructors) -> Result<(Names, Clocks), String> {
    let mut candidates = std::collections::HashSet::new();
    for args in retired.values() {
        candidates.insert(args.first().ok_or("Missing retired countdown timer")?);
    }
    let mut checked = Clocks::new();
    for (name, args) in private {
        let clock = args.first().ok_or("Missing private window timer")?;
        if candidates.contains(clock) {
            checked.insert(name.clone(), clock.clone());
        }
    }
    Ok((checked.values().cloned().collect(), checked))
}

/// Layout evidence alone cannot bind a record clock. Resolve both kinds
/// against the final startup set after excluding retired subscriptions.
pub fn bind(
    origins: &Clocks,
    templates: &Templates,
    started: &Names,
    records: &Names,
) -> Result<(Clocks, Clocks), String> {
    let (mut clocks, layouts) = super::window_recipes::startup(origins, templates, started)?;
    bind_records(&mut clocks, origins, records, started)?;
    Ok((clocks, layouts))
}

pub fn bind_records(
    clocks: &mut Clocks,
    origins: &Clocks,
    records: &Names,
    started: &Names,
) -> Result<(), String> {
    for name in records {
        let origin = origins
            .get(name)
            .ok_or("Missing clock for timer window record")?;
        if started.contains(origin) {
            clocks.insert(name.replace("[]", "[i0]"), origin.clone());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_members_need_a_record_witness_and_a_started_clock() {
        let recipes = Templates::from([("teams[].window".into(), None)]);
        let names = Names::new();
        let (plain, records) = candidates(&recipes, &names, true);
        assert!(plain.is_empty());
        assert_eq!(records, ["teams[].window"]);
        let (records, origins) = record_owners(
            vec![
                (
                    "teams[].window".into(),
                    "teams[i0].clock".into(),
                    "create".into(),
                ),
                (
                    "unproven.window".into(),
                    "import.clock".into(),
                    "create".into(),
                ),
            ],
            &Names::from(["import".into()]),
        );
        assert_eq!(records.len(), 1);
        let mut clocks = Clocks::new();
        let families = records.into_keys().collect();
        bind_records(&mut clocks, &origins, &families, &names).unwrap();
        assert!(clocks.is_empty());
        bind_records(
            &mut clocks,
            &origins,
            &families,
            &Names::from(["teams[i0].clock".into()]),
        )
        .unwrap();
        assert_eq!(clocks["teams[i0].window"], "teams[i0].clock");
    }
    #[test]
    fn never_retire_foreign_or_referenced_clocks() {
        let private = Constructors::from([
            ("one".into(), vec!["a".into()]),
            ("two".into(), vec!["b".into()]),
            ("lib".into(), vec!["other".into()]),
            ("shadow".into(), vec!["remote".into()]),
        ]);
        let retired = Constructors::from([
            ("one".into(), vec!["a".into()]),
            ("lib".into(), vec!["other".into()]),
        ]);
        let (direct, timers) =
            direct(private, &Names::from(["lib".into(), "remote".into()])).unwrap();
        assert_eq!(timers, Names::from(["a".into(), "b".into()]));
        let (retired, checked) = checked(&direct, &retired).unwrap();
        assert_eq!(retired, Names::from(["a".into()]));
        assert_eq!(checked, Clocks::from([("one".into(), "a".into())]));
    }
}
