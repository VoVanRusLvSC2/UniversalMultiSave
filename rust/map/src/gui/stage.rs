//! Install an editable startup pair in the isolated working copy.
//! Script-only maps must pass the same include-aware suspension analysis
//! as normal Galaxy code before exposing their entry through a GUI include.
use super::transaction::{children, Transaction};
use crate::{script, startup, xml};
use roxmltree::Document;
use std::path::Path;
use ums_galaxy::effects::Effects;
use ums_recovery::{analysis::Analysis, Failure};

fn invalid(e: std::io::Error) -> Failure {
    Failure::InvalidPlan(e.to_string())
}

pub fn expose(ast: &Analysis<'_>, effects: &Effects, folder: &Path) -> Result<(), Failure> {
    let source = xml::read(&folder.join("MapScript.galaxy")).map_err(invalid)?;
    if ast.initializer_suspends(effects, &source)? {
        return Err(Failure::InvalidPlan(
            "The script initializer can suspend. Move delayed actions to a map event.".into(),
        ));
    }
    script::expose(folder).map_err(invalid)
}

fn install_gui(data: &str, id: &str, title: &str) -> Result<String, String> {
    let doc = Document::parse(data).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    if !root.has_tag_name("TriggerData") {
        return Err("Expected TriggerData.".into());
    }
    let mut list = None;
    for (i, node) in children(root).enumerate() {
        if node.has_tag_name("Root") && list.replace(i).is_some() {
            return Err("Ambiguous GUI Root.".into());
        }
        if node.has_tag_name("Element") {
            if let Some(key) = node.attribute("Id").filter(|s| s.len() == 8) {
                if u32::from_str_radix(key, 16)
                    .is_ok_and(|n| (0xAB260000..=0xAB260005).contains(&n))
                {
                    return Err("A trigger ID conflicts with the installer.".into());
                }
            }
        }
    }
    let index = list.ok_or("Missing GUI root. Export the editable map.")?;
    let mut changes = Transaction::default();
    changes.append(&[index], r#"<Item Type="Trigger" Id="AB260000" />"#);
    changes.append(&[], &startup::start_actions(id, title, ""));
    changes.apply(data)
}

/// The wizard keeps Triggers in memory for the upcoming compiler pass.
/// Standalone setup must also publish the editable XML on disk.
pub fn install(
    ast: &Analysis<'_>,
    effects: &Effects,
    folder: &Path,
    id: &str,
    title: &str,
    in_memory: bool,
) -> Result<Option<String>, Failure> {
    let (data, code) = compose(ast, effects, folder, id, title)?;
    if !in_memory {
        xml::write(&folder.join("Triggers"), &data).map_err(invalid)?;
    }
    xml::write(&folder.join("MapScript.galaxy"), &code).map_err(invalid)?;
    Ok(in_memory.then_some(data))
}

pub(super) fn compose(
    ast: &Analysis<'_>,
    effects: &Effects,
    folder: &Path,
    id: &str,
    title: &str,
) -> Result<(String, String), Failure> {
    if [
        "MapScript.galaxy",
        "MapInfo",
        "DocumentInfo",
        "ComponentList.SC2Components",
    ]
    .iter()
    .any(|name| !folder.join(name).is_file())
    {
        return Err(Failure::InvalidPlan(
            "Save the map with editable triggers in the SC2 Editor first.".into(),
        ));
    }
    let path = folder.join("MapScript.galaxy");
    let triggers = folder.join("Triggers");
    let mut code = xml::read(&path).map_err(invalid)?;
    let document = xml::read(&folder.join("DocumentInfo")).map_err(invalid)?;
    let mut data = if triggers.try_exists().map_err(invalid)? {
        xml::read(&triggers).map_err(invalid)?
    } else {
        String::new()
    };
    if code.contains("A55E0401")
        || code.contains("gt_UMSStart")
        || data.contains("A55E0401")
        || document
            .to_ascii_lowercase()
            .contains("universalmultisave.sc2mod")
    {
        return Err(Failure::InvalidPlan(
            "UMS is already present. Choose the original map without UMS.".into(),
        ));
    }
    if script::needs_gui(folder).map_err(invalid)? {
        expose(ast, effects, folder)?;
        code = xml::read(&path).map_err(invalid)?;
        data = xml::read(&triggers).map_err(invalid)?;
    }
    let span = ast.entry(&code)?.map(|(start, _, end)| (start, end));
    let code = startup::checked_insert(&code, id, title, span).map_err(invalid)?;
    let data = install_gui(&data, id, title).map_err(Failure::InvalidPlan)?;
    Ok((data, code))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_ids_are_scoped_and_comments_survive() {
        let input = r#"<TriggerData><Root><!-- GUI --></Root><Library Id="A"><Element Id="AB260000"/></Library></TriggerData>"#;
        let xml = install_gui(input, "Demo", "A & B").unwrap();
        assert!(xml.contains("<!-- GUI -->"));
        assert!(xml.contains("A &amp; B"));
        let p = super::super::startup::plan(&xml, "Demo", &[1, 2]).unwrap();
        assert!(p.changes.apply(&xml).unwrap().contains("UMSMapBanks"));
        assert!(install_gui(&xml, "Demo", "Second").is_err());
        assert!(install_gui(
            r#"<TriggerData><Root/><Element Id="ab260001"/></TriggerData>"#,
            "Demo",
            "T"
        )
        .is_err());
    }
}
