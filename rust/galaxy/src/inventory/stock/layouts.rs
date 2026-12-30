//! Stock controls can be stored in integer arrays or nested GUI records.
//! Keep the indexed path identical in the owner and live position passes.
use super::Rule;
use crate::transfer::Names;

pub type Recipes = Vec<(String, Vec<Rule>)>;
pub type Startup = (String, String, usize, String, String, bool);

pub fn paths(recipes: &Recipes) -> Result<Vec<String>, String> {
    recipes
        .iter()
        .map(|(name, rules)| {
            let rank = rules
                .first()
                .ok_or_else(|| format!("Empty stock recipe for {name}"))?
                .0
                .len();
            if rules.iter().any(|r| r.0.len() != rank) {
                return Err(format!("Inconsistent stock dimensions for {name}"));
            }
            let suffix = (0..rank).map(|i| format!("[i{i}]")).collect::<String>();
            Ok(format!("{name}{suffix}"))
        })
        .collect()
}

pub fn resolve(
    recipes: &Recipes,
    positioned: Names,
    startup: Vec<Startup>,
) -> Result<(Vec<String>, Names), String> {
    let paths = paths(recipes)?;
    let mut fixed = Names::new();
    let mut moved = positioned.clone();
    for (name, _, writes, _, _, sized) in startup {
        if writes > 0 {
            moved.insert(name.clone());
        }
        if !sized {
            fixed.insert(name);
        }
    }
    let mut live = Names::new();
    for ((name, rules), path) in recipes.iter().zip(&paths) {
        let button = fixed.contains(name)
            && positioned.contains(name)
            && matches!(rules.as_slice(),[(axes,kind,_)] if axes.is_empty() && kind=="c_triggerControlTypeButton");
        let panel =
            moved.contains(name) && rules.iter().all(|r| r.1 == "c_triggerControlTypePanel");
        if button || panel {
            live.insert(path.clone());
        }
    }
    Ok((paths, live))
}

/// Shared definitions required by a stock UI projection, in dependency order.
/// Slot-specific routines are emitted separately because they contain bank keys.
pub fn runtime(notes: &[String]) -> Vec<&'static str> {
    let mut surface = false;
    let mut positions = false;
    let mut anchors = false;
    let mut external = false;
    let mut passive = false;
    let mut transparent = false;
    for line in notes {
        let mut columns = line.split('\t');
        match columns.next() {
            Some("LayoutSlots50" | "StartupPosition48") => positions = true,
            Some("ExternalLayout49") => external = true,
            Some("PassiveLayout49") => passive = true,
            Some("TransparentLayout49") => transparent = true,
            Some("StockPart50") => anchors = true,
            Some("PanelSurface50") => {
                surface = true;
                positions |= columns.nth(3) == Some("-1");
            }
            _ => {}
        }
    }
    [
        (external, galaxy!("ExternalLayout49")),
        (passive, galaxy!("PassiveLayout49")),
        (transparent, galaxy!("TransparentLayout49")),
        (positions, galaxy!("StockPosition")),
        (positions || surface, galaxy!("StartupPosition48")),
        (surface || anchors, galaxy!("GraphControl49")),
        (anchors, galaxy!("StockPart50")),
        (surface, galaxy!("PanelSurface50")),
    ]
    .into_iter()
    .filter_map(|(required, body)| required.then_some(body))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeded_surfaces_share_one_geometry_module_with_array_children() {
        let seeded = "PanelSurface50\tControl\tpanel\tpath\t-1\tsetup".to_owned();
        let inherited = seeded.replace("-1", "1");
        assert!(!runtime(&[inherited]).contains(&galaxy!("StockPosition")));
        let modules = runtime(&[seeded.clone(), seeded, "StockPart50\tControl\ticon".into()]);
        assert!(modules.contains(&galaxy!("StockPosition")));
        assert_eq!(
            modules
                .iter()
                .filter(|s| **s == galaxy!("GraphControl49"))
                .count(),
            1
        );
    }

    #[test]
    fn members_keep_all_indices_and_only_moved_panels_or_fixed_buttons_get_positions() {
        let panel = (
            vec!["0".into(), "1".into()],
            "c_triggerControlTypePanel".into(),
            "a".into(),
        );
        let button = (vec![], "c_triggerControlTypeButton".into(), "b".into());
        let recipes = vec![
            ("record.panel".into(), vec![panel.clone()]),
            ("fixed".into(), vec![button.clone()]),
            ("sized".into(), vec![button.clone()]),
        ];
        let startup = |n: &str, sized| {
            (
                n.into(),
                String::new(),
                1,
                String::new(),
                String::new(),
                sized,
            )
        };
        let (keys, live) = resolve(
            &recipes,
            Names::from(["fixed".into(), "sized".into()]),
            vec![
                startup("record.panel", true),
                startup("fixed", false),
                startup("sized", true),
            ],
        )
        .unwrap();
        assert_eq!(keys, ["record.panel[i0][i1]", "fixed", "sized"]);
        assert_eq!(
            live,
            Names::from(["record.panel[i0][i1]".into(), "fixed".into()])
        );
        assert!(paths(&vec![("mixed".into(), vec![panel, button])]).is_err());
    }
}
