//! Conditional roster. A single optional dropdown precedes the same published
//! button in both alternatives. The bank stores the branch outcome, not the
//! expression that originally chose it. Never replay a map helper on load.
use super::{at, kind, single, words, BTreeMap, Layout, Member, Names, Token, Value};

fn common(name: &str) -> bool {
    kind(name).is_some()
        || matches!(
            name,
            "DialogLastCreated"
                | "DialogControlLastCreated"
                | "StringToText"
                | "StringExternal"
                | "IntToText"
                | "Color"
                | "ColorWithAlpha"
                | "PlayerGroupAll"
                | "libNtve_gf_SetDialogItemImage"
                | "libNtve_gf_SetDialogItemImageType"
                | "libNtve_gf_SetDialogItemStyle"
                | "DialogControlSetVisible"
        )
}

fn stock(tree: &Value, imports: &Names, name: &str) -> bool {
    !imports.contains(name)
        && tree["functions"]
            .as_array()
            .is_some_and(|fs| fs.iter().all(|f| f[2] != name))
}

fn writes_counter(t: &[Token<'_>], axis: &str) -> bool {
    if t.windows(3).any(|p| {
        p[0].text == axis
            && matches!(p[1].text, "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^")
            && p[2].text == "="
    }) {
        return true;
    }
    t.windows(2).any(|p| {
        p[0].text == axis
            && matches!(
                p[1].text,
                "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "++" | "--"
            )
            || p[1].text == axis && matches!(p[0].text, "++" | "--")
    })
}

// An earlier sibling can precede this window within the same bounded loop,
// provided nothing can branch, yield or alter the proven loop induction.
pub(super) fn prior(
    t: &[Token<'_>],
    tree: &Value,
    start: usize,
    end: usize,
    axis: &str,
    imports: &Names,
) -> Option<()> {
    let block = t.get(start..end)?;
    if writes_counter(block, axis)
        || block.iter().any(|v| {
            matches!(
                v.text,
                "{" | "}"
                    | "?"
                    | "if"
                    | "switch"
                    | "break"
                    | "continue"
                    | "return"
                    | "do"
                    | "for"
                    | "while"
            )
        })
    {
        return None;
    }
    for call in tree["calls"].as_array()? {
        let pos = call[0].as_u64()? as usize;
        if pos < t[start].start || pos >= t[end].start {
            continue;
        }
        let name = call[3].as_str()?;
        if !stock(tree, imports, name)
            || !(common(name) || pos == t[start].start && name == "DialogCreate")
        {
            return None;
        }
    }
    Some(())
}

// A private helper is allowed only if its complete body reduces to a
// null-guarded visibility, enabled or selection operation. Never infer
// semantics from the author's name. The result is the handle's argument.
fn helper(t: &[Token<'_>], tree: &Value, name: &str, imports: &Names) -> Option<usize> {
    if imports.contains(name) {
        return None;
    }
    let mut defs = tree["functions"]
        .as_array()?
        .iter()
        .filter(|v| v[2] == name);
    let def = defs.next()?;
    if defs.next().is_some() {
        return None;
    }
    let i = at(t, &def[0])?;
    let end = def[1].as_u64()? as usize;
    let body = words(t.get(i..t.partition_point(|v| v.start < end))?);
    let a = t.get(i + 3)?.text;
    let b = t.get(i + 6)?.text;
    let c = t.get(i + 9)?.text;
    // The trigger editor can combine identical validity predicates.
    let guards = |arg: &str| {
        let valid = format!("{arg}!=c_invalidDialogControlId");
        [
            format!("if({valid})"),
            format!("if(({valid}))"),
            format!("if(({valid})&&({valid}))"),
        ]
    };
    for op in ["DialogControlSetVisible", "DialogControlSetEnabled"] {
        let signature = format!("{name}(bool{a},int{b},playergroup{c})");
        if stock(tree, imports, op)
            && guards(b)
                .iter()
                .any(|guard| body == format!("{signature}{{{guard}{{{op}({b},{c},{a});}}}}"))
        {
            return Some(1);
        }
    }
    let signature = format!("{name}(int{a},int{b})");
    let getter = format!("returnDialogControlGetSelectedItem({a},{b});");
    if stock(tree, imports, "DialogControlGetSelectedItem")
        && guards(a)
            .iter()
            .any(|guard| body == format!("{signature}{{{guard}{{{getter}}}else{{return0;}}}}"))
    {
        return Some(0);
    }
    None
}

// A null assignment that merely occurs earlier in the file is insufficient:
// it must belong to a uniquely invoked global initializer.
fn initializer(t: &[Token<'_>], tree: &Value, pos: usize) -> Option<()> {
    let functions = tree["functions"].as_array()?;
    let (index, f) = functions.iter().enumerate().find(|(_, f)| {
        f[0].as_u64().is_some_and(|s| s < pos as u64)
            && f[1].as_u64().is_some_and(|e| e > pos as u64)
    })?;
    let name = f[2].as_str()?;
    let mut calls = tree["calls"].as_array()?.iter().filter(|v| v[3] == name);
    let call = calls.next()?;
    let caller = call[2].as_u64()? as usize;
    if caller == index
        || calls.next().is_some()
        || call[4] != 0
        || functions.get(caller)?[2] != "InitMap"
    {
        return None;
    }
    let quoted = format!("\"{name}\"");
    if t.iter().any(|v| v.text == quoted) || t.iter().filter(|v| v.text == name).count() != 2 {
        return None;
    }
    Some(())
}

fn uses(t: &[Token<'_>], tree: &Value, path: &str, publish: usize, imports: &Names) -> Option<()> {
    let (root, field) = path.strip_suffix("[i0]")?.split_once('.')?;
    if field.contains('.') || imports.contains(root) {
        return None;
    }
    let mut sentinels = 0;
    for (i, _) in t.iter().enumerate().filter(|(_, v)| v.text == root) {
        if t.get(i + 1)?.text == ";" && i > 0 && !matches!(t[i - 1].text, "=" | "return") {
            continue;
        }
        if t.get(i + 1)?.text != "." {
            return None;
        }
        if t.get(i + 2)?.text != field {
            continue;
        }
        if t.get(i + 3)?.text != "[" || t.get(i + 5)?.text != "]" {
            return None;
        }
        let k = i + 6;
        if t.get(k)?.text == "=" {
            if k + 1 == publish {
                continue;
            }
            if i >= publish || words(t.get(k..k + 3)?) != "=c_invalidDialogControlId;" {
                return None;
            }
            initializer(t, tree, t[i].start)?;
            sentinels += 1;
            continue;
        }
        if t.get(k)?.text != "," {
            return None;
        }
        let (call, n) = match t.get(i.checked_sub(1)?)?.text {
            "(" => (i.checked_sub(2)?, 0),
            "," if i >= 4 && matches!(t[i - 2].text, "false" | "true") && t[i - 3].text == "(" => {
                (i - 4, 1)
            }
            _ => return None,
        };
        if helper(t, tree, t[call].text, imports)? != n {
            return None;
        }
    }
    (sentinels <= 1).then_some(())
}

#[test]
fn guarded_private_reader_must_not_change_the_list() {
    let source="int Inspect(int id,int p) { if ((id!=c_invalidDialogControlId) && (id!=c_invalidDialogControlId)) {return DialogControlGetSelectedItem(id,p);} else { return 0; } }";
    let check = |src: &str| {
        let syntax = super::Syntax::parse(src).unwrap();
        let tree = serde_json::json!({"functions":[[4,src.len(),"Inspect"]]});
        helper(&syntax.items, &tree, "Inspect", &Names::default())
    };
    assert_eq!(check(source), Some(0));
    assert_eq!(
        check(&source.replace("return DialogControl", "Touch(id); return DialogControl")),
        None
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn recover(
    t: &[Token<'_>],
    tree: &Value,
    path: &str,
    width: usize,
    axis: &str,
    start: usize,
    end: usize,
    origin: usize,
    mut expected: BTreeMap<String, (String, usize)>,
    imports: &Names,
) -> Option<Layout> {
    let w = &tree["widgets"];
    let tail = t.get(start..end)?;
    if writes_counter(tail, axis)
        || tail.iter().any(|v| {
            matches!(
                v.text,
                "?" | "for" | "switch" | "break" | "return" | "continue" | "do"
            )
        })
    {
        return None;
    }
    // One if/else containing a row loop. The optional final setter block
    // must not contain any constructor. No hidden exits from the recipe.
    let mut blocks = tail
        .iter()
        .enumerate()
        .filter(|(_, v)| matches!(v.text, "if" | "else" | "while" | "{" | "}"))
        .map(|(i, v)| (i + start, v.text))
        .collect::<Vec<_>>();
    let trailing = if blocks.len() == 12 {
        let [(p, "if"), (_, "{"), (last, "}")] = blocks[9..] else {
            return None;
        };
        blocks.truncate(9);
        Some((p, last))
    } else {
        None
    };
    let [(cond, "if"), (yes, "{"), (test, "while"), (rows, "{"), (done, "}"), (exit, "}"), (alt, "else"), (no, "{"), (join, "}")] =
        blocks[..]
    else {
        return None;
    };
    if exit + 1 != alt
        || alt + 1 != no
        || !words(&t[test..rows]).starts_with("while((StringWord(")
        || ![yes, rows, no]
            .iter()
            .all(|&k| k == no || t[k - 1].text == ")")
        || t[cond..yes].iter().any(|v| v.text == ";")
        || t[test..rows].iter().any(|v| v.text == ";")
    {
        return None;
    }
    let mut children: Vec<Member> = vec![];
    let mut list = None;
    let mut button = None;
    let mut published = BTreeMap::<String, usize>::new();
    let mut adds = 0;
    for call in tree["calls"].as_array()? {
        let pos = call[0].as_u64()? as usize;
        if pos < t[start].start || pos >= t[end].start {
            continue;
        }
        let i = at(t, &call[0])?;
        let name = call[3].as_str()?;
        if !stock(tree, imports, name) {
            if trailing.is_some_and(|(p, last)| p < i && i < last)
                && helper(t, tree, name, imports)? == 1
            {
                continue;
            }
            return None;
        }
        if name == "DialogControlCreate" || kind(name).is_some() {
            // A constructor immediately following the proven branch join or
            // a closed setter-only block is unconditional. No arbitrary '}'.
            let after_join = i == join + 1 || trailing.is_some_and(|(_, last)| i == last + 1);
            if (!after_join && !matches!(t[i - 1].text, ";" | "{"))
                || words(t.get(i + 1..i + 6)?) != "(DialogLastCreated(),"
            {
                return None;
            }
            let ty = if name == "DialogControlCreate" {
                if i != yes + 1 || words(t.get(i + 6..i + 9)?) != "c_triggerControlTypePulldown);" {
                    return None;
                }
                "Pulldown"
            } else {
                kind(name)?
            };
            if i > cond && i < join {
                match ty {
                    "Pulldown" => {}
                    "Button" if (i > done && i < exit) || (i > no && i < join) => {}
                    _ => return None,
                }
            }
            if trailing.is_some_and(|(p, last)| p < i && i < last) {
                return None;
            }
            children.push(Member {
                kind: ty,
                path: None,
                repeated: false,
                alternate: i > no && i < join,
            });
        } else if name == "DialogLastCreated" {
            if t[i - 2].text != "DialogControlCreate" && kind(t[i - 2].text).is_none() {
                return None;
            }
        } else if name == "DialogControlLastCreated" {
            let last = children.last_mut()?;
            if t[i - 1].text != "=" {
                if t[i - 1].text != "(" || t.get(i + 3)?.text != "," {
                    return None;
                }
                continue;
            }
            let mut rows = w["assignmentAxes"]
                .as_array()?
                .iter()
                .filter(|r| r[2] == pos);
            let dest = rows.next()?;
            if rows.next().is_some() || dest[1] != serde_json::json!([axis]) || last.path.is_some()
            {
                return None;
            }
            let family = dest[0].as_str()?;
            let key = family.replace("[]", "[i0]");
            let first = t[..i]
                .iter()
                .rposition(|v| matches!(v.text, ";" | "{" | "}"))?
                + 1;
            if first > i - 1
                || words(&t[first..i - 1]) != family.replace("[]", &format!("[{axis}]"))
            {
                return None;
            }
            if last.kind == "Pulldown" {
                if i >= test
                    || list.is_some()
                    || single(w, "widgetOwners", family)?[2] != format!("#{origin}")
                    || ["destroyed", "invalidWrites"].iter().any(|k| {
                        w[*k]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|v| v == family))
                    })
                    || ["widgetRetirements", "unprovenGetters"].iter().any(|k| {
                        w[*k]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|v| v[0] == family))
                    })
                {
                    return None;
                }
                uses(t, tree, &key, i, imports)?;
                list = Some(key.clone());
            } else if last.alternate {
                if i >= join || button.as_ref() != Some(&key) {
                    return None;
                }
            } else {
                let (ty, n) = expected.remove(&key)?;
                if ty != format!("c_triggerControlType{}", last.kind) || n != width {
                    return None;
                }
                if i > done && i < exit {
                    button = Some(key.clone());
                }
            }
            *published.entry(family.into()).or_default() += 1;
            last.path = Some(key);
        } else if name == "DialogControlAddItem" {
            if !(i > rows && i < done) || t.get(i + 2)?.text != "DialogControlLastCreated" {
                return None;
            }
            adds += 1;
        } else if !(common(name)
            || matches!(
                name,
                "StringWord"
                    | "DialogControlSelectItem"
                    | "DialogControlSetSize"
                    | "DialogControlSetPosition"
                    | "DialogControlSetEnabled"
                    | "libNtve_gf_SetDialogItemText"
            ))
        {
            return None;
        }
    }
    for (key, n) in published {
        if w["assignmentAxes"]
            .as_array()?
            .iter()
            .filter(|v| v[0] == key)
            .count()
            != n
        {
            return None;
        }
    }
    let alternate = children.iter().position(|m| m.alternate)?;
    if list.is_none()
        || button.is_none()
        || adds != 1
        || children.len() > 128
        || !expected.is_empty()
        || children.iter().filter(|v| v.alternate).count() != 1
        || children[alternate].path != button
        || alternate < 2
        || children[alternate - 1].path != button
        || children[alternate - 2].path != list
        || !children.iter().any(|v| v.path.is_none())
    {
        return None;
    }
    Some(Layout {
        owner: path.to_owned(),
        width,
        axis: Some(axis.into()),
        repeat: None,
        children,
        markers: vec![],
        helper: None,
        seats: None,
        in_script: false,
    })
}
