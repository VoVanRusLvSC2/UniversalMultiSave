//! A private event subscription can retire logically. The original owner
//! survives so a checkpoint preceding the action can re-enable it without
//! creating a second callback. Require agreement with the editable action.
use super::{active, children, identity, local, wrapper, Scope};
use crate::gui::{transaction::splice, walk};
use roxmltree::{Document, Node};
use std::collections::{HashMap, HashSet};
use ums_galaxy::{
    calls::Syntax,
    effects::Effects,
    frames::{handlers::map_names, registrations::patch},
};

pub struct Plan {
    pub code: String,
    pub xml: String,
    pub owners: Vec<String>,
}

fn unique<'a, 's>(root: Node<'a, 's>, reference: Node<'a, 's>, kind: &str) -> Option<Node<'a, 's>> {
    let (ty, id) = identity(reference);
    if !local(reference) || ty != kind || id.is_empty() {
        return None;
    }
    let mut hits = root.descendants().filter(|n| {
        local(*n) && n.attribute("Type") == Some(kind) && n.attribute("Id") == Some(id.as_str())
    });
    let (a, b) = (hits.next()?, hits.next()?);
    let definition = if a == reference {
        b
    } else if b == reference {
        a
    } else {
        return None;
    };
    (hits.next().is_none()
        && definition.has_tag_name("Element")
        && definition.parent() == Some(root))
    .then_some(definition)
}

fn terminal<'a, 's>(
    root: Node<'a, 's>,
    owner: Node<'a, 's>,
) -> Option<(Node<'a, 's>, Node<'a, 's>)> {
    if !active(owner) || children(owner).filter(|n| n.has_tag_name("Event")).count() != 1 {
        return None;
    }
    let action = children(owner)
        .filter(|n| n.has_tag_name("Action"))
        .last()?;
    let call = unique(root, action, "FunctionCall")?;
    let parts = children(call).collect::<Vec<_>>();
    let [def, arg] = parts.as_slice() else {
        return None;
    };
    if !def.has_tag_name("FunctionDef")
        || def.attribute("Library") != Some("Ntve")
        || def.attribute("Id") != Some("F97DA2B8")
        || !arg.has_tag_name("Parameter")
    {
        return None;
    }
    let parameter = unique(root, *arg, "Param")?;
    let args = children(parameter).collect::<Vec<_>>();
    let [key, ty, value] = args.as_slice() else {
        return None;
    };
    if !key.has_tag_name("ParameterDef")
        || key.attribute("Library") != Some("Ntve")
        || key.attribute("Id") != Some("F9281F08")
        || !ty.has_tag_name("ValueType")
        || ty.attribute("Type") != Some("trigger")
        || !value.has_tag_name("ValueElement")
        || !local(*value)
        || identity(*value) != identity(owner)
    {
        return None;
    }
    Some((call, parameter))
}

