//! Match the editor's external TriggerLibs header to direct InitLibs calls.
//! If those inventories disagree no positional association is safe.
use crate::{calls::Syntax, Kind};
use std::collections::HashSet;

pub fn campaign(
    code: &str,
    local: &HashSet<String>,
    used: &HashSet<String>,
) -> Result<Vec<(String, String)>, String> {
    // Preserve InitLibs order for XML includes and worker initialization.
    let mut result = Vec::new();
    if used.is_empty() || !code.contains("InitLibs") || !code.contains("TriggerLibs/") {
        return Ok(result);
    }
    let tree = Syntax::parse(code)?;
    let ts = &tree.items;
    let token = |i: usize| ts.get(i).map_or("", |t| t.text);
    let mut paths = Vec::new();
    let mut init = None;
    let end = code
        .lines()
        .position(|line| {
            let line = line.trim_start();
            line.starts_with("// Library:") || line.starts_with("// Global Structures")
        })
        .unwrap_or(usize::MAX);
    let mut i = 0;
    while i < ts.len() {
        if token(i) == "include"
            && ts[i].line <= end
            && ts.get(i + 1).is_some_and(|t| t.kind == Kind::String)
        {
            let path = token(i + 1).trim_matches('"');
            if path.starts_with("TriggerLibs/")
                && path
                    .chars()
                    .all(|c| crate::word(c) || matches!(c, '/' | '-' | '.'))
            {
                paths.push(path);
            }
        }
        if token(i) == "void"
            && token(i + 1) == "InitLibs"
            && token(i + 2) == "("
            && token(i + 3) == ")"
            && token(i + 4) == "{"
        {
            if init.is_some() {
                return Ok(result);
            }
            init = Some((i + 5, tree.closes[i + 4]));
        }
        i = tree.closes[i].max(i) + 1;
    }
    let Some((mut i, stop)) = init else {
        return Ok(result);
    };
    let mut calls = Vec::new();
    while i < stop {
        if let Some(id) = token(i)
            .strip_prefix("lib")
            .and_then(|id| id.strip_suffix("_InitLib"))
        {
            if !id.is_empty()
                && token(i + 1) == "("
                && token(i + 2) == ")"
                && token(i + 3) == ";"
                && !local.contains(id)
            {
                calls.push(id);
            }
        }
        i = tree.closes[i].max(i) + 1;
    }
    if paths.len() == calls.len() {
        for (id, path) in calls.into_iter().zip(paths) {
            if id != "Ntve" && used.contains(id) {
                result.push((id.into(), path.into()));
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_dependency_order() {
        let src = r#"include "TriggerLibs/Later"
include "TriggerLibs/Earlier"
void InitLibs(){libZ_InitLib();libA_InitLib();}"#;
        let used = HashSet::from(["Z".into(), "A".into()]);
        let order = campaign(src, &HashSet::new(), &used).unwrap();
        assert_eq!(
            order,
            vec![
                ("Z".into(), "TriggerLibs/Later".into()),
                ("A".into(), "TriggerLibs/Earlier".into())
            ]
        );
    }
    #[test]
    fn ignores_local_inits_and_library_owned_includes() {
        let src = r#"include "TriggerLibs/NativeLib"
include "TriggerLibs/CampaignLib"
// Library: local
include "TriggerLibs/Other"
void InitLibs() {
    libNtve_InitLib(); libLocal_InitLib(); /* libGhost_InitLib(); */
    libCamp_InitLib();
}"#;
        let used = HashSet::from(["Camp".into(), "Ntve".into()]);
        let local = HashSet::from(["Local".into()]);
        assert_eq!(
            campaign(src, &local, &used).unwrap(),
            vec![("Camp".into(), "TriggerLibs/CampaignLib".into())]
        );
        assert!(campaign(src, &HashSet::new(), &used).unwrap().is_empty());
    }
}

/// Link only actual includes to their storage sites. Comments and quoted
/// action text cannot introduce library dependencies.
pub fn external(code: &str) -> Result<(Vec<String>, HashSet<String>), String> {
    let mut names = HashSet::new();
    let mut includes = std::collections::BTreeSet::new();
    if !code.contains("lib") {
        return Ok((vec![], names));
    }
    let tree = Syntax::parse(code)?;
    for item in &tree.items {
        let Some(rest) = item.text.strip_prefix("lib") else {
            continue;
        };
        if item.kind == Kind::Name
            && ["_gv_", "_gt_"].iter().any(|marker| {
                rest.rsplit_once(marker)
                    .is_some_and(|(lib, field)| !lib.is_empty() && !field.is_empty())
            })
        {
            names.insert(item.text.to_owned());
        }
    }
    let mut i = 0;
    while i < tree.items.len() {
        if tree.items[i].text == "include" {
            if let Some(item) = tree.items.get(i + 1).filter(|t| t.kind == Kind::String) {
                let path = &item.text[1..item.text.len() - 1];
                let lib = path.strip_suffix(".galaxy").unwrap_or(path);
                let lib = lib
                    .strip_suffix("_h")
                    .filter(|prefix| prefix.len() > 3)
                    .unwrap_or(lib);
                if let Some(id) = lib
                    .strip_prefix("Lib")
                    .filter(|s| !s.is_empty() && s.chars().all(crate::word))
                {
                    let prefix = format!("lib{id}_g");
                    if names.iter().any(|n| {
                        n.strip_prefix(&prefix).is_some_and(|suffix| {
                            suffix.starts_with("t_") || suffix.starts_with("v_")
                        })
                    }) {
                        includes.insert(lib.to_owned());
                    }
                }
            }
        }
        i = tree.closes[i].max(i) + 1;
    }
    Ok((includes.into_iter().collect(), names))
}

#[cfg(test)]
mod dependencies {
    use super::*;
    #[test]
    fn header_and_source_share_one_dependency() {
        let code = r#"include "LibGame_h.galaxy" include "LibGame"
            /* include "LibFake" */ include "LibOther"
            void f(){libGame_gv_a=libFake_gv_b; TriggerExecute(libGame_gt_B, true, false);}
            string doc="libOther_gv_data";"#;
        let (includes, names) = external(code).unwrap();
        assert_eq!(includes, ["LibGame"]);
        assert_eq!(names.len(), 3);
    }
}
