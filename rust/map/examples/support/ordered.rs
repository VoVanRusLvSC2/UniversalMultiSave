//! Match an ordered-window receipt to a live, addressed family in the
//! delivered script. A helper definition alone is not evidence of replay.
use super::{invalid, io, phases::stream};
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::keys::binding_key;

pub(super) fn once(words: &[&str], code: &str) -> io::Result<usize> {
    let snippet = stream(code)?;
    let mut sites = words
        .windows(snippet.len())
        .enumerate()
        .filter(|(_, s)| *s == snippet);
    let Some((at, _)) = sites.next() else {
        return Err(invalid(format!("Missing ordered window operation {code}")));
    };
    if sites.next().is_some() {
        return Err(invalid(format!(
            "Duplicate ordered window operation {code}"
        )));
    }
    Ok(at)
}

/// Branch selection must be captured before the child, then restored to
/// the parent before the rest of the siblings. Check the packed body, not
/// just the existence of the generic list routines.
fn conditional(body: &[&str], owner: &str, path: &str, calls: usize) -> io::Result<()> {
    let field = path.replace("[i0]", "[umsOrderedIndex]");
    let mut key = format!("\"{}\"", binding_key(path, "Control"));
    if path.ends_with("[i0]") {
        key.push_str(r#"+"_"+IntToString(umsOrderedIndex)"#);
    }
    let call = format!(
        "if (!UMSF50_OrderedChild(umsOrderedPass,{owner},umsOrderedLive,{key},{field},c_triggerControlTypePulldown,false)) {{ return false; }}"
    );
    let template = include_str!("../../../../src/ums_scenario/galaxy/ChoiceItem51.galaxy");
    let (begin, end) = template
        .split_once("@call")
        .ok_or_else(|| invalid("Invalid choice template"))?;
    let capture = once(body, &begin.replace("@key", &key).replace("@field", &field))?;
    let child = once(body, &call)?;
    let restore = once(body, end)?;
    let reset = once(body,&format!("if (!UMSF51_ClearLayer({owner},{key},{field},false)) {{ return false; }} {field}=c_invalidDialogControlId;"))?;
    if !(reset < capture && capture < child && child < restore)
        || body.iter().filter(|s| **s == "UMSF51_ClearLayer").count() != calls
    {
        return Err(invalid(
            "Missing reset or inconsistent list branch ordering",
        ));
    }
    Ok(())
}

fn family(
    words: &[&str],
    name: &str,
    path: &str,
    width: usize,
    members: usize,
    choice: Option<&str>,
) -> io::Result<()> {
    for pass in 0..=3 {
        once(words, &format!("if (!{name}({pass})) {{ return false; }}"))?;
    }
    let at = once(words, &format!("bool {name}(int umsOrderedPass) {{"))?;
    let tail = &words[at..];
    let mut depth = 0;
    let end = tail
        .iter()
        .position(|t| match *t {
            "{" => {
                depth += 1;
                false
            }
            "}" => {
                depth -= 1;
                depth == 0
            }
            _ => false,
        })
        .ok_or_else(|| invalid("Unterminated ordered family"))?;
    let body = &tail[..end];
    let key = binding_key(path, "Dialog");
    let axis = if path.ends_with("[i0]") {
        r#"+"_"+IntToString(umsOrderedIndex)"#
    } else {
        ""
    };
    let owner = path.replace("[i0]", "[umsOrderedIndex]");
    once(
        body,
        &format!(
            r#"while(umsOrderedIndex<{width}){{umsOrderedKey="{key}"{axis};umsOrderedLive={owner}>0;"#
        ),
    )?;
    once(
        body,
        &format!("{owner}=UMSF49_ResolveWindow(umsOrderedKey,{owner});"),
    )?;
    once(body, &format!("UMSX_DialogDestroy({owner});"))?;
    let calls = body.iter().filter(|t| **t == "UMSF50_OrderedChild").count();
    if let Some(list) = choice {
        conditional(body, &owner, list, calls)?;
    } else if body.contains(&"umsChoiceParent") {
        return Err(invalid("Unreported conditional child"));
    }
    let prefix = stream("if (!UMSF50_OrderedChild(umsOrderedPass,")?;
    let mut keys = BTreeSet::new();
    if calls < members || body.windows(prefix.len()).filter(|w| *w == prefix).count() != calls {
        return Err(invalid("Incomplete ordered child coverage"));
    }
    for (i, t) in body.iter().enumerate() {
        if *t != "UMSF50_OrderedChild" {
            continue;
        }
        let call = &body[i..];
        let key_start = call
            .iter()
            .position(|t| *t == "umsOrderedLive")
            .ok_or_else(|| invalid("Missing ordered presence"))?;
        let expected = format!("UMSF50_OrderedChild(umsOrderedPass,{owner},umsOrderedLive,");
        if !call.starts_with(&stream(&expected)?) {
            return Err(invalid("Wrong ordered parent"));
        }
        let key = call[key_start + 2..]
            .split(|t| *t == ",")
            .next()
            .unwrap_or_default();
        if key.is_empty() || !keys.insert(key) {
            return Err(invalid("Reused ordered child key"));
        }
    }
    once(
        body,
        &format!(r#"UMS_SaveInt(umsOrderedKey+"Order50",{calls});"#),
    )?;
    once(
        body,
        &format!(r#"UMS_LoadInt(umsOrderedKey+"Order50")!={calls}"#),
    )?;
    Ok(())
}

pub(super) fn verify(words: &[&str], rows: &[String]) -> io::Result<()> {
    let mut choices = BTreeMap::new();
    let mut receipts = BTreeSet::new();
    let mut claims = BTreeMap::new();
    let mut approved = BTreeSet::new();
    for row in rows {
        let c = row.split('\t').collect::<Vec<_>>();
        match c.as_slice() {
            ["ChoiceLayers51", "Control", path, parent] => {
                if choices.insert(*parent, *path).is_some() {
                    return Err(invalid("Duplicate conditional layer"));
                }
            }
            ["ChoiceLayers51", ..] => return Err(invalid("Invalid conditional layer")),
            ["Supported", "Control", path, reason]
                if reason.starts_with("Conditional stock list.") =>
            {
                if !receipts.insert(*path) {
                    return Err(invalid("Duplicate list verdict"));
                }
            }
            ["OrderedWindow50", "Dialog", path, w, n] => {
                let width = w
                    .parse::<usize>()
                    .map_err(|_| invalid("Bad ordered width"))?;
                let count = n
                    .parse::<usize>()
                    .map_err(|_| invalid("Bad ordered count"))?;
                if !(1..=64).contains(&width)
                    || count == 0
                    || claims.insert(*path, (width, count)).is_some()
                {
                    return Err(invalid("Invalid ordered window claim"));
                }
            }
            ["OrderedWindow50", ..] => return Err(invalid("Invalid ordered window row")),
            ["Supported", "Dialog", path, reason]
                if reason.starts_with("Ordered stock roster.") =>
            {
                if !approved.insert(*path) {
                    return Err(invalid("Duplicate ordered verdict"));
                }
            }
            _ => {}
        }
    }
    if claims.keys().copied().ne(approved) {
        return Err(invalid("Unpaired ordered window receipt"));
    }
    let mut handlers = BTreeSet::new();
    for (path, (width, count)) in claims {
        let name = format!("UMSF50_Ordered{}", binding_key(path, "Dialog"));
        let list = choices.remove(path);
        if list.is_some_and(|p| !receipts.remove(p)) {
            return Err(invalid("Missing conditional verdict"));
        }
        family(words, &name, path, width, count, list)?;
        handlers.insert(name);
    }
    if !choices.is_empty() || !receipts.is_empty() {
        return Err(invalid("Unowned conditional layer"));
    }
    let helper = "UMSF50_OrderedChild";
    if !handlers.is_empty() || rows.iter().any(|r| r.starts_with("PlayerRows54\tDialog\t")) {
        handlers.insert(helper.to_owned());
    }
    let actual = words
        .iter()
        .filter(|t| t.starts_with("UMSF50_Ordered"))
        .copied()
        .collect::<BTreeSet<_>>();
    if actual.into_iter().ne(handlers.iter().map(String::as_str)) {
        return Err(invalid("Unreported ordered window helper"));
    }
    Ok(())
}

#[test]
fn rejects_partial_installation_and_child_aliases() {
    let path = "panels[i0]";
    let rows = vec![
        format!("Supported\tDialog\t{path}\tOrdered stock roster. Test"),
        format!("OrderedWindow50\tDialog\t{path}\t3\t2"),
    ];
    let key = binding_key(path, "Dialog");
    let child = |id| {
        format!(
            r#"if(!UMSF50_OrderedChild(umsOrderedPass,panels[umsOrderedIndex],umsOrderedLive,umsOrderedKey+"m{id}",0,c_triggerControlTypeImage,true)){{return false;}}"#
        )
    };
    let code = include_str!("../../../../src/ums_scenario/galaxy/OrderedPanel50.galaxy")
        .replace("@width", "3")
        .replace("@count", "2")
        .replace("@key", &key)
        .replace(
            "@address",
            &format!(r#""{key}"+"_"+IntToString(umsOrderedIndex)"#),
        )
        .replace("@owner", "panels[umsOrderedIndex]")
        .replace("@children", &format!("{} {}", child(0), child(1)));
    let mut packed = code;
    for pass in 0..=3 {
        packed += &format!("if(!UMSF50_Ordered{key}({pass})){{return false;}}");
    }
    let check = |s: &str| verify(&stream(s).unwrap(), &rows);
    check(&packed).unwrap();
    for (before, after) in [
        ("m1", "m0"),
        ("(3))", "(2))"),
        ("UMSF49_ResolveWindow", "Other"),
        ("Order50", "Order49"),
        ("umsOrderedIndex<3", "umsOrderedIndex<4"),
        ("umsOrderedPass,panels", "umsOrderedPass,other"),
    ] {
        let damaged = packed.replace(before, after);
        assert!(check(&damaged).is_err(), "missed corruption of {before}");
    }
    assert!(verify(&stream(&packed).unwrap(), &[]).is_err());
}

#[test]
fn branch_receipt_must_match_parent_child_and_reset_order() {
    let path = "choice[i0]";
    let field = "choice[umsOrderedIndex]";
    let key = format!(
        r#""{}"+"_"+IntToString(umsOrderedIndex)"#,
        binding_key(path, "Control")
    );
    let call = format!(
        "if (!UMSF50_OrderedChild(umsOrderedPass,panel,umsOrderedLive,{key},{field},c_triggerControlTypePulldown,false)) {{ return false; }}"
    );
    let reset = format!("if (!UMSF51_ClearLayer(panel,{key},{field},false)) {{ return false; }} {field}=c_invalidDialogControlId;");
    let item = include_str!("../../../../src/ums_scenario/galaxy/ChoiceItem51.galaxy")
        .replace("@field", field)
        .replace("@key", &key)
        .replace("@call", &call);
    let code = format!("{reset} {item}");
    let test = |s: &str| conditional(&stream(s).unwrap(), "panel", path, 1);
    test(&code).unwrap();
    for broken in [
        format!("{item} {reset}"),
        format!("{reset} {code}"),
        code.replace("Choice51", "Other"),
        code.replace("umsOrderedLive=umsChoiceParent;", ""),
        code.replace("umsOrderedPass,panel", "umsOrderedPass,other"),
    ] {
        assert!(test(&broken).is_err());
    }
}
