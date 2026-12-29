//! Bind map and library callbacks by declaration identity. Their spans are
//! measured before any worker edit, so nested braces never truncate a body.
use super::recursive::HelpersIndex;
use crate::{
    calls::Syntax,
    effects::{Effects, Range},
    Kind,
};
use std::collections::{HashMap, HashSet};

pub type Handler = (String, Range, usize, usize, bool, bool, bool);
pub type Inventory = (Vec<Handler>, Vec<(String, usize)>);

pub(crate) fn globals<'a>(syntax: &Syntax<'a>) -> Vec<&'a str> {
    let mut names = vec![];
    let ts = &syntax.items;
    let mut i = 0;
    while i + 2 < ts.len() {
        if ts[i].text == "{" {
            i = syntax.closes[i] + 1;
            continue;
        }
        if ts[i].text == "trigger" && ts[i + 1].kind == Kind::Name && ts[i + 2].text == ";" {
            names.push(ts[i + 1].text);
        }
        i += 1;
    }
    names
}

pub fn names(code: &str) -> Result<Vec<String>, String> {
    Ok(map_names(&Syntax::parse(code)?))
}

pub fn map_names(syntax: &Syntax<'_>) -> Vec<String> {
    globals(syntax)
        .into_iter()
        .filter(|n| n.starts_with("gt_"))
        .map(str::to_owned)
        .collect()
}

/// Match the editor signature exactly. A permutation is safe only when
/// identifiers prove the same bijection as the global handle declarations.
pub fn handlers(
    effects: &Effects,
    code: &str,
    names: &[String],
    identifiers: HashSet<String>,
    helpers: &HelpersIndex,
) -> Result<Inventory, String> {
    let syntax = Syntax::parse(code)?;
    let ts = &syntax.items;
    let declared: HashSet<_> = globals(&syntax).into_iter().collect();
    let defs = helpers.definitions(false);
    let mut map = vec![];
    let mut libraries = vec![];
    for f in effects.fragments(&syntax)? {
        let Some(name) = f.name.strip_suffix("_Func") else {
            continue;
        };
        if f.kind != "bool" {
            continue;
        }
        let nested = f.calls.iter().filter(|(n, _)| defs.contains_key(n));
        if name.starts_with("lib") && name.contains("_gt_") && !name.starts_with("libA55E0401_") {
            let n = f.waits.len() + nested.map(|site| &site.0).collect::<HashSet<_>>().len();
            if n > 0 {
                if !declared.contains(name) {
                    return Err(format!("No observable library trigger handle for {name}"));
                }
                libraries.push((name.into(), n));
            }
            continue;
        }
        if !name.starts_with("gt_") {
            continue;
        }
        let signature = &ts[ts.partition_point(|t| t.start < f.arguments.0)
            ..ts.partition_point(|t| t.start < f.arguments.1)];
        if !signature
            .iter()
            .map(|t| t.text)
            .eq(["bool", "testConds", ",", "bool", "runActions"])
        {
            continue;
        }
        let count = f.calls.iter().filter(|(n, _)| n == "Wait").count();
        let cinema = f
            .calls
            .iter()
            .filter(|(n, _)| matches!(n.as_str(), "UMS_FilmCampaign" | "WaitForCutsceneToEnd"))
            .count();
        let load = f.calls.iter().any(|(n, _)| n == "libA55E0401_gf_LoadUMS");
        map.push((
            name.to_owned(),
            f.body,
            count,
            cinema,
            nested.count() > 0,
            !f.waits.is_empty(),
            load,
        ));
    }
    if !map.iter().map(|m| &m.0).eq(names) {
        let error = "Expected editor-generated trigger functions in declaration order.";
        if map.len() != names.len()
            || identifiers.len() != names.len()
            || !names.iter().all(|n| identifiers.contains(n))
        {
            return Err(error.into());
        }
        let mut by_name: HashMap<_, _> = map.into_iter().map(|m| (m.0.clone(), m)).collect();
        map = names
            .iter()
            .map(|n| by_name.remove(n).ok_or(error))
            .collect::<Result<_, _>>()?;
    }
    Ok((map, libraries))
}

pub fn nested_call(code: &str, helpers: &HelpersIndex) -> Result<bool, String> {
    let syntax = Syntax::parse(code)?;
    let defs = helpers.definitions(false);
    let found = syntax.calls("").any(|c| defs.contains_key(c.name));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inline::{Helpers, Names};
    use crate::source::ScalarText;
    #[test]
    fn only_a_proven_permutation_preserves_owners() {
        let src = r#"trigger gt_A;
trigger gt_B;
// trigger gt_Fake;
bool gt_B_Func(bool testConds,bool runActions){
    trigger gt_Local;
    string s="} Wait(1,c_timeGame);";
    return true;
}
bool gt_A_Func(bool testConds, bool runActions){
 if(runActions){
 Wait(3,c_timeGame);
}
 After();return true;
}"#;
        let names = names(src).unwrap();
        assert_eq!(names, ["gt_A", "gt_B"]);
        let helpers = HelpersIndex::new(Helpers::new(), Names::new(), Helpers::new());
        let effects = Effects::catalog();
        assert!(handlers(&effects, src, &names, HashSet::new(), &helpers).is_err());
        let (map, libs) = handlers(
            &effects,
            src,
            &names,
            names.iter().cloned().collect(),
            &helpers,
        )
        .unwrap();
        assert!(libs.is_empty());
        assert_eq!((map[0].2, map[1].2), (1, 0));
        let (a, b) = map[0].1;
        assert!(ScalarText::new(src).slice(a, b).contains("After()"));
    }
    #[test]
    fn library_counts_direct_and_distinct_indirect_waits() {
        let src="trigger libA_gt_Test; bool libA_gt_Test_Func(){ Wait(2,c_timeGame); Job(); Job();return true;}";
        let helpers = HelpersIndex::new(
            Helpers::from([("Job".into(), ("void".into(), "".into(), "".into()))]),
            Names::new(),
            Helpers::new(),
        );
        let (_, libraries) =
            handlers(&Effects::catalog(), src, &[], HashSet::new(), &helpers).unwrap();
        assert_eq!(libraries, vec![("libA_gt_Test".into(), 2)]);
    }
}