pub fn prepare(
    xml: &str,
    code: &str,
    includes: &[String],
    effects: &Effects,
) -> Result<Option<Plan>, String> {
    if !code.contains("TriggerDestroy")
        || !xml.contains("F97DA2B8")
        || !(code.contains("TriggerAddEventUnitRange")
            || code.contains("TriggerAddEventChatMessage"))
        || includes
            .iter()
            .any(|s| s.contains("TriggerFind") || s.contains("TriggerGetCurrent"))
    {
        return Ok(None);
    }
    let syntax = Syntax::parse(code)?;
    let names = map_names(&syntax);
    let ts = &syntax.items;
    let words: Vec<_> = ts.iter().map(|t| t.text).collect();
    let mut positions = HashMap::<_, Vec<usize>>::new();
    let mut self_dispatch = vec![];
    for (i, &word) in words.iter().enumerate() {
        positions.entry(word).or_default().push(i);
        if word == "TriggerGetCurrent" && i >= 2 {
            if words.get(i - 2..i + 4)
                == Some(
                    &[
                        "TriggerActiveCount",
                        "(",
                        "TriggerGetCurrent",
                        "(",
                        ")",
                        ")",
                    ][..],
                )
            {
                continue;
            }
            if matches!(
                words.get(i - 2..i + 9),
                Some([
                    "TriggerExecute",
                    "(",
                    "TriggerGetCurrent",
                    "(",
                    ")",
                    ",",
                    "true" | "false",
                    ",",
                    "true" | "false",
                    ")",
                    ";"
                ])
            ) {
                self_dispatch.push(ts[i].start);
                continue;
            }
        }
        if word == "TriggerFind"
            || word == "TriggerGetCurrent"
                && (i < 2
                    || words.get(i - 2..i + 7)
                        != Some(
                            &[
                                "TriggerEnable",
                                "(",
                                "TriggerGetCurrent",
                                "(",
                                ")",
                                ",",
                                "false",
                                ")",
                                ";",
                            ][..],
                        ))
        {
            return Ok(None);
        }
        if word == "TriggerCreate" && !words.get(i + 2).is_some_and(|s| s.starts_with('"')) {
            return Ok(None);
        }
    }
    let functions = effects.fragments(&syntax)?;
    if functions.iter().any(|f| {
        matches!(
            f.name.as_str(),
            "TriggerDestroy"
                | "TriggerEnable"
                | "TriggerAddEventUnitRange"
                | "TriggerGetCurrent"
                | "TriggerAddEventChatMessage"
                | "TriggerExecute"
                | "TriggerActiveCount"
        )
    }) {
        return Ok(None);
    }
    let doc = Document::parse(xml).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    let scope = Scope::new(root);
    let order = walk(&scope.tree.0, scope.tree.1, &scope.tree.2, &HashSet::new())?;
    if names.len() != order.triggers.len() {
        return Ok(None);
    }
    let mut edits = vec![];
    let mut replacements = vec![];
    let mut owners = vec![];
    for (name, j) in names.into_iter().zip(order.triggers) {
        let [decl, retire, create, register] = positions[name.as_str()].as_slice() else {
            continue;
        };
        let (d, r, c, e) = (*decl, *retire, *create, *register);
        let cb = format!("{name}_Func");
        let init = format!("{name}_Init");
        let quoted = format!("\"{cb}\"");
        let chat = e >= 2
            && matches!(words.get(e-2..e+10),
            Some(["TriggerAddEventChatMessage","(",_,",",player,",",text,",","true"|"false",")",";", "}"])
            if (*player=="c_playerAny" || player.parse::<u32>().is_ok()) && text.starts_with('"'));
        if d < 1
            || r < 3
            || e < 2
            || !matches!(words[r - 3], ";" | "}")
            || words.get(d - 1..d + 2) != Some(&["trigger", &name, ";"][..])
            || words.get(r - 2..r + 7)
                != Some(
                    &[
                        "TriggerDestroy",
                        "(",
                        &name,
                        ")",
                        ";",
                        "return",
                        "true",
                        ";",
                        "}",
                    ][..],
                )
            || words.get(c..c + 7)
                != Some(&[&name[..], "=", "TriggerCreate", "(", &quoted, ")", ";"][..])
            || (!chat
                && words.get(e - 2..e + 2)
                    != Some(&["TriggerAddEventUnitRange", "(", &name, ","][..]))
            || positions.get(cb.as_str()).map(Vec::len) != Some(1)
            || positions.get(quoted.as_str()).map(Vec::len) != Some(1)
            || includes.iter().any(|s| s.contains(&name))
        {
            continue;
        }
        let Some(f) = functions
            .iter()
            .find(|f| f.name == cb && f.kind == "bool" && f.body.1 == ts[r + 6].start)
        else {
            continue;
        };
        if !f.waits.is_empty()
            || self_dispatch.iter().any(|at| {
                !functions.iter().any(|other| {
                    other.name != cb
                        && other.kind == "bool"
                        && other.body.0 <= *at
                        && other.body.1 > *at
                        && positions.get(other.name.as_str()).map(Vec::len) == Some(1)
                        && positions
                            .get(format!("\"{}\"", other.name).as_str())
                            .map(Vec::len)
                            == Some(1)
                })
            })
            || f.body.0 > ts[r - 2].start
            || !functions
                .iter()
                .any(|g| g.name == init && g.body.0 <= ts[c].start && g.body.1 > ts[e].start)
        {
            continue;
        }
        let owner = scope.nodes[scope.definitions[j]];
        let Some((call, param)) = terminal(root, owner) else {
            continue;
        };
        let body = format!("TriggerEnable({name}, false);");
        replacements.push((call.range(), wrapper(&identity(call).1, &body)));
        replacements.push((param.range(), String::new()));
        edits.push((ts[r - 2].start, ts[r + 2].end, body));
        owners.push(name);
    }
    if owners.is_empty() {
        return Ok(None);
    }
    Ok(Some(Plan {
        code: patch(code, edits)?,
        xml: splice(xml, replacements)?,
        owners,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const CODE: &str = r#"// Тест
trigger gt_W;
bool gt_W_Func(bool testConds,bool runActions){
    if (!runActions) {return true;}
    Reward();
    TriggerDestroy(gt_W);
    return true;
}
void gt_W_Init(){
    gt_W=TriggerCreate("gt_W_Func");
    TriggerAddEventUnitRange(gt_W,UnitRefFromUnit(UnitFromId(32)),UnitFromId(6),1.0,true);
}
void InitMap(){gt_W_Init();}"#;
    const XML: &str = r#"<TriggerData>
        <Root><Item Type="Trigger" Id="A"/></Root>
        <Element Type="Trigger" Id="A"><Event Type="FunctionCall" Id="E"/><Action Type="FunctionCall" Id="B"/></Element>
        <Element Type="FunctionCall" Id="B"><FunctionDef Type="FunctionDef" Library="Ntve" Id="F97DA2B8"/><Parameter Type="Param" Id="C"/></Element>
        <Element Type="Param" Id="C"><ParameterDef Type="ParamDef" Library="Ntve" Id="F9281F08"/><ValueType Type="trigger"/><ValueElement Type="Trigger" Id="A"/></Element>
        </TriggerData>"#;
    #[test]
    fn private_last_action_is_paired() {
        let effects = Effects::catalog();
        let p = prepare(XML, CODE, &[], &effects).unwrap().unwrap();
        assert_eq!(p.owners, ["gt_W"]);
        let chat = CODE.replace(
            "TriggerAddEventUnitRange(gt_W,UnitRefFromUnit(UnitFromId(32)),UnitFromId(6),1.0,true)",
            r#"TriggerAddEventChatMessage(gt_W,c_playerAny,"Привет",true)"#,
        );
        assert!(prepare(XML, &chat, &[], &effects).unwrap().is_some());
        for doc in [&p.code, &p.xml] {
            assert!(doc.contains("TriggerEnable(gt_W, false);"));
            assert!(
                !doc.contains("TriggerDestroy")
                    && !doc.contains("F97DA2B8")
                    && !doc.contains("Id=\"C\"")
            );
        }
        Document::parse(&p.xml).unwrap();
        assert!(prepare(XML, CODE, &["trigger g=gt_W;".into()], &effects)
            .unwrap()
            .is_none());
        for case in [
            format!("{CODE} void Use(){{TriggerExecute(gt_W,true,false);}}"),
            format!("{CODE} trigger Read(){{return TriggerGetCurrent();}}"),
            format!("{CODE} void Again(){{gt_W_Func(false,true);}}"),
            CODE.replace("Reward();", "Wait(1.0,c_timeGame);"),
            CODE.replace("Reward();", "if (CanWin())"),
            CODE.replace("TriggerDestroy(gt_W);", "TriggerDestroy(gt_W); Reward();"),
            CODE.replace("TriggerCreate(\"gt_W_Func\")", "TriggerCreate(name)"),
        ] {
            assert!(
                prepare(XML, &case, &[], &effects).unwrap().is_none(),
                "{case}"
            );
        }
        for case in [
            XML.replace("F97DA2B8", "ABC"),
            XML.replace("<ValueElement", "<ValueElement Library=\"other\""),
            XML.replace("Id=\"A\"/></Element>", "Id=\"Z\"/></Element>"),
            XML.replace(
                "</TriggerData>",
                "<Action Type=\"FunctionCall\" Id=\"B\"/></TriggerData>",
            ),
            XML.replace(
                "</TriggerData>",
                "<Parameter Type=\"Param\" Id=\"C\"/></TriggerData>",
            ),
        ] {
            assert!(
                prepare(&case, CODE, &[], &effects).unwrap().is_none(),
                "{case}"
            );
        }
    }
}
