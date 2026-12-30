//! Inventory of editable custom scripts in the same scope as the export.
use crate::xml;
use ums_galaxy::{
    inventory::{
        project::{self, Declarations, Plan, Script},
        Alias,
    },
    observers::API,
};
use ums_recovery::{analysis::Analysis, Failure};

fn blocks(xml: &str) -> Result<(Vec<String>, Vec<Script>), Failure> {
    let doc = xml::parse(xml, "Triggers").map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let root = doc.root_element();
    let mut ids = Vec::new();
    let mut scripts = Vec::new();
    for owner in std::iter::once(root).chain(root.children().filter(|n| n.has_tag_name("Library")))
    {
        if owner != root {
            let id = owner.attribute("Id").unwrap_or("");
            if id == API {
                continue;
            }
            ids.push(id.to_owned());
        }
        for element in owner
            .children()
            .filter(|n| n.has_tag_name("Element") && n.attribute("Type") == Some("CustomScript"))
        {
            if element.children().any(|n| n.has_tag_name("Disabled")) {
                continue;
            }
            let code = element
                .children()
                .find(|n| n.has_tag_name("ScriptCode"))
                .and_then(|n| n.text())
                .unwrap_or("");
            scripts.push((element.attribute("Id").map(String::from), code.to_owned()));
        }
    }
    Ok((ids, scripts))
}

pub struct State {
    pub plan: Plan,
    pub hints: std::collections::BTreeMap<String, &'static str>,
}

/// Storage sees rewritten declarations in publication order. Handle inference
/// needs the original calls in execution order, before wrappers erase types.
pub fn collect(
    ast: &Analysis<'_>,
    xml: &str,
    export: &str,
    bodies: Vec<String>,
    external: Declarations,
    aliases: Vec<Alias>,
    originals: &[String],
) -> Result<State, Failure> {
    let (libraries, scripts) = blocks(xml)?;
    let includes = ast.storage_sources(bodies)?;
    let plan = project::collect(export, &includes, &libraries, &scripts, external, aliases)
        .map_err(Failure::InvalidPlan)?;
    let mut facts = ums_galaxy::handles::Evidence::default();
    if !plan.storage.roots.is_empty() {
        for source in originals {
            facts
                .collect(source, Some(&plan.storage.roots))
                .map_err(Failure::InvalidPlan)?;
        }
    }
    Ok(State {
        plan,
        hints: facts.hints,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_direct_enabled_scripts_from_the_map_and_authored_libraries() {
        let xml = format!(
            r#"<TriggerData>
        <Library Id="{API}"><Element Type="CustomScript" Id="runtime"/></Library>
        <Library Id="L"><Element Type="CustomScript" Id="lib"><ScriptCode><![CDATA[int libL_gv_x;]]></ScriptCode></Element></Library>
        <Element Type="CustomScript" Id="off"><Disabled/></Element>
        <Element Type="Trigger"><Element Type="CustomScript" Id="nested"/></Element>
        <Element Type="CustomScript"><ScriptCode>int counter;</ScriptCode></Element>
        </TriggerData>"#
        );
        let (ids, scripts) = blocks(&xml).unwrap();
        assert_eq!(ids, ["L"]);
        assert_eq!(
            scripts,
            [
                (None, "int counter;".into()),
                (Some("lib".into()), "int libL_gv_x;".into())
            ]
        );
    }
}
