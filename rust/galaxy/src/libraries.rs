//! Match the editor's external TriggerLibs header to direct InitLibs calls.
//! If those inventories disagree no positional association is safe.
use crate::{calls::Syntax, Kind};
use std::collections::{BTreeMap, HashSet};

pub fn campaign(
    code: &str,
    local: &HashSet<String>,
    used: &HashSet<String>,
) -> Result<BTreeMap<String, String>, String> {
    let mut result = BTreeMap::new();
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
                result.insert(id.into(), path.into());
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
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
            BTreeMap::from([("Camp".into(), "TriggerLibs/CampaignLib".into())])
        );
        assert!(campaign(src, &HashSet::new(), &used).unwrap().is_empty());
    }
}
