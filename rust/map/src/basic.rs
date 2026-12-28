//! Standalone bank-only installation for maps with editable GUI triggers.
//! Expanded trigger conversions are never silently downgraded to this mode.
use crate::build::Compiler;
use crate::components::invalid;
use crate::project::Project;
use crate::{map_info, publication::Scenario, startup, xml};
use std::collections::BTreeSet;
use std::fs;
use std::io;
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
    Scenario {
        id: &project.id,
        slots: &slots,
        triggers: &xml,
        code: &code,
        review: &review,
        locals: &Default::default(),
        helper: true,
        adapter: false,
    }
    .publish(input, output)
}
