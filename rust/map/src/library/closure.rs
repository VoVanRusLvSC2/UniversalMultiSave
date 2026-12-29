//! Resolve the local mod and include closure without choosing between
//! conflicting providers. Preserve traversal order for deterministic output.
use super::{dependencies, folded, key, MAX_SCRIPT};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use ums_galaxy::{effects::Site, tokens, Kind};

type Result<T> = std::result::Result<T, String>;
pub type Script = (String, String);
pub type Function = (String, String, Vec<Site>, Vec<Site>); // file, function, calls, waits

fn imports(code: &str) -> Result<Vec<String>> {
    let mut names = vec![];
    let mut iter = tokens(code);
    while let Some(t) = iter.next() {
        if t.map_err(|e| e.to_string())?.text != "include" {
            continue;
        }
        let name = iter
            .next()
            .ok_or("Unknown include expression")?
            .map_err(|e| e.to_string())?;
        if name.kind != Kind::String {
            return Err("Unknown include expression".into());
        }
        let path = name.text.trim_matches('"').replace('\\', "/");
        if path.starts_with('/') {
            return Err("Unsafe include path".into());
        }
        let path = path
            .split('/')
            .filter(|s| !matches!(*s, "" | "."))
            .collect::<Vec<_>>()
            .join("/");
        key(&path).map_err(|_| "Unsafe include path")?;
        names.push(path);
    }
    Ok(names)
}

pub fn passive_imports(sources: &[String], providers: &HashSet<String>) -> Result<bool> {
    for text in sources {
        for name in imports(text)? {
            let path = name.strip_suffix(".galaxy").unwrap_or(&name);
            let path = path.strip_suffix("_h").unwrap_or(path);
            if !matches!(path, "TriggerLibs/NativeLib" | "TriggerLibs/natives")
                && !providers.contains(path)
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn includes(code: &str) -> Result<Vec<String>> {
    let mut paths = vec![];
    for path in imports(code)? {
        let lower = path.to_ascii_lowercase();
        let base = lower.strip_suffix(".galaxy").unwrap_or(&lower);
        if matches!(
            base,
            "triggerlibs/nativelib"
                | "triggerlibs/natives"
                | "triggerlibs/ai"
                | "triggerlibs/swarmcampaignlib"
                | "triggerlibs/libertycampaignlib"
                | "triggerlibs/voidcampaignlib"
        ) {
            continue;
        }
        paths.push(if lower.ends_with(".galaxy") {
            path
        } else {
            format!("{path}.galaxy")
        });
    }
    Ok(paths)
}

pub fn sources(
    code: &str,
    roots: &[PathBuf],
    direct: &[PathBuf],
    mut read: impl FnMut(&Path, &str) -> Result<String>,
) -> Result<Vec<Script>> {
    let mut mods = vec![];
    let mut seen = HashSet::new();
    let mut queue = direct.to_vec();
    while let Some(path) = queue.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        if seen.len() > 128 {
            return Err("Too many library dependencies".into());
        }
        let info = read(&path, "DocumentInfo")?;
        if !info.is_empty() {
            queue.extend(dependencies(&info, roots).map_err(|e| e.to_string())?);
        }
        mods.push(path);
    }
    let mut pending = includes(code)?;
    let mut names = HashSet::new();
    let mut out = vec![];
    let mut size = 0;
    while let Some(path) = pending.pop() {
        let name = folded(&path);
        if !names.insert(name.clone()) {
            continue;
        }
        if names.len() > 256 {
            return Err("Too many included scripts".into());
        }
        let key = path.replace('/', "\\");
        let keys = [format!("Base.SC2Data\\{key}"), key];
        let mut selected = None;
        let error = || format!("Missing or ambiguous library {path}");
        for root in &mods {
            for member in &keys {
                let script = read(root, member)?;
                if script.is_empty() {
                    continue;
                }
                if selected.as_ref().is_some_and(|s| s != &script) {
                    return Err(error());
                }
                selected = Some(script);
            }
        }
        let body = selected.ok_or_else(error)?;
        size += body.len() as u64;
        if size > MAX_SCRIPT {
            return Err("Library closure exceeds analysis limit".into());
        }
        if tokens(&body).any(|t| {
            t.is_ok_and(|s| matches!(s.text, "TriggerGetExecCount" | "TriggerGetEvalCount"))
        }) {
            return Err("Library reads uninstrumented trigger counters".into());
        }
        pending.extend(includes(&body)?);
        out.push((name, body));
    }
    Ok(out)
}

/// A multi-source breadth-first search preserves the shortest explanation
/// even for mutually recursive functions. Only materialize requested paths.
pub fn paths(
    functions: Vec<Function>,
    callbacks: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    let mut seen = HashSet::new();
    let mut parents = HashMap::<_, Vec<_>>::new();
    let mut next = HashMap::new();
    let mut queue = VecDeque::new();
    for (path, name, calls, waits) in &functions {
        if !seen.insert(name) {
            return Err(format!("Duplicate library function {name}"));
        }
        if let Some((callee, line)) = waits.first() {
            queue.push_back(name);
            next.insert(name, (path, line, callee, true));
        }
        for (callee, line) in calls {
            parents.entry(callee).or_default().push((name, path, line));
        }
    }
    while let Some(child) = queue.pop_front() {
        for &(parent, path, line) in parents.get(child).into_iter().flatten() {
            if let std::collections::hash_map::Entry::Vacant(slot) = next.entry(parent) {
                slot.insert((path, line, child, false));
                queue.push_back(parent);
            }
        }
    }
    let mut risks = BTreeMap::new();
    for (handle, callback) in callbacks {
        let mut parts = vec![];
        let mut current = &callback;
        while let Some(&(path, line, callee, end)) = next.get(current) {
            parts.push(format!("{path}:{line} {current}"));
            if end {
                parts.push(callee.clone());
                break;
            }
            current = callee;
        }
        if !parts.is_empty() {
            risks.insert(handle, parts.join(" -> "));
        }
    }
    Ok(risks)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_path_survives_recursion() {
        let f = |name: &str, calls: &[&str], wait: bool| {
            (
                "m".into(),
                name.into(),
                calls.iter().map(|s| (s.to_string(), 2)).collect(),
                if wait {
                    vec![("Wait".into(), 3)]
                } else {
                    vec![]
                },
            )
        };
        let rows = vec![
            f("A", &["B", "C"], false),
            f("B", &["A", "C"], false),
            f("C", &[], true),
        ];
        let routes = paths(rows, BTreeMap::from([("trigger".into(), "A".into())])).unwrap();
        assert_eq!(routes["trigger"], "m:2 A -> m:3 C -> Wait");
    }
    #[test]
    fn unequal_providers_and_path_traversal_are_rejected() {
        let roots = ["a".into(), "b".into()];
        let program = "include \"LibA\"";
        let result = sources(program, &[], &roots, |root, name| {
            Ok(if name.ends_with("galaxy") {
                root.display().to_string()
            } else {
                String::new()
            })
        });
        assert!(result.unwrap_err().contains("ambiguous"));
        assert!(includes("include \"../test\"").is_err());
        assert_eq!(
            includes(
                "/* include \"dummy\" */ include \"TriggerLibs/NativeLib\" include \"Folder/LibA\""
            )
            .unwrap(),
            ["Folder/LibA.galaxy"]
        );
        assert!(!passive_imports(
            &["void A(){} include \"LibUnknown\"".into()],
            &HashSet::new()
        )
        .unwrap());
    }
}
