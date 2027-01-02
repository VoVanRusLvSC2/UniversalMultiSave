//! Map-local include resolution and stable, session-independent UMS12 identities.
use crate::components::{file_hash, index, invalid, relative};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use ums_galaxy::{tokens, Kind};
use unicode_casefold::UnicodeCaseFold;

pub fn default_id(stem: &str) -> String {
    let ascii: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let slug = ascii.trim_matches('_');
    if stem == slug && !slug.is_empty() && slug.len() <= 48 {
        return slug.to_owned();
    }
    let base = if slug.is_empty() {
        "Map"
    } else {
        &slug[..slug.len().min(32)]
    };
    let hash = format!("{:x}", Sha256::digest(stem.as_bytes()));
    format!("{base}_{}", &hash[..10])
}

pub fn revision(folder: &Path) -> io::Result<String> {
    // Preserve the historical lower-case ordering even for paths whose full
    // Unicode case fold would produce a different byte representation.
    let mut selected = BTreeMap::new();
    for file in index(folder)?.into_values() {
        let name = relative(folder, &file)?.to_lowercase();
        if matches!(name.as_str(), "objects" | "mapinfo" | "regions") || name.ends_with(".galaxy") {
            selected.insert(name, file);
        }
    }
    let mut state = Sha256::new();
    for (name, file) in selected {
        state.update(name.as_bytes());
        state.update([0]);
        state.update(file_hash(&file)?);
    }
    Ok(format!("{:x}", state.finalize())[..24].to_owned())
}

