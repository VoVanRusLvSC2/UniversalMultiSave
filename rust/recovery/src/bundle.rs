//! Build the fixed, vendored Recovery language tools. No JavaScript module
//! loader or map-supplied path participates in assembling a query bundle.
use std::fs;
use std::path::Path;

const SDK: [&str; 7] = [
    "types", "utils", "scanner", "parser", "binder", "checker", "printer",
];
const MODULES: &str = include_str!("modules.txt");

pub(crate) fn read(path: &Path) -> Result<String, String> {
    let source = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(source
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n"))
}

fn module(name: &str, raw: &str, available: &[&str]) -> Result<String, String> {
    // The upstream bundle replaced dot tokens inside number checks and
    // property printing. Fix the literal before loading this pinned SDK.
    let source = raw.replace(r#""./index.js""#, r#"".""#);
    let mut exports = Vec::new();
    let mut out = format!("const sdk_{name}=(()=>{{\n");
    for (index, line) in source.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        match line {
            "import * as lsp from 'vscode-languageserver-types';" if name == "checker" => {
                out.push_str("const lsp = {DiagnosticTag:{Unnecessary:1}};")
            }
            "import { URI } from 'vscode-uri';" if name == "checker" => {
                out.push_str("const URI = {parse:fsPath=>({fsPath})};")
            }
            _ if line.starts_with("import ") => {
                let (binding, dependency) = line[7..]
                    .split_once(" from \"./")
                    .and_then(|(binding, end)| {
                        end.strip_suffix(".js\";").map(|target| (binding, target))
                    })
                    .ok_or_else(|| {
                        format!("{name}: unsupported SDK import on line {}", index + 1)
                    })?;
                if !available.contains(&dependency) {
                    return Err(format!("{name}: unresolved SDK import {dependency}"));
                }
                let symbol = binding.strip_prefix("* as ").unwrap_or(binding);
                out.push_str(&format!("const {symbol} = sdk_{dependency};"));
            }
            _ if line.starts_with("export ") => {
                let definition = &line[7..];
                let id = ["function ", "var ", "class "]
                    .into_iter()
                    .find_map(|prefix| definition.strip_prefix(prefix))
                    .and_then(|rest| {
                        rest.split(|ch: char| ch != '_' && !ch.is_ascii_alphanumeric())
                            .next()
                    })
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        format!("{name}: unsupported SDK export on line {}", index + 1)
                    })?;
                exports.push(id);
                out.push_str(definition);
            }
            _ => out.push_str(line),
        }
    }
    out.push_str("\nreturn {");
    out.push_str(&exports.join(","));
    out.push_str("};})();");
    Ok(out)
}

pub fn sdk(root: &Path) -> Result<Vec<String>, String> {
    SDK.iter()
        .enumerate()
        .map(|(index, name)| {
            let text = read(&root.join(format!("{name}.js")))?;
            module(name, &text, &SDK[..index])
        })
        .collect()
}

/// Project and standalone workers have different dependency sets. Keep
/// their fingerprints independent when only one projection changes.
pub fn rules(root: &Path, worker: bool) -> Result<String, String> {
    let target = if worker { "worker" } else { "project" };
    let mut output = String::new();
    for line in MODULES
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let (scope, name) = line.split_once(' ').ok_or("invalid Recovery module")?;
        if !matches!(scope, "worker" | "project" | "both")
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(format!("invalid Recovery module {line}"));
        }
        if scope != "both" && scope != target {
            continue;
        }
        if !output.is_empty() {
            output.push('\n');
        }
        output.push_str(&read(&root.join(format!("{name}.js")))?);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loader_only_resolves_prior_modules() {
        let code = "import * as t from \"./types.js\";\nexport function f(){return t.x;}";
        assert!(module("sample", code, &[]).is_err());
        let js = module("sample", code, &["types"]).unwrap();
        assert!(js.contains("const t = sdk_types;"));
        assert!(js.ends_with("return {f};})();"));
        assert!(module("sample", "import * as t from 'node:fs';", &[]).is_err());
    }
    #[test]
    fn loads_both_real_rule_sets() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario/frontend/recovery");
        let chunks = sdk(&root).unwrap();
        assert_eq!(chunks.len(), SDK.len());
        let shared = chunks.join("\n");
        assert!(!shared.contains("import * as lsp"));
        for worker in [false, true] {
            let code = rules(&root, worker).unwrap();
            assert!(code.contains("function umsCallSites("));
            assert_eq!(code.contains("function umsWidgets("), !worker);
        }
    }
}
