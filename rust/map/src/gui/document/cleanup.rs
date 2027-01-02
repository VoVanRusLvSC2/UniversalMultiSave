//! Mirror the private delayed-model worker into editable triggers. Only the
//! producer is redirected. Its two GUI operands, nested branch and order
//! stay in the document and are evaluated once, at the original call.
use super::{active, children, identity, local, script_code, wrapper};
use crate::gui::transaction::{splice, Edits};
use roxmltree::{Document, Node};
use std::collections::HashMap;
use ums_galaxy::{calls::Syntax, effects::Effects, source::ScalarText};
use ums_recovery::{analysis::Analysis, Failure};

const TEMPLATE: &str =
    include_str!("../../../../../src/ums_scenario/galaxy/WaitVisualFactory.galaxy");

pub struct Binding {
    pub callback: String,
    pub parameter: String,
    pub sites: usize,
}

pub fn prepare(
    ast: &mut Analysis<'_>,
    effects: &Effects,
    xml: String,
    code: String,
    files: &[String],
) -> Result<(String, String, Option<Binding>), Failure> {
    if !code.contains("\"Destroy Immediate\"")
        || !code.contains("libNtve_gf_CreateModelAtPoint")
        || !xml.contains("FlagCreateThread")
        || code.contains("UMSW47_Invoke")
        || code.contains("UMSW47Place")
        || files
            .iter()
            .any(|s| s.contains("UMSW47_") || s.contains("uw47Last") || s.contains("UMSW47Place"))
    {
        return Ok((xml, code, None));
    }
    let (_, plan) = ast.visual_factories("", &Default::default(), std::slice::from_ref(&code))?;
    if let Some((0, updated, names)) = plan {
        if let [parameter] = names.as_slice() {
            if let Some((doc, proof)) = mirror(&xml, &updated, parameter, files, effects) {
                return Ok((doc, updated, Some(proof)));
            }
        }
    }
    Ok((xml, code, None))
}