// Do not join script input to a filesystem path. A relative include can only
// resolve to an already indexed member of the same map.
fn resolve(base: &str, request: &str) -> Option<String> {
    if request.starts_with('/') || request.contains(':') {
        return None;
    }
    let mut parts = Vec::new();
    for part in base.split('/').chain(request.split('/')) {
        match part {
            "" | "." => (),
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/").case_fold().collect())
}

pub type LocalSources = (Vec<(PathBuf, String)>, Vec<String>);

/// Check the actual embedded runtime and its reachable local scripts together.
/// Inspecting the pre-embed adapter would miss stale packaged libraries.
pub fn verify_ums_links(folder: &Path) -> io::Result<()> {
    verify_embedded(folder, "")
}

/// Graph proofs need the real subscription wrapper, which is only installed
/// by embed::install. Use the same entry script that will be packed and keep
/// the proof inside the unpublished build transaction.
pub(crate) fn verify_embedded(folder: &Path, report: &str) -> io::Result<()> {
    let (files, _) = local(folder)?;
    let report = report.trim_start_matches('\u{feff}');
    let graph = report.lines().any(|r| {
        r.starts_with("StartupPresence50\t")
            || r.starts_with("ChoiceLayers51\t")
            || r.starts_with("ActiveGroup51\tDialog\t")
            || r.starts_with("StockSample49\t")
    });
    let delayed = report.lines().any(|r| r.starts_with("DelayedClick49\t"));
    if graph || delayed || files.first().is_some_and(|(_, s)| s.contains("UMSF_Part_")) {
        let (_, script) = files
            .first()
            .ok_or_else(|| invalid("Missing MapScript.galaxy"))?;
        let rows = report.lines().map(String::from).collect::<Vec<_>>();
        // Check the embedded tail calls before inspecting each logical phase.
        // Link verification below still uses the original, unmodified files.
        let logical = ums_galaxy::transfer::phase_parts::checked(script).map_err(invalid)?;
        let words = tokens(&logical)
            .map(|t| t.map(|t| t.text).map_err(|e| invalid(e.to_string())))
            .collect::<io::Result<Vec<_>>>()?;
        if delayed {
            ums_galaxy::transfer::registry::packed::clicks::check(&words, &rows)
                .map_err(invalid)?;
        }
        if graph {
            ums_galaxy::transfer::registry::packed::owners::verify_graph(&words, &rows, true)
                .map_err(invalid)?;
        }
    }
    ums_galaxy::linker::verify_helpers(
        files
            .iter()
            .map(|(p, t)| (p.display().to_string(), t.as_str())),
    )
    .map_err(invalid)
}

pub fn local(folder: &Path) -> io::Result<LocalSources> {
    let members = index(folder)?;
    let mut pending = vec!["mapscript.galaxy".to_string()];
    let mut visited = HashSet::new();
    let mut files = Vec::new();
    let mut external = BTreeSet::new();
    while let Some(key) = pending.pop() {
        let Some(file) = members.get(&key) else {
            return Err(invalid("Missing MapScript.galaxy"));
        };
        let base = key.rsplit_once('/').map_or("", |(dir, _)| dir);
        if !visited.insert(file) {
            continue;
        }
        let text = fs::read_to_string(file)?;
        // Match the editor reader's UTF-8 BOM handling and universal newlines.
        let text = text
            .strip_prefix('\u{feff}')
            .unwrap_or(&text)
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let mut include = false;
        for token in tokens(&text) {
            let t = token.map_err(|e| invalid(format!("{key}: {e}")))?;
            if include && t.kind == Kind::String {
                let mut name = t.text[1..t.text.len() - 1]
                    .to_lowercase()
                    .replace('\\', "/");
                if !name.ends_with(".galaxy") {
                    name.push_str(".galaxy");
                }
                if !name.ends_with("liba55e0401.galaxy") {
                    let resolved = [base, "", "base.sc2data"]
                        .into_iter()
                        .filter_map(|dir| resolve(dir, &name))
                        .find(|id| members.contains_key(id));
                    if let Some(id) = resolved {
                        pending.push(id);
                    } else {
                        external.insert(name);
                    }
                }
            }
            include = t.text == "include";
        }
        files.push((file.clone(), text));
    }
    Ok((files, external.into_iter().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_choice_receipt_must_be_backed_by_the_entry_script() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("MapScript.galaxy"), "void InitMap() {}").unwrap();
        verify_ums_links(root.path()).unwrap();
        let receipt = "\u{feff}ChoiceLayers51\tControl\titems[i0]\tmenu[i0]\r\n";
        let error = verify_embedded(root.path(), receipt).unwrap_err();
        assert!(error.to_string().contains("conditional list"), "{error}");
    }

    #[test]
    fn embedded_continuations_must_keep_argument_order() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("MapScript.galaxy");
        let source = format!(
            "void UMS_AutoSave(int a,int b) {{ {} }}",
            "a=a+b;".repeat(2400)
        );
        let split = ums_galaxy::transfer::phase_parts::split(&source).unwrap();
        assert!(split.contains("UMSF_Part_UMS_AutoSave_1(a,b);"));
        fs::write(&file, &split).unwrap();
        verify_ums_links(root.path()).unwrap();
        fs::write(&file, split.replace("_1(a,b);", "_1(b,a);")).unwrap();
        assert!(verify_ums_links(root.path()).is_err());
    }

    #[test]
    fn stable_names() {
        assert_eq!(default_id("myMap_2"), "myMap_2");
        assert_ne!(default_id("A B"), default_id("A_B"));
        assert_ne!(default_id("地图"), default_id("Карта"));
        assert_eq!(default_id(&"x".repeat(49)).len(), 43);
    }
    #[test]
    fn relative_precedence_cycles_and_external_boundary() {
        let root = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| fs::write(root.path().join(name), text).unwrap();
        fs::create_dir(root.path().join("Scripts")).unwrap();
        write(
            "MapScript.galaxy",
            "\u{feff}include \"Scripts/A\"\r\ninclude \"B\"\r",
        );
        write(
            "Scripts/A.galaxy",
            r#"/* include "ignored" */ include "B" include "../MapScript" include "../../B""#,
        );
        write("Scripts/B.galaxy", r#"include "missing""#);
        write("B.galaxy", "// end");
        let (files, external) = local(root.path()).unwrap();
        assert_eq!(files.len(), 4);
        assert!(files[0].1.starts_with("include"));
        assert!(!files[0].1.contains('\r'));
        assert!(files[1].0.ends_with("B.galaxy"));
        assert!(files[3].0.ends_with("Scripts/B.galaxy"));
        assert_eq!(external, ["../../b.galaxy", "missing.galaxy"]);
        let saved = revision(root.path()).unwrap();
        write("labels.txt", "new");
        assert_eq!(saved, revision(root.path()).unwrap());
        write("Objects", "changed");
        assert_ne!(saved, revision(root.path()).unwrap());
    }
}
