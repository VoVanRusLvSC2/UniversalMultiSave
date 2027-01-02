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
    let mut plan = project::collect(export, &includes, &libraries, &scripts, external, aliases)
        .map_err(Failure::InvalidPlan)?;
    // The main editor export is not an include. Use the same parser evidence
    // without importing its declarations a second time as script storage.
    if export.contains("bank") {
        let declarations =
            ums_galaxy::declarations::declarations(export).map_err(Failure::InvalidPlan)?;
        let banks: Vec<_> = declarations
            .into_iter()
            .filter_map(|decl| {
                matches!(
                    decl.detail,
                    ums_galaxy::declarations::Detail::Variable { kind: "bank", .. }
                )
                .then_some(decl.name)
            })
            .collect();
        if !banks.is_empty() {
            let sources = ast.storage_sources(vec![export.to_owned()])?;
            let idle = &sources[0].1;
            for name in banks {
                // A second spelling can be a string lookup. Check both the
                // original and the rewritten include set before claiming it.
                if idle.contains(name)
                    && export.matches(name).count() == 1
                    && originals.iter().skip(1).all(|s| !s.contains(name))
                    && includes.iter().all(|(s, _)| !s.contains(name))
                {
                    plan.unused.insert(name.to_owned());
                }
            }
        }
    }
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

/// A bank cached in a struct may be a write-only alias of a profile.
/// Keep the declaration as evidence, but do not serialize the external file.
/// Resolve uses after worker lowering so reads in suspended actions count.
pub fn profile_aliases(
    fields: &[ums_galaxy::storage::Field],
    code: &str,
    runtime: &str,
    includes: &[(String, String)],
) -> Result<Vec<String>, Failure> {
    use ums_galaxy::{
        inventory::{domains::root, identity},
        transfer::registry::layout::declaration,
    };
    let names: std::collections::HashSet<_> = fields
        .iter()
        .filter(|(path, kind, _)| kind == "bank" && path.contains("]."))
        .map(|(path, _, _)| root(path).to_owned())
        .collect();
    if names.is_empty() {
        return Ok(vec![]);
    }
    let combined = std::iter::once(code)
        .chain(std::iter::once(runtime))
        .chain(includes.iter().map(|(_, text)| text.as_str()))
        .collect::<Vec<_>>()
        .join("\n");
    let owned = identity::members(&combined, &names).map_err(Failure::InvalidPlan)?;
    Ok(fields
        .iter()
        .filter_map(|(path, kind, _)| {
            let &(ty, mode, reason) = owned.get(&declaration(path))?;
            (ty == "bank" && kind == ty && mode == "ExternalBank")
                .then(|| format!("{mode}\t{kind}\t{path}\t{reason}"))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_ownership_checks_sleeping_workers_and_includes() {
        let fields = vec![(
            "players[i0].stats".into(),
            "bank".into(),
            vec![("i0".into(), "8".into())],
        )];
        let code = "void Load(){ players[i].stats = BankLastCreated(); }";
        assert_eq!(profile_aliases(&fields, code, "", &[]).unwrap().len(), 1);
        let consumer = "void Resume(){ Read(players[i].stats); }";
        assert!(profile_aliases(&fields, code, consumer, &[])
            .unwrap()
            .is_empty());
        assert!(
            profile_aliases(&fields, code, "", &[("more".into(), consumer.into())])
                .unwrap()
                .is_empty()
        );
    }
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