struct Index<'a, 's> {
    defs: HashMap<&'a str, Node<'a, 's>>,
    refs: HashMap<&'a str, Vec<Node<'a, 's>>>,
}
impl<'a, 's: 'a> Index<'a, 's> {
    fn only(&self, n: Node<'a, 's>, kind: &str) -> Option<Node<'a, 's>> {
        let id = n.attribute("Id")?;
        if !local(n) || n.attribute("Type") != Some(kind) || self.refs.get(id)?.as_slice() != [n] {
            return None;
        }
        let d = *self.defs.get(id)?;
        (d.attribute("Type") == Some(kind) && active(d)).then_some(d)
    }
}
fn native(n: Node<'_, '_>, tag: &str, id: &str) -> bool {
    n.has_tag_name(tag) && n.attribute("Library") == Some("Ntve") && n.attribute("Id") == Some(id)
}
fn mirror(
    xml: &str,
    code: &str,
    parameter: &str,
    files: &[String],
    effects: &Effects,
) -> Option<(String, Binding)> {
    let (function, arg) = parameter.strip_prefix("auto_")?.rsplit_once("_lp_")?;
    let ident = function.strip_prefix("gf_")?;
    let prefix = format!("auto_{function}_");
    let handle = format!("{prefix}Trigger");
    let callback = format!("{handle}Func");
    if files.iter().any(|s| s.contains(function)) || xml.contains("AB17E00") {
        return None;
    }
    let tree = Syntax::parse(code).ok()?;
    let fns = effects.fragments(&tree).ok()?;
    let cb = fns.iter().find(|f| f.name == callback)?;
    let owner = fns.iter().find(|f| f.name == function)?;
    let view = ScalarText::new(code);
    let start = tree
        .items
        .windows(2)
        .find(|p| p[0].text == "trigger" && p[1].text == handle)?[0]
        .start;
    if start >= owner.start || owner.body.1 >= cb.start || cb.waits.len() != 1 {
        return None;
    }
    let group = view.slice(start, cb.body.1 + 1);
    let body = Syntax::parse(group).ok()?;
    let clean = body.items.iter().map(|t| t.text).collect::<String>();
    let wait = body.calls("Wait").find(|s| s.name == "Wait")?;
    let delay = body.items.get(wait.index + 2)?.text;
    if !delay.parse::<f64>().is_ok_and(|n| n.is_finite() && n > 0.0) {
        return None;
    }
    let expected = format!(
        concat!(
            "trigger{h}=null;actor{p};void{f}(actorlp_{a}){{{p}=lp_{a};",
            "if({h}==null){{{h}=TriggerCreate(\"{cb}\");}}TriggerExecute({h},false,false);}}",
            "bool{cb}(booltestConds,boolrunActions){{actorlp_{a}=UMSW47_CleanupOwner({p});",
            "Wait({delay},c_timeGame);ActorSend(lp_{a},\"Destroy Immediate\");returntrue;}}"
        ),
        h = handle,
        p = parameter,
        f = function,
        a = arg,
        cb = callback,
        delay = delay
    );
    if clean != expected
        || tree.items.iter().filter(|t| t.text == handle).count() != 4
        || tree.items.iter().filter(|t| t.text == callback).count() != 1
        || code.matches(&format!("\"{callback}\"")).count() != 1
    {
        return None;
    }
    let sites = tree
        .calls("UMSW47_ModelAtPoint")
        .filter(|c| {
            c.name == "UMSW47_ModelAtPoint"
                && tree.items.get(c.after).is_some_and(|s| s.text == ";")
        })
        .count();
    if sites == 0 {
        return None;
    }
    let doc = Document::parse(xml).ok()?;
    let root = doc.root_element();
    let top = children(root).find(|n| n.has_tag_name("Root"))?;
    let mut ix = Index {
        defs: HashMap::new(),
        refs: HashMap::new(),
    };
    for n in root.descendants().filter(|n| {
        n.is_element() && local(*n) && !n.ancestors().any(|a| a.has_tag_name("Library"))
    }) {
        let Some(id) = n.attribute("Id") else {
            continue;
        };
        if n.has_tag_name("Element") {
            if ix.defs.insert(id, n).is_some() {
                return None;
            }
        } else {
            ix.refs.entry(id).or_default().push(n);
        }
    }
    let mut candidates = ix.defs.values().copied().filter(|n| {
        n.attribute("Type") == Some("FunctionDef")
            && children(*n).any(|p| p.has_tag_name("Identifier") && p.text() == Some(ident))
    });
    let def = candidates.next()?;
    if candidates.next().is_some() || !active(def) {
        return None;
    }
    let parts = children(def).collect::<Vec<_>>();
    let [_, action, thread, param, first, last] = parts.as_slice() else {
        return None;
    };
    if !action.has_tag_name("FlagAction")
        || !thread.has_tag_name("FlagCreateThread")
        || !param.has_tag_name("Parameter")
        || !first.has_tag_name("FunctionCall")
        || !last.has_tag_name("FunctionCall")
    {
        return None;
    }
    let p_id = param.attribute("Id")?;
    let arg_def = *ix.defs.get(p_id)?;
    if !children(arg_def).any(|n| n.has_tag_name("Identifier") && n.text() == Some(arg))
        || !arg_def
            .descendants()
            .any(|n| n.has_tag_name("Type") && n.attribute("Value") == Some("actor"))
    {
        return None;
    }
    let mut edits: Edits = vec![
        (thread.range(), String::new()),
        (last.range(), String::new()),
    ];
    for (r, id) in [(*first, "00000242"), (*last, "0343B95F")] {
        let node = ix.only(r, "FunctionCall")?;
        let elems = children(node).collect::<Vec<_>>();
        let [f, a, b] = elems.as_slice() else {
            return None;
        };
        if !native(*f, "FunctionDef", id) {
            return None;
        }
        let left = ix.only(*a, "Param")?;
        let right = ix.only(*b, "Param")?;
        if r == *first {
            if !children(left).any(|n| n.has_tag_name("Value") && n.text() == Some(delay))
                || !children(right).any(|n| native(n, "Preset", "00000013"))
            {
                return None;
            }
            edits.push((
                node.range(),
                wrapper(&identity(node).1, &format!("UMSW47_Invoke(lp_{arg});")),
            ));
        } else {
            if !children(left)
                .any(|n| n.has_tag_name("Parameter") && local(n) && n.attribute("Id") == Some(p_id))
                || !children(right)
                    .any(|n| n.has_tag_name("Value") && n.text() == Some("Destroy Immediate"))
            {
                return None;
            }
            edits.push((node.range(), String::new()));
        }
        for n in [left, right] {
            edits.push((n.range(), String::new()));
        }
    }
    let mut producers = 0;
    for link in ix.refs.get(def.attribute("Id")?)? {
        if link.has_tag_name("Item") {
            continue;
        }
        let call = link.parent_element()?;
        if !link.has_tag_name("FunctionDef")
            || call.attribute("Type") != Some("FunctionCall")
            || !active(call)
        {
            return None;
        }
        let [usage] = ix.refs.get(call.attribute("Id")?)?.as_slice() else {
            return None;
        };
        let prev = usage.prev_siblings().skip(1).find(|n| n.is_element())?;
        let make = ix.only(prev, "FunctionCall")?;
        let mut parts = children(make);
        let creator = parts.next()?;
        if !native(creator, "FunctionDef", "9E360BAC") || !active(*usage) || !active(prev) {
            return None;
        }
        let args = parts
            .filter(|n| n.has_tag_name("Parameter"))
            .collect::<Vec<_>>();
        if args.len() != 2 {
            return None;
        }
        for (reference, (old, new)) in args
            .iter()
            .zip([("A7166B24", "AB17E003"), ("0E947D4B", "AB17E004")])
        {
            let slot = ix.only(*reference, "Param")?;
            let key = children(slot).next()?;
            if !native(key, "ParameterDef", old) {
                return None;
            }
            edits.push((
                key.range(),
                format!(r#"<ParameterDef Type="ParamDef" Id="{new}"/>"#),
            ));
        }
        let receiver = children(call)
            .filter(|n| n.has_tag_name("Parameter"))
            .collect::<Vec<_>>();
        let [r] = receiver.as_slice() else {
            return None;
        };
        let recv = ix.only(*r, "Param")?;
        let last = children(recv).find(|n| n.has_tag_name("FunctionCall"))?;
        let getter = ix.only(last, "FunctionCall")?;
        if !native(children(getter).next()?, "FunctionDef", "0F696993") {
            return None;
        }
        edits.push((
            creator.range(),
            r#"<FunctionDef Type="FunctionDef" Id="AB17E002"/>"#.into(),
        ));
        producers += 1;
    }
    if producers != sites {
        return None;
    }
    let at = children(top).next()?.range().start;
    edits.push((
        at..at,
        r#"<Item Type="CustomScript" Id="AB17E001"/><Item Type="FunctionDef" Id="AB17E002"/>"#
            .into(),
    ));
    let at = children(root).last()?.range().end;
    let script = format!(
        "{}\n{}",
        TEMPLATE,
        group.replacen(&format!("void {function}"), "void UMSW47_Invoke", 1)
    );
    if !script.contains("void UMSW47_Invoke") {
        return None;
    }
    let additions = format!(
        r#"
    <Element Type="CustomScript" Id="AB17E001">{}</Element>
    <Element Type="FunctionDef" Id="AB17E002"><Identifier>UMSW47Place</Identifier><FlagAction/><Parameter Type="ParamDef" Id="AB17E003"/><Parameter Type="ParamDef" Id="AB17E004"/><FunctionCall Type="FunctionCall" Id="AB17E005"/></Element>
    <Element Type="ParamDef" Id="AB17E003"><Identifier>asset</Identifier><ParameterType><Type Value="gamelink"/><GameType Value="Model"/></ParameterType></Element>
    <Element Type="ParamDef" Id="AB17E004"><Identifier>position</Identifier><ParameterType><Type Value="point"/></ParameterType></Element>
    {}"#,
        script_code(&script),
        wrapper("AB17E005", "UMSW47_ModelAtPoint(lp_asset,lp_position);")
    );
    edits.push((at..at, additions));
    Some((
        splice(xml, edits).ok()?,
        Binding {
            callback,
            parameter: parameter.to_string(),
            sites,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    const CODE: &str = r#"
trigger auto_gf_Hide_Trigger=null;
actor auto_gf_Hide_lp_item;
void gf_Hide(actor lp_item){
    auto_gf_Hide_lp_item=lp_item;
    if(auto_gf_Hide_Trigger==null){auto_gf_Hide_Trigger=TriggerCreate("auto_gf_Hide_TriggerFunc");}
    TriggerExecute(auto_gf_Hide_Trigger,false,false);
}
bool auto_gf_Hide_TriggerFunc(bool testConds,bool runActions){
    actor lp_item=UMSW47_CleanupOwner(auto_gf_Hide_lp_item);
    Wait(4.0,c_timeGame);
    ActorSend(lp_item,"Destroy Immediate");
    return true;
}
void Play(){UMSW47_ModelAtPoint("MyModel",lv_point);gf_Hide(libNtve_gf_ActorLastCreated());}
"#;
    const XML: &str = r#"<TriggerData>
<Root><Item Type="FunctionDef" Id="A"/></Root>
<Element Type="FunctionDef" Id="A"><Identifier>Hide</Identifier><FlagAction/><FlagCreateThread/><Parameter Type="ParamDef" Id="B"/><FunctionCall Type="FunctionCall" Id="C"/><FunctionCall Type="FunctionCall" Id="D"/></Element>
<Element Type="ParamDef" Id="B"><Identifier>item</Identifier><ParameterType><Type Value="actor"/></ParameterType></Element>
<Element Type="FunctionCall" Id="C"><FunctionDef Type="FunctionDef" Library="Ntve" Id="00000242"/><Parameter Type="Param" Id="E"/><Parameter Type="Param" Id="F"/></Element>
<Element Type="Param" Id="E"><Value>4.0</Value></Element>
<Element Type="Param" Id="F"><Preset Library="Ntve" Id="00000013"/></Element>
<Element Type="FunctionCall" Id="D"><FunctionDef Type="FunctionDef" Library="Ntve" Id="0343B95F"/><Parameter Type="Param" Id="G"/><Parameter Type="Param" Id="H"/></Element>
<Element Type="Param" Id="G"><Parameter Type="ParamDef" Id="B"/></Element>
<Element Type="Param" Id="H"><Value>Destroy Immediate</Value></Element>
<Element Type="Trigger" Id="T"><Action Type="FunctionCall" Id="I"/><Action Type="FunctionCall" Id="J"/></Element>
<Element Type="FunctionCall" Id="I"><FunctionDef Type="FunctionDef" Library="Ntve" Id="9E360BAC"/><Parameter Type="Param" Id="K"/><Parameter Type="Param" Id="L"/></Element>
<Element Type="Param" Id="K"><ParameterDef Library="Ntve" Id="A7166B24"/><Value>MyModel</Value></Element>
<Element Type="Param" Id="L"><ParameterDef Library="Ntve" Id="0E947D4B"/><Variable Type="Variable" Id="V"/></Element>
<Element Type="FunctionCall" Id="J"><FunctionDef Type="FunctionDef" Id="A"/><Parameter Type="Param" Id="M"/></Element>
<Element Type="Param" Id="M"><ParameterDef Type="ParamDef" Id="B"/><FunctionCall Type="FunctionCall" Id="N"/></Element>
<Element Type="FunctionCall" Id="N"><FunctionDef Type="FunctionDef" Library="Ntve" Id="0F696993"/></Element>
</TriggerData>"#;
    #[test]
    fn delayed_actor_requires_exclusive_matching_editor_actions() {
        let effects = Effects::catalog();
        let process =
            |xml: &str, code: &str| mirror(xml, code, "auto_gf_Hide_lp_item", &[], &effects);
        let (doc, proof) = process(XML, CODE).unwrap();
        assert_eq!(proof.sites, 1);
        assert!(doc.contains("UMSW47_Invoke(lp_item);"));
        assert!(doc.contains("UMSW47_ModelAtPoint(lp_asset,lp_position);"));
        assert!(!doc.contains("FlagCreateThread"));
        assert!(doc.contains("<Value>MyModel</Value>"));
        assert!(doc.contains("auto_gf_Hide_TriggerFunc"));
        Document::parse(&doc).unwrap();
        for xml in [
            XML.replace("4.0", "9.0"),
            XML.replace("Destroy Immediate", "Hide"),
            XML.replace("9E360BAC", "Other"),
            XML.replace("00000013", "Other"),
            XML.replace("0F696993", "Other"),
            XML.replace("<FlagCreateThread/>", ""),
            XML.replace("<Action Type=\"FunctionCall\" Id=\"I\"/>", ""),
            XML.replace(
                "</TriggerData>",
                "<Action Type=\"FunctionCall\" Id=\"C\"/></TriggerData>",
            ),
            XML.replace("A7166B24", "AB17E001"),
        ] {
            assert!(process(&xml, CODE).is_none());
        }
        for code in [
            CODE.replace("c_timeGame", "c_timeReal"),
            CODE.replace("false,false", "true,true"),
            CODE.replace("return true;", "Bonus();return true;"),
            format!("{CODE} void Run(){{TriggerExecute(auto_gf_Hide_Trigger,false,false);}}"),
        ] {
            assert!(process(XML, &code).is_none());
        }
    }
}
