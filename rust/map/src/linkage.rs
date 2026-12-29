//! Independently verify the startup link in a delivered expanded map.
//! Matching gameplay scripts alone cannot detect an orphaned GUI action.
use roxmltree::{Document, Node};
use std::io;
use std::path::Path;
use ums_galaxy::calls::Syntax;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

pub fn check(source: &Path, adapter: &Path) -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("input.SC2Map");
    ums_map::archive::stage(source, &root, adapter)?;
    let triggers = std::fs::read_to_string(root.join("Triggers"))?;
    let galaxy = std::fs::read_to_string(root.join("MapScript.galaxy"))?;
    verify(&triggers, galaxy.trim_start_matches('\u{feff}'))
}

fn definition(node: Node<'_, '_>, library: &str, id: &str) -> bool {
    node.children().any(|def| {
        def.has_tag_name("FunctionDef")
            && def.attribute("Library") == Some(library)
            && def.attribute("Id") == Some(id)
    })
}

fn binding(syntax: &Syntax<'_>) -> io::Result<usize> {
    let mut sites = syntax.calls("UMS_BindScenario").filter(|c| {
        c.name == "UMS_BindScenario"
            && c.spans.is_empty()
            && syntax.items.get(c.after).is_some_and(|t| t.text == ";")
            && (c.index == 0 || matches!(syntax.items[c.index - 1].text, "{" | ";" | "}"))
    });
    let site = sites
        .next()
        .ok_or_else(|| invalid("Missing UMS_BindScenario call"))?;
    if sites.next().is_some() {
        return Err(invalid("Duplicate UMS_BindScenario call"));
    }
    Ok(site.index)
}

fn verify(triggers: &str, galaxy: &str) -> io::Result<()> {
    let doc = Document::parse(triggers).map_err(|e| invalid(e.to_string()))?;
    let root = doc.root_element();
    let elements = || root.children().filter(|n| n.has_tag_name("Element"));
    let mut loads = elements().filter(|e| {
        e.attribute("Type") == Some("FunctionCall") && definition(*e, "A55E0401", "40E86460")
    });
    let load = loads
        .next()
        .and_then(|e| e.attribute("Id"))
        .ok_or_else(|| invalid("Missing GUI load_UMS"))?;
    if loads.next().is_some() {
        return Err(invalid("Ambiguous GUI load_UMS"));
    }
    let mut calls = elements().filter(|e| {
        e.attribute("Id") == Some("AB170001") && e.attribute("Type") == Some("FunctionCall")
    });
    let call = calls
        .next()
        .ok_or_else(|| invalid("Missing GUI binding definition"))?;
    if calls.next().is_some() || !definition(call, "Ntve", "00000123") {
        return Err(invalid("Invalid GUI binding definition"));
    }
    let script = call
        .children()
        .find(|c| c.has_tag_name("ScriptCode"))
        .and_then(|c| c.text())
        .ok_or_else(|| invalid("Missing GUI binding body"))?;
    binding(&Syntax::parse(script).map_err(invalid)?)?;

    let mut counts = (0, 0);
    for trigger in elements().filter(|e| e.attribute("Type") == Some("Trigger")) {
        let mut previous = None;
        for action in trigger.children().filter(|e| e.has_tag_name("Action")) {
            let id = action.attribute("Id");
            if id == Some(load) {
                counts.0 += 1
            }
            if id == Some("AB170001") {
                if previous != Some(load) {
                    return Err(invalid("GUI binding is not adjacent to load_UMS"));
                }
                counts.1 += 1;
            }
            previous = id;
        }
    }
    if counts != (1, 1) {
        return Err(invalid("Missing or duplicate GUI startup link"));
    }
    let syntax = Syntax::parse(galaxy).map_err(invalid)?;
    let at = binding(&syntax)?;
    if !syntax.calls("libA55E0401_gf_LoadUMS").any(|c| {
        c.name == "libA55E0401_gf_LoadUMS" && c.after + 1 == at && syntax.items[c.after].text == ";"
    }) {
        return Err(invalid("Galaxy binding is not adjacent to load_UMS"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const GUI: &str = r#"<TriggerData>
        <Element Type="Trigger"><Action Id="Load"/><Action Id="AB170001"/></Element>
        <Element Type="FunctionCall" Id="Load"><FunctionDef Library="A55E0401" Id="40E86460"/></Element>
        <Element Type="FunctionCall" Id="AB170001"><FunctionDef Library="Ntve" Id="00000123"/>
          <ScriptCode>Init(); UMS_BindScenario();</ScriptCode></Element>
        </TriggerData>"#;
    const CODE: &str =
        "void UMS_BindScenario(){} void Start(){libA55E0401_gf_LoadUMS(id); UMS_BindScenario();}";
    #[test]
    fn rejects_detached_or_repeated_gui_actions() {
        verify(GUI, CODE).unwrap();
        let action = r#"<Action Id="AB170001"/>"#;
        for replacement in [
            "".into(),
            action.repeat(2),
            format!(r#"<Action Id="Other"/>{action}"#),
        ] {
            assert!(verify(&GUI.replace(action, &replacement), CODE).is_err());
        }
    }
    #[test]
    fn declarations_and_comments_do_not_count_as_calls() {
        assert!(verify(
            GUI,
            &CODE.replace("UMS_BindScenario();", "/*UMS_BindScenario();*/")
        )
        .is_err());
        assert!(verify(
            &GUI.replace("UMS_BindScenario();", "// UMS_BindScenario();"),
            CODE
        )
        .is_err());
    }
}
