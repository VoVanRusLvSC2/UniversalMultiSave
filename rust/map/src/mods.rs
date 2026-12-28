//! Resolve installed asset mods without embedding paths from the local machine.
use crate::components::{invalid, relative};
use crate::xml;
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use unicode_casefold::UnicodeCaseFold;

fn reference(path: &Path) -> io::Result<String> {
    let source = fs::canonicalize(path)?;
    let bad = || invalid("Choose a mod inside StarCraft II/Mods. UMS is already embedded.");
    let root = source
        .ancestors()
        .skip(1)
        .find(|p| {
            p.file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("Mods"))
        })
        .ok_or_else(bad)?;
    let name = relative(root, &source)?;
    if !source
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("SC2Mod"))
        || source
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("UniversalMultiSave.SC2Mod"))
        || name.contains([',', ':', '\t', '\r', '\n'])
        || !(source.is_dir() && source.join("DocumentInfo").is_file()
            || source.is_file() && source.metadata()?.len() > 0)
    {
        return Err(bad());
    }
    Ok(format!("file:Mods/{name}"))
}

pub fn link(folder: &Path, mods: &[PathBuf]) -> io::Result<Vec<String>> {
    if mods.is_empty() {
        return Ok(vec![]);
    }
    let path = folder.join("DocumentInfo");
    let input = xml::read(&path)?;
    let doc = xml::parse(&input, "DocumentInfo")?;
    let root = doc.root_element();
    let deps = root.children().find(|n| n.has_tag_name("Dependencies"));
    let mut known = BTreeSet::<String>::new();
    if let Some(node) = deps {
        for child in node.children().filter(|n| n.has_tag_name("Value")) {
            for item in child.text().unwrap_or("").split(',') {
                known.insert(item.trim().replace('\\', "/").case_fold().collect());
            }
        }
    }
    let mut result = Vec::new();
    let mut add = String::new();
    for path in mods {
        let name = reference(path)?;
        if known.insert(name.case_fold().collect()) {
            add.push_str(&format!("\n        <Value>{}</Value>", xml::escape(&name)));
        }
        if !result.contains(&name) {
            result.push(name);
        }
    }
    if !add.is_empty() {
        let text = match deps {
            Some(node) => xml::insert(&input, node, &format!("{add}\n    "))?,
            None => xml::insert(
                &input,
                root,
                &format!("\n    <Dependencies>{add}\n    </Dependencies>\n"),
            )?,
        };
        xml::parse(&text, "Linked DocumentInfo")?;
        xml::write(&path, &text)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_dependencies_preserve_comments() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("DocumentInfo");
        let dependency = temp.path().join("Mods/A & B.SC2Mod");
        fs::create_dir(dependency.parent().unwrap()).unwrap();
        fs::write(&dependency, "example").unwrap();
        for body in ["", "<Dependencies/>"] {
            fs::write(&file, format!("<Doc><!--keep-->{body}</Doc>")).unwrap();
            let paths = [dependency.clone(), dependency.clone()];
            assert_eq!(
                link(temp.path(), &paths).unwrap(),
                ["file:Mods/A & B.SC2Mod"]
            );
            let text = xml::read(&file).unwrap();
            assert!(text.contains("<!--keep-->") && text.contains("A &amp; B"));
            assert_eq!(text.matches("<Value>").count(), 1);
            link(temp.path(), &paths).unwrap();
            assert_eq!(text, xml::read(&file).unwrap());
        }
    }
}
