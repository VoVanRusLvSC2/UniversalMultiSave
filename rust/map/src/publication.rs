//! Publish the compiled scenario in a private component tree. Both the
//! standalone and expanded paths use the same bank inventory and strings.
pub mod completion;
use crate::components::{invalid, key};
use crate::{archive, bank_names, xml};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::path::Path;

pub fn bank_document(input: &str, id: &str, slots: &[u8]) -> io::Result<String> {
    if slots.is_empty()
        || slots.windows(2).any(|p| p[0] >= p[1])
        || slots.iter().any(|slot| !(1..=15).contains(slot))
    {
        return Err(invalid("Expected unique sorted player slots from 1 to 15."));
    }
    let names = bank_names(id).ok_or_else(|| invalid("Invalid bank ID"))?;
    let mut own = BTreeSet::from([
        "UniversalMultiSave".to_owned(),
        "UniversalMultiSaveB".to_owned(),
    ]);
    for n in &names {
        own.insert(n.clone());
        own.insert(format!("UMS{}", &n[5..]));
    }
    let doc = xml::parse(input, "BankList")?;
    let root = doc.root_element();
    if !root.has_tag_name("BankList") {
        return Err(invalid("Expected BankList."));
    }
    let mut out = String::from(xml::HEADER);
    xml::tag(&mut out, root, 0)?;
    out.push('>');
    for node in root.children() {
        if node.is_text() && node.text().unwrap_or_default().trim().is_empty() {
            continue;
        }
        if node.has_tag_name("Bank") && node.attribute("Name").is_some_and(|s| own.contains(s)) {
            continue;
        }
        out.push_str("\n    ");
        if node.is_element() && node.children().next().is_none() {
            xml::tag(&mut out, node, 1)?;
            out.push_str(" />");
        } else {
            // Keep comments and extensions, including mixed content.
            out.push_str(&input[node.range()]);
        }
    }
    for slot in slots {
        for name in &names {
            out += &format!("\n    <Bank Name=\"{name}\" Player=\"{slot}\" />");
        }
    }
    out.push_str("\n</BankList>");
    xml::parse(&out, "Prepared BankList")?;
    Ok(out)
}

pub fn publish_linked(
    source: &Path,
    target: &Path,
    id: &str,
    slots: &[u8],
    xml: &str,
    compiled: &ums_recovery::analysis::finish::Output,
) -> io::Result<()> {
    let (triggers, helper) = crate::gui::format::triggers(xml)?;
    Scenario {
        id,
        slots,
        triggers: &triggers,
        code: &compiled.code,
        review: &compiled.review,
        locals: &compiled.locals,
        helper,
        adapter: true,
    }
    .publish(source, target)
}

pub struct Scenario<'a> {
    pub id: &'a str,
    pub slots: &'a [u8],
    pub triggers: &'a str,
    pub code: &'a str,
    pub review: &'a str,
    pub locals: &'a BTreeMap<String, String>,
    pub helper: bool,
    pub adapter: bool,
}

impl Scenario<'_> {
    fn strings(&self, folder: &Path) -> io::Result<()> {
        for item in fs::read_dir(folder)? {
            let path = item?.path();
            if !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("SC2Data"))
            {
                continue;
            }
            let loc = path.join("LocalizedData/TriggerStrings.txt");
            if !loc.is_file() {
                continue;
            }
            let mut file = fs::OpenOptions::new().append(true).open(loc)?;
            let mut keys = String::new();
            if self.helper {
                keys+=&format!("\nFunctionDef/Name/AB220000=UMS - Preload map banks\nFunctionDef/Grammar/AB220000=Preload banks for {}\n",self.id);
            }
            if self.adapter {
                keys += "CustomScript/Name/AB170000=UMS - Automatic bindings\n";
            }
            #[cfg(windows)]
            let keys = keys.replace('\n', "\r\n");
            file.write_all(keys.as_bytes())?;
        }
        Ok(())
    }

    fn stage(&self, source: &Path, out: &Path) -> io::Result<()> {
        archive::copy_tree(source, out)?;
        let mut visited = BTreeSet::new();
        for (name, changed) in self.locals {
            let identity = key(name)?;
            if !identity.ends_with(".galaxy")
                || identity == "mapscript.galaxy"
                || !visited.insert(identity)
            {
                return Err(invalid(format!("Unexpected local script {name}")));
            }
            let local = out.join(name);
            if xml::read(&local)? != *changed {
                xml::write(&local, changed)?;
            }
        }
        let banks = out.join("BankList.xml");
        let text = if banks.try_exists()? {
            xml::read(&banks)?
        } else {
            "<BankList/>".into()
        };
        xml::write(&banks, &bank_document(&text, self.id, self.slots)?)?;
        xml::write(&out.join("Triggers"), self.triggers)?;
        xml::write(&out.join("MapScript.galaxy"), self.code)?;
        self.strings(out)?;
        xml::write(
            &out.with_extension("tsv"),
            &format!("\u{feff}{}", self.review),
        )
    }

    pub fn publish(&self, source: &Path, target: &Path) -> io::Result<()> {
        let target = std::path::absolute(target)?;
        let parent = target
            .parent()
            .ok_or_else(|| invalid("Invalid scenario output path"))?;
        fs::create_dir_all(parent)?;
        let work = tempfile::Builder::new()
            .prefix("ums-stage-")
            .tempdir_in(parent)?;
        let out = work.path().join("Scenario.SC2Map");
        self.stage(source, &out)?;
        let report = target.with_extension("tsv");
        crate::build::move_new(&out.with_extension("tsv"), &report)?;
        if let Err(e) = crate::build::move_new(&out, &target) {
            fs::rename(report, out.with_extension("tsv"))?;
            return Err(e);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrelated_campaign_banks_survive_repeated_installation() {
        let src = r#"<BankList><!--keep--><Bank Name="Campaign" Player="4"/><Bank Name="UMS12DemoA" Player="2"/></BankList>"#;
        let result = bank_document(src, "Demo", &[1, 3]).unwrap();
        assert_eq!(result, bank_document(&result, "Demo", &[1, 3]).unwrap());
        assert!(result.contains("<!--keep-->") && result.contains("Campaign"));
        assert_eq!(result.matches("<Bank ").count(), 129);
        assert!(!result.contains("Player=\"2\""));
    }
    #[test]
    fn local_scripts_must_be_owned_by_the_tree() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        fs::create_dir(&source).unwrap();
        let out = root.path().join("build.SC2Map");
        let outside = root.path().join("outside.galaxy");
        fs::write(&outside, "keep").unwrap();
        let bad = BTreeMap::from([("../outside.galaxy".to_string(), "replacement".to_string())]);
        let payload = Scenario {
            id: "Demo",
            slots: &[1],
            triggers: "",
            code: "",
            review: "",
            locals: &bad,
            helper: false,
            adapter: false,
        };
        assert!(payload.publish(&source, &out).is_err());
        assert_eq!(fs::read_to_string(outside).unwrap(), "keep");
        assert!(!out.exists() && !out.with_extension("tsv").exists());
    }
}
