//! Resolve campaign cutscene actions against map-owned parameters. A foreign
//! parameter can share an ID with a local one, but cannot prove a local edit.
use super::{children, local, script_code, Transaction};
use roxmltree::{Document, Node};
use std::collections::{HashMap, HashSet};
use ums_galaxy::{
    frames::{cinema, dynamic},
    linker,
};

pub struct Films {
    pub code: String,
    pub campaign: usize,
    pub active: bool,
    pub edits: Transaction,
}

fn path(n: Node<'_, '_>, params: &HashMap<&str, Option<Node<'_, '_>>>) -> Option<String> {
    let p = children(n).find(|n| n.has_tag_name("Parameter"))?;
    if !local(p) || p.attribute("Type").is_some_and(|s| s != "Param") {
        return None;
    }
    let param = params.get(p.attribute("Id")?)?.as_ref()?;
    let mut values = children(*param).filter(|n| n.has_tag_name("Value"));
    let text = values.next().and_then(|n| n.text()).unwrap_or_default();
    values.next().is_none().then(|| text.to_owned())
}

pub fn prepare(
    xml: &str,
    source: &str,
    map_id: Option<&str>,
    includes: &[String],
    expanded: bool,
) -> Result<Films, String> {
    let doc = Document::parse(xml).map_err(|e| e.to_string())?;
    let nodes = children(doc.root_element())
        .enumerate()
        .filter(|(_, n)| n.has_tag_name("Element"))
        .collect::<Vec<_>>();
    let mut params = HashMap::new();
    let mut actions = vec![];
    for &(i, n) in &nodes {
        match n.attribute("Type") {
            Some("Param") => {
                if let Some(id) = n.attribute("Id") {
                    params
                        .entry(id)
                        .and_modify(|p| *p = None)
                        .or_insert(Some(n));
                }
            }
            Some("FunctionCall")
                if children(n).any(|e| {
                    e.has_tag_name("FunctionDef")
                        && e.attribute("Library") == Some("VoiC")
                        && e.attribute("Id") == Some("8FBBBBAF")
                }) =>
            {
                actions.push((i, n))
            }
            _ => {}
        }
    }
    let paths = actions
        .iter()
        .map(|(_, n)| path(*n, &params))
        .collect::<Vec<_>>();
    let (mut code, updates) = cinema::campaign(source, &paths)?;
    let campaign = updates.len();
    let mut edits = Transaction::default();
    let mut replaced = HashSet::new();
    for (index, statement) in updates {
        let (i, node) = actions[index];
        let mut fragment =
            String::from(r#"<FunctionDef Type="FunctionDef" Library="Ntve" Id="00000123" />"#);
        for branch in children(node).filter(|n| n.has_tag_name("SubFunctionType")) {
            fragment.push_str(&xml[branch.range()]);
        }
        fragment.push_str(&script_code(&statement));
        edits.change(&[i], (0..children(node).count()).collect(), None, fragment)?;
        replaced.insert(i);
    }
    let mut active = campaign != 0;
    if let Some(id) = map_id {
        let mut changed = false;
        for (i, node) in nodes {
            if replaced.contains(&i) {
                continue;
            }
            let items = children(node).collect::<Vec<_>>();
            for (j, &item) in items
                .iter()
                .enumerate()
                .filter(|(_, n)| n.has_tag_name("ScriptCode"))
            {
                let text = item.text().unwrap_or_default();
                let after = cinema::instrument(text)?;
                if after == text {
                    continue;
                }
                if item.children().count() != 1 {
                    return Err("Mixed cinematic ScriptCode content".into());
                }
                let range = item.range();
                let body = item.first_child().unwrap().range();
                let fragment = format!(
                    "{}{}{}",
                    &xml[range.start..body.start],
                    crate::xml::escape(&after),
                    &xml[body.end..range.end]
                );
                edits.change(
                    &[i],
                    vec![j],
                    (j + 1 < items.len()).then_some(j + 1),
                    fragment,
                )?;
                changed = true;
            }
        }
        if changed {
            let end = linker::load_site(&code, Some(id))?.start;
            let at = dynamic::last_scope_before(&code, end)?;
            let pos = code.char_indices().nth(at).map_or(code.len(), |(i, _)| i);
            let rewritten = cinema::instrument(&code[pos..])?;
            code.truncate(pos);
            code.push_str(&rewritten);
            active = true;
        }
        for file in includes {
            if active {
                break;
            }
            active = cinema::instrument(file)? != *file;
        }
        if expanded && !active {
            active = cinema::needs_wait_module(&code)?
        }
    }
    Ok(Films {
        code,
        campaign,
        active,
        edits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_unique_local_parameter_can_pair_the_exports() {
        let xml = r#"<TriggerData><Element Type="FunctionCall"><FunctionDef Library="VoiC" Id="8FBBBBAF"/><Parameter Type="Param" Id="P"/></Element><Element Type="Param" Id="P"><Value>clip</Value></Element></TriggerData>"#;
        let script = r#"libVoiC_gf_CampaignPlayCutscene2("clip",true,true);"#;
        let linked = prepare(xml, script, None, &[], false).unwrap();
        assert_eq!(linked.campaign, 1);
        assert!(linked
            .edits
            .apply(xml)
            .unwrap()
            .contains("UMS_FilmCampaign"));
        for bad in [
            xml.replace("<Parameter ", r#"<Parameter Library="other" "#),
            xml.replace(
                "</TriggerData>",
                r#"<Element Type="Param" Id="P"/></TriggerData>"#,
            ),
        ] {
            let out = prepare(&bad, script, None, &[], false).unwrap();
            assert_eq!(out.code, script);
            assert_eq!(out.edits.apply(&bad).unwrap(), bad);
        }
    }
    #[test]
    fn ignore_fake_sections_and_keep_custom_metadata() {
        let xml = r#"<TriggerData><Element><ScriptCode Flag="keep">CutsceneStop(f);</ScriptCode><Item/></Element></TriggerData>"#;
        let script="// Global Structures\nvoid lib(){CutsceneStop(f);}\n// Global Structures\nvoid Init(){ CutsceneStop(f); string s=\"// Global Structures\"; libA55E0401_gf_LoadUMS(\"M\",\"T\",1);}";
        let out = prepare(xml, script, Some("M"), &[], true).unwrap();
        assert!(out.code.contains("lib(){CutsceneStop(f);}"));
        assert!(out.code.contains("Init(){ UMS_FilmStop(f);"));
        assert!(out
            .edits
            .apply(xml)
            .unwrap()
            .contains(r#"<ScriptCode Flag="keep">UMS_FilmStop(f);</ScriptCode><Item/>"#));
    }
}
