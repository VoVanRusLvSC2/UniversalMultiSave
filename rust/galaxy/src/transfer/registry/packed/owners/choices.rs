//! A native pulldown may be absent in one branch. Require both the typed
//! receipt and the operations in its actual parent's ordered function.
use super::{binding_key, definition, endpoints, key, lex, Inventory};
use std::collections::BTreeSet;

const KIND: &str = "c_triggerControlTypePulldown";

pub(super) fn claimed(rows: &[String], child: &str, parent: &str, kind: &str) -> bool {
    if kind != KIND || child == parent || child.ends_with("[i0]") != parent.ends_with("[i0]") {
        return false;
    }
    let receipt = format!("ChoiceLayers51\tControl\t{child}\t{parent}");
    let owner = format!("OrderedWindow50\tDialog\t{parent}\t");
    let verdict = format!("Supported\tControl\t{child}\tConditional stock list.");
    rows.iter().filter(|r| **r == receipt).count() == 1
        && rows.iter().filter(|r| r.starts_with(&owner)).count() == 1
        && rows.iter().filter(|r| r.starts_with(&verdict)).count() == 1
}

fn once(body: &[&str], code: &str) -> Result<usize, String> {
    let snippet = lex(code)?;
    let mut positions = body
        .windows(snippet.len())
        .enumerate()
        .filter_map(|(i, w)| (w == snippet).then_some(i));
    match (positions.next(), positions.next()) {
        (Some(i), None) => Ok(i),
        _ => Err(format!(
            "Missing or duplicate conditional list operation: {code}"
        )),
    }
}

fn operations(body: &[&str], child: &str, parent: &str) -> Result<(), String> {
    let field = child.replace("[i0]", "[umsOrderedIndex]");
    let owner = parent.replace("[i0]", "[umsOrderedIndex]");
    let mut address = format!("\"{}\"", binding_key(child, "Control"));
    if child.ends_with("[i0]") {
        address.push_str(r#"+"_"+IntToString(umsOrderedIndex)"#);
    }
    let reset = once(body, &format!("if (!UMSF51_ClearLayer({owner},{address},{field},false)) {{ return false; }} {field}=c_invalidDialogControlId;"))?;
    let capture = once(
        body,
        &format!(
            r#"UMS_SaveInt({address}+"Choice51",2); UMSF50_ListCapture({address},{field},{KIND});"#
        ),
    )?;
    let absent = once(
        body,
        &format!(r#"else {{UMS_SaveInt({address}+"Choice51",1);}}"#),
    )?;
    let replay = once(
        body,
        &format!(r#"umsOrderedLive=umsChoiceParent && UMS_LoadInt({address}+"Raw48")=={KIND}+2;"#),
    )?;
    let call = once(body, &format!("if (!UMSF50_OrderedChild(umsOrderedPass,{owner},umsOrderedLive,{address},{field},{KIND},false)) {{ return false; }}"))?;
    let restore = once(body, "umsOrderedLive=umsChoiceParent;")?;
    if !(reset < capture && capture < absent && absent < replay && replay < call && call < restore)
    {
        return Err(format!("Out-of-order conditional list {child}"));
    }
    Ok(())
}

pub(super) fn verify(words: &[&str], rows: &[String], inventory: &Inventory) -> Result<(), String> {
    let mut receipts = rows
        .iter()
        .filter(|r| r.starts_with("ChoiceLayers51\t"))
        .peekable();
    if receipts.peek().is_none() {
        return if words.contains(&"UMSF51_ClearLayer") {
            Err("Unreported conditional layer reset".into())
        } else {
            Ok(())
        };
    }
    let ends = endpoints(words)?;
    let mut owners = BTreeSet::new();
    for row in receipts {
        let cols = row.split('\t').collect::<Vec<_>>();
        let [_, "Control", child, parent] = cols.as_slice() else {
            return Err("Malformed conditional list receipt".into());
        };
        let paired = inventory
            .raw
            .get(&key(child, "Control"))
            .is_some_and(|(path, host, kind)| path == child && host == parent && kind == KIND);
        if !paired || !owners.insert(*parent) || !claimed(rows, child, parent, KIND) {
            return Err(format!("Invalid conditional list owner {child}"));
        }
        let name = format!("UMSF50_Ordered{}", binding_key(parent, "Dialog"));
        let body = definition(words, &ends, &name)
            .ok_or_else(|| format!("Missing conditional owner {parent}"))?;
        operations(body, child, parent)?;
    }
    Ok(())
}

#[test]
fn list_type_requires_matching_unique_owner_and_verdict() {
    let mut rows = vec![
        "ChoiceLayers51\tControl\tlist[i0]\twindow[i0]".to_string(),
        "OrderedWindow50\tDialog\twindow[i0]\t3\t2".into(),
        "Supported\tControl\tlist[i0]\tConditional stock list. Checked".into(),
    ];
    let valid = |r: &[String]| claimed(r, "list[i0]", "window[i0]", KIND);
    assert!(valid(&rows));
    assert!(!valid(&rows[1..]));
    assert!(!valid(&rows[..2]));
    assert!(!claimed(&rows, "list[i0]", "other[i0]", KIND));
    assert!(!claimed(
        &rows,
        "list[i0]",
        "window[i0]",
        "c_triggerControlTypeListBox"
    ));
    rows.push(rows[0].clone());
    assert!(!valid(&rows));
}
