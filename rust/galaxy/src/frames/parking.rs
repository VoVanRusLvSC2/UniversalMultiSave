//! Independently cross-check emitted wait sites against the dispatch table.
//! A syntactically valid local (e.g. a cinematic audience) can otherwise
//! replace the trigger operand without any change in the number of frames.
use crate::{calls::Syntax, Kind, Token};
use std::collections::{BTreeMap, BTreeSet};

pub fn verify(source: &str) -> Result<usize, String> {
    Ok(inventory(source)?.sites)
}

#[derive(Default, Debug, Eq, PartialEq)]
pub struct Inventory {
    pub sites: usize,
    /// Compare complete token sequences, preserving both the ID table
    /// and the inverse mapping even when every wait count still matches.
    pub region_codecs: BTreeMap<String, Vec<String>>,
    pub owners: BTreeMap<u32, (String, usize)>,
}

/// Compare dispatch targets as well as counts. Generated library and startup
/// entry names must remain distinct even though both park via uwMap[owner].
pub fn inventory(source: &str) -> Result<Inventory, String> {
    if !source.contains("UMSW_Park") && !source.contains("uwLimit") {
        return Ok(Inventory::default());
    }
    let syntax = Syntax::parse(source)?;
    let ts = &syntax.items;
    let mut region_codecs = BTreeMap::new();
    let mut bindings = BTreeMap::new();
    let mut targets = BTreeMap::new();
    let mut limits = BTreeMap::new();
    let mut runs = BTreeMap::new();
    let words = |slice: &[Token<'_>]| slice.iter().map(|t| t.text).collect::<String>();
    for (i, w) in ts.windows(6).enumerate() {
        if matches!(
            (w[0].text, w[1].text),
            ("region", "UMSW_RegionValue" | "UMSW_LoadRegion")
                | ("int", "UMSW_RegionKey" | "UMSW_FindPlaced")
                | ("bool", "UMSW_ValidRegion" | "UMSW_ValidRegionRecord")
        ) && w[2].text == "("
        {
            let open = syntax.closes[i + 2] + 1;
            if ts.get(open).is_some_and(|t| t.text == "{") {
                let body = ts[i..=syntax.closes[open]]
                    .iter()
                    .map(|t| t.text.to_owned())
                    .collect();
                if region_codecs.insert(w[1].text.to_owned(), body).is_some() {
                    return Err(format!("Duplicate wait region function {}", w[1].text));
                }
            }
        }
        if w[0].text == "bool"
            && w[2].text == "("
            && ts
                .get(syntax.closes[i + 2] + 1)
                .is_some_and(|t| t.text == "{")
        {
            if let Some(owner) = w[1]
                .text
                .strip_prefix("UMSW_Run")
                .and_then(|n| n.parse::<u32>().ok())
            {
                let open = syntax.closes[i + 2] + 1;
                if runs.insert(owner, open..syntax.closes[open]).is_some() {
                    return Err(format!("duplicate wait worker {owner}"));
                }
            }
            continue;
        }
        if !matches!(w[0].text, "uwMap" | "uwLimit")
            || w[1].text != "["
            || w[3].text != "]"
            || w[4].text != "="
        {
            continue;
        }
        let Ok(owner) = w[2].text.parse::<u32>() else {
            continue;
        };
        let end = ts[i + 5..]
            .iter()
            .position(|t| t.text == ";")
            .ok_or("unfinished wait binding")?
            + i
            + 5;
        let value = words(&ts[i + 5..end]);
        if w[0].text == "uwLimit" {
            let count = value
                .parse::<usize>()
                .map_err(|_| format!("invalid wait limit {owner}"))?;
            if limits.insert(owner, count).is_some_and(|old| old != count) {
                return Err(format!("conflicting wait limit {owner}"));
            }
        } else {
            let target = if value == format!("TriggerCreate(\"UMSW_Entry{owner}\")")
                || value == format!("TriggerCreate(\"UMSW_LibraryEntry{owner}\")")
            {
                format!("uwMap[{owner}]")
            } else if w[5].kind == Kind::Name && end == i + 6 {
                value.clone()
            } else {
                return Err(format!("unexpected wait binding {owner}: {value}"));
            };
            if bindings.get(&owner).is_some_and(|old| old != &target) {
                return Err(format!("conflicting wait binding {owner}"));
            }
            if targets
                .insert(owner, value.clone())
                .is_some_and(|prev| prev != value)
            {
                return Err(format!("conflicting wait entry {owner}"));
            }
            bindings.insert(owner, target);
        }
    }
    let mut seen = BTreeSet::new();
    for site in syntax.calls("UMSW_Park").filter(|c| c.name == "UMSW_Park") {
        let i = site.index;
        if i > 0 && ts[i - 1].text == "int" {
            continue;
        }
        let error = || format!("invalid wait site at line {}", site.line);
        if site.spans.len() != 4
            || ts[i + 3].text != ","
            || ts[i + 5].text != ","
            || ts[i + 6].text != "uwDelay"
            || ts[i + 7].text != ","
        {
            return Err(error());
        }
        let owner = ts[i + 2].text.parse::<u32>().map_err(|_| error())?;
        let step = ts[i + 4].text.parse::<usize>().map_err(|_| error())?;
        if !runs.get(&owner).is_some_and(|range| range.contains(&i))
            || step == 0
            || step > limits.get(&owner).copied().unwrap_or(0)
            || !seen.insert((owner, step))
        {
            return Err(format!("{}: owner {owner}, step {step}", error()));
        }
        let expected = bindings
            .get(&owner)
            .ok_or_else(|| format!("missing wait binding {owner}"))?;
        let value = words(&ts[i + 8..site.after - 1]);
        if &value != expected
            && !(value == "TriggerGetCurrent()" && expected == &format!("uwMap[{owner}]"))
        {
            return Err(format!(
                "{}: owner {owner}, step {step}, expected {expected}, got {value}",
                error()
            ));
        }
    }
    for (&owner, &limit) in &limits {
        let actual = seen.range((owner, 0)..=(owner, usize::MAX)).count();
        if actual != limit || !runs.contains_key(&owner) || !bindings.contains_key(&owner) {
            return Err(format!(
                "incomplete wait worker {owner}: {actual} of {limit} sites"
            ));
        }
    }
    if runs.keys().ne(limits.keys()) {
        return Err("unregistered wait worker".into());
    }
    let owners = limits
        .into_iter()
        .map(|(key, count)| {
            (
                key,
                (targets.remove(&key).expect("binding verified"), count),
            )
        })
        .collect();
    Ok(Inventory {
        region_codecs,
        sites: seen.len(),
        owners,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn region_ordinals_are_part_of_wait_identity() {
        let codec =
            "region UMSW_RegionValue(int key){ if (key==42) {return gv_zone;} return null; }";
        let scan = |s: &str| inventory(&format!("{SRC}\n{s}"));
        let original = scan(codec).unwrap();
        assert_eq!(
            original,
            scan(&codec.replace("return gv_zone", "return /* check */ gv_zone")).unwrap()
        );
        assert_ne!(original, scan(&codec.replace("42", "43")).unwrap());
        assert_ne!(
            original,
            scan(&codec.replace("gv_zone", "gv_other")).unwrap()
        );
        assert!(scan(&codec.repeat(2)).is_err());
    }
    const SRC: &str = r#"void Init(){uwMap[4]=gt_Callback;uwLimit[4]=2;}
        bool UMSW_Run4(){
            Print("UMSW_Park(4,1,uwDelay,bad);");
            UMSW_Park(4,1,uwDelay,gt_Callback);
            UMSW_Park(4,2,uwDelay,gt_Callback);
            return true;
        }"#;
    #[test]
    fn rejects_a_wrong_handler_even_if_the_pc_is_correct() {
        assert_eq!(verify(SRC).unwrap(), 2);
        let other = SRC.replace("gt_Callback", "gt_Other");
        assert_eq!(verify(&other).unwrap(), 2);
        assert_ne!(inventory(&other).unwrap(), inventory(SRC).unwrap());
        for bad in ["audience", "gt_Another", "TriggerGetCurrent()", "uwMap[3]"] {
            assert!(
                verify(&SRC.replace("uwDelay,gt_Callback", &format!("uwDelay,{bad}"))).is_err()
            );
        }
        assert!(verify(&SRC.replace("4,2,", "4,1,")).is_err());
        assert!(verify(&SRC.replace("uwLimit[4]=2", "uwLimit[4]=3")).is_err());
    }
    #[test]
    fn current_trigger_is_valid_for_a_generated_registration() {
        let input = SRC
            .replace("=gt_Callback;", r#"=TriggerCreate("UMSW_Entry4");"#)
            .replace("uwDelay,gt_Callback", "uwDelay,TriggerGetCurrent()");
        assert_eq!(verify(&input).unwrap(), 2);
        let library = input.replace("UMSW_Entry4", "UMSW_LibraryEntry4");
        assert_ne!(inventory(&input).unwrap(), inventory(&library).unwrap());
        assert!(verify(
            &(input.clone() + r#"void Rebind(){uwMap[4]=TriggerCreate("UMSW_LibraryEntry4");}"#)
        )
        .is_err());
        assert!(verify(&input.replace("UMSW_Entry4", "UMSW_Entry3")).is_err());
    }
}
