//! Standalone bank-only installation for maps with editable GUI triggers.
//! Expanded trigger conversions are never silently downgraded to this mode.
use crate::build::Compiler;
use crate::components::invalid;
use crate::project::Project;
use crate::{archive, bank_names, map_info, startup, xml};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

pub struct Basic;

impl Compiler for Basic {
    fn progress(&self, stage: &str) -> io::Result<()> {
        eprintln!("{stage}");
        Ok(())
    }
    fn compile(
        &self,
        project: &Project,
        input: &Path,
        output: &Path,
        _revision: &str,
    ) -> io::Result<()> {
        self.progress("Preparing GUI startup and literal bank preloads")?;
        if !project.basic {
            return Err(invalid("This installer requires --basic."));
        }
        compile(project, input, output)
    }
}

fn slots(project: &Project, input: &Path) -> io::Result<Vec<u8>> {
    if let Some(list) = &project.players {
        let slots: BTreeSet<_> = list.iter().map(|n| *n as u8).collect();
        return Ok(slots.into_iter().collect());
    }
    map_info::human_slots(&fs::read(input.join("MapInfo"))?).map_err(invalid)
}

fn triggers(text: &str, project: &Project, slots: &[u8]) -> io::Result<(String, String)> {
    let doc = xml::parse(text, "Triggers")?;
    let root = doc.root_element();
    let gui = root
        .children()
        .find(|n| n.has_tag_name("Root"))
        .ok_or_else(|| {
            invalid(
                "This command needs editable GUI triggers. Use the wizard for script-only maps.",
            )
        })?;
    if !root.has_tag_name("TriggerData") {
        return Err(invalid("Expected TriggerData."));
    }
    let used: BTreeSet<_> = root
        .children()
        .filter(|n| n.has_tag_name("Element"))
        .filter_map(|n| n.attribute("Id"))
        .map(|id| id.to_ascii_uppercase())
        .collect();
    if (0..6).any(|n| used.contains(&format!("AB2600{n:02X}")))
        || root
            .descendants()
            .any(|n| matches!(n.attribute("Id"), Some("AB170000" | "AB170001")))
    {
        return Err(invalid("A trigger ID conflicts with the installer."));
    }
    let preloads = startup::preloads(&project.id, slots, &used)?;
    let actions = startup::start_actions(&project.id, &project.title, &preloads.action);
    let mut list = String::from(r#"<Root><Item Type="FunctionDef" Id="AB220000" />"#);
    if gui.attributes().len() != 0 {
        return Err(invalid("Unexpected attributes on GUI Root."));
    }
    for child in gui.children() {
        if child.is_element() || child.is_comment() {
            list += &text[child.range()];
        } else if child.text().is_some_and(|s| !s.trim().is_empty()) {
            return Err(invalid("Unexpected GUI Root text."));
        }
    }
    list += r#"<Item Type="Trigger" Id="AB260000" /></Root>"#;
    let combined = xml::insert(text, root, &format!("{actions}{}", preloads.elements))?;
    let range = gui.range();
    let result = format!(
        "{}{}{}",
        &combined[..range.start],
        list,
        &combined[range.end..]
    );
    xml::parse(&result, "Prepared Triggers")?;
    Ok((result, preloads.review))
}

fn banks(path: &Path, id: &str, slots: &[u8]) -> io::Result<()> {
    let names = bank_names(id).ok_or_else(|| invalid("Invalid bank ID"))?;
    let mut own = BTreeSet::from([
        "UniversalMultiSave".to_owned(),
        "UniversalMultiSaveB".to_owned(),
    ]);
    for n in &names {
        own.insert(n.clone());
        own.insert(format!("UMS{}", &n[5..]));
    }
    let mut text = if path.try_exists()? {
        xml::read(path)?
    } else {
        format!("{}<BankList/>", xml::HEADER)
    };
    let doc = xml::parse(&text, "BankList")?;
    let root = doc.root_element();
    if !root.has_tag_name("BankList") {
        return Err(invalid("Expected BankList."));
    }
    let old: Vec<_> = root
        .children()
        .filter(|n| n.has_tag_name("Bank") && n.attribute("Name").is_some_and(|s| own.contains(s)))
        .map(|n| n.range())
        .collect();
    for range in old.into_iter().rev() {
        text.replace_range(range, "");
    }
    let mut add = String::new();
    for slot in slots {
        for name in &names {
            add += &format!("\n    <Bank Name=\"{name}\" Player=\"{slot}\" />");
        }
    }
    add.push('\n');
    let doc = xml::parse(&text, "Author bank list")?;
    let text = xml::insert(&text, doc.root_element(), &add)?;
    xml::parse(&text, "Prepared bank list")?;
    xml::write(path, &text)
}

pub fn compile(project: &Project, input: &Path, output: &Path) -> io::Result<()> {
    if crate::script::needs_gui(input)? {
        crate::script::expose(input)?;
    }
    let original = xml::read(&input.join("Triggers"))?;
    let code = xml::read(&input.join("MapScript.galaxy"))?;
    let doc = xml::read(&input.join("DocumentInfo"))?;
    if original.contains("A55E0401")
        || code.contains("A55E0401")
        || code.contains("gt_UMSStart")
        || doc
            .to_ascii_lowercase()
            .contains("universalmultisave.sc2mod")
    {
        return Err(invalid(
            "UMS is already present. Choose the original map without UMS.",
        ));
    }
    let slots = slots(project, input)?;
    let (xml, review) = triggers(&original, project, &slots)?;
    let code = startup::install(&code, &project.id, &project.title)?;
    // Input is always a validated, private component tree.
    archive::copy_tree(input, output)?;
    xml::write(&output.join("MapScript.galaxy"), &code)?;
    xml::write(&output.join("Triggers"), &xml)?;
    banks(&output.join("BankList.xml"), &project.id, &slots)?;
    for item in fs::read_dir(output)? {
        let dir = item?.path();
        if !dir
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("SC2Data"))
        {
            continue;
        }
        let loc = dir.join("LocalizedData/TriggerStrings.txt");
        if loc.is_file() {
            let mut file = fs::OpenOptions::new().append(true).open(loc)?;
            write!(file,"\r\nFunctionDef/Name/AB220000=UMS - Preload map banks\r\nFunctionDef/Grammar/AB220000=Preload banks for {}\r\n",project.id)?;
        }
    }
    xml::write(&output.with_extension("tsv"), &format!("\u{feff}{review}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrelated_campaign_banks_survive_repeated_installation() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("BankList.xml");
        fs::write(&file,r#"<BankList><!--keep--><Bank Name="Campaign"/><Bank Name="UMS12DemoA" Player="2"/></BankList>"#).unwrap();
        for _ in 0..2 {
            banks(&file, "Demo", &[1, 3]).unwrap();
            let result = xml::read(&file).unwrap();
            assert!(result.contains("<!--keep-->") && result.contains("Campaign"));
            assert_eq!(result.matches("<Bank ").count(), 129);
            assert!(!result.contains("Player=\"2\""));
        }
    }
}
