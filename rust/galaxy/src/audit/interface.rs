//! Report executable UI hookups using the same balanced syntax as the rewriter.
//! Only a complete literal argument identifies a static layout target.
use crate::{calls::Syntax, source::ScalarText, Kind};
use std::collections::BTreeSet;

#[derive(Debug, PartialEq, Eq)]
pub struct Binding {
    pub call: String,
    pub target: Option<String>,
}

#[derive(Default, Debug)]
pub struct Inventory {
    pub globals: BTreeSet<String>,
    pub ai: BTreeSet<String>,
    pub bindings: Vec<Binding>,
}

// Only top-level signatures count. A return expression inside a helper is
// not a declaration, even if it starts a line with two identifiers.
fn signatures<'a>(syntax: &'a Syntax<'_>) -> impl Iterator<Item = usize> + 'a {
    let ts = &syntax.items;
    let mut i = 0;
    std::iter::from_fn(move || {
        while i < ts.len() {
            let at = i;
            i = syntax.closes[at].max(at) + 1;
            if ts[at].text == "("
                && at >= 2
                && ts[at - 1].kind == Kind::Name
                && (ts[at - 2].kind == Kind::Name || matches!(ts[at - 2].text, ">" | "]"))
                && ts.get(i).is_some_and(|t| matches!(t.text, "{" | ";"))
            {
                return Some(at - 1);
            }
        }
        None
    })
}

pub fn declarations(source: &str) -> Result<BTreeSet<String>, String> {
    let syntax = Syntax::parse(source)?;
    Ok(signatures(&syntax)
        .map(|id| syntax.items[id].text.to_owned())
        .collect())
}

pub fn inventory(source: &str) -> Result<Inventory, String> {
    let syntax = Syntax::parse(source)?;
    let ts = &syntax.items;
    let mut result = Inventory::default();
    let mut text = None;
    let declarations: BTreeSet<_> = signatures(&syntax).collect();
    for (i, t) in ts.iter().enumerate() {
        if t.kind != Kind::Name {
            continue;
        }
        let name = t.text;
        if name.starts_with("gv_") && name.len() > 3 {
            result.globals.insert(name.to_owned());
        }
        if ts.get(i + 1).is_some_and(|next| next.text == "(")
            && !declarations.contains(&i)
            && (name.starts_with("AI") && name.len() > 2
                || name.starts_with("lib")
                    && name
                        .split_once("_gf_AI")
                        .is_some_and(|(lib, op)| lib.len() > 3 && !op.is_empty()))
        {
            result.ai.insert(name.to_owned());
        }
    }
    for call in syntax.calls("DialogControl") {
        if !(call.name.starts_with("DialogControlHookup")
            || call.name == "DialogControlCreateFromTemplate")
            || declarations.contains(&call.index)
        {
            continue;
        }
        let last = &ts[call.after - 2];
        let target = (last.kind == Kind::String
            && call.spans.last() == Some(&(last.start, last.end)))
        .then(|| last.text[1..last.text.len() - 1].to_owned());
        let view = text.get_or_insert_with(|| ScalarText::new(source));
        result.bindings.push(Binding {
            call: view.slice(call.start, call.end).to_owned(),
            target,
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_only_complete_static_targets() {
        let source = r#"native int DialogControlHookup(int x, string name);
        // DialogControlHookup(1, "ignored")
        void Start(){ string s = "gv_decoy"; /* ☀ */
        DialogControlHookup(
           Get(gv_ui, 2), "$Panel/OK" /*right*/); DialogControlHookupChild(AIStart(), s + "OK");
        DialogControlCreateFromTemplate(libNtve_gf_AISet(), Get("OK"));
        }"#;
        let found = inventory(source).unwrap();
        assert_eq!(found.globals, BTreeSet::from(["gv_ui".to_owned()]));
        assert_eq!(found.ai.len(), 2);
        assert_eq!(found.bindings.len(), 3);
        assert!(found.bindings[0].call.ends_with("/*right*/)"));
        assert_eq!(found.bindings[0].target.as_deref(), Some("$Panel/OK"));
        assert!(found.bindings[1..].iter().all(|b| b.target.is_none()));
    }

    #[test]
    fn dependencies_exclude_calls_and_comments() {
        let src = "native bool Seen(); bool Check(){\n return Seen();\n}\n// bool Unused();\nint x=Other();";
        assert_eq!(
            declarations(src).unwrap(),
            BTreeSet::from(["Seen".to_owned(), "Check".to_owned()])
        );
        assert!(inventory("void F(){ DialogControlHookup(").is_err());
    }
}
