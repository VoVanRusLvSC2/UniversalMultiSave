//! A later DialogCreate only replaces the window cursor. End a roster
//! early only when all paths also replace the last control before reading
//! it. The next window's recipe is never included in the old one.
use super::{at, kind, words, Names, Syntax, Token, Value};

pub(super) fn stock(tree: &Value, imports: &Names, name: &str) -> bool {
    !imports.contains(name)
        && tree["functions"]
            .as_array()
            .is_some_and(|fs| fs.iter().all(|f| f[2] != name))
}

fn definition(
    t: &[Token<'_>],
    tree: &Value,
    imports: &Names,
    name: &str,
) -> Option<(usize, usize)> {
    if imports.contains(name) {
        return None;
    }
    let mut defs = tree["functions"]
        .as_array()?
        .iter()
        .filter(|f| f[2] == name);
    let def = defs.next()?;
    let end = def[1].as_u64()? as usize;
    let begin = at(t, &def[0])?;
    defs.next()
        .is_none()
        .then_some((begin, t.partition_point(|v| v.start < end)))
}

// Find the next publication and require a literal, non-suspending creation.
fn window(s: &Syntax<'_>, start: usize, tree: &Value, imports: &Names) -> Option<(String, usize)> {
    let t = &s.items;
    if t.get(start)?.text != "DialogCreate"
        || t.get(start + 1)?.text != "("
        || !stock(tree, imports, "DialogCreate")
        || !stock(tree, imports, "DialogLastCreated")
    {
        return None;
    }
    let close = s.closing_token(start + 1)?;
    let args = t.get(start + 2..close)?;
    if args.iter().filter(|x| x.text == ",").count() != 5
        || args.iter().any(|x| {
            !matches!(x.text, "," | "-" | "true" | "false")
                && !x.text.starts_with("c_")
                && x.text.parse::<u32>().is_err()
        })
        || t.get(close + 1)?.text != ";"
    {
        return None;
    }
    let lhs = close + 2;
    let eq = lhs + t.get(lhs..)?.iter().take(7).position(|v| v.text == "=")?;
    let dest = t.get(lhs..eq)?;
    if !matches!(dest.len(), 1 | 3 | 4 | 6)
        || dest
            .iter()
            .any(|v| !matches!(v.text, "." | "[" | "]") && v.kind != ums_galaxy::Kind::Name)
        || words(t.get(eq..eq + 5)?) != "=DialogLastCreated();"
    {
        return None;
    }
    Some((words(dest), eq + 5))
}

fn first_child(
    s: &Syntax<'_>,
    tree: &Value,
    imports: &Names,
    start: usize,
    owner: &str,
) -> Option<()> {
    let t = &s.items;
    let maker = t.get(start)?.text;
    kind(maker)?;
    if !stock(tree, imports, maker) || t.get(start + 1)?.text != "(" {
        return None;
    }
    let end = s.closing_token(start + 1)?;
    let args = t.get(start + 2..end)?;
    let n = args.iter().position(|v| v.text == ",")?;
    if words(&args[..n]) != owner || t.get(end + 1)?.text != ";" {
        return None;
    }
    for pair in args[n..].windows(2) {
        let op = pair[0].text;
        if pair[1].text == "("
            && (!matches!(
                op,
                "StringExternal" | "StringToText" | "Color" | "ColorWithAlpha"
            ) || !stock(tree, imports, op))
        {
            return None;
        }
    }
    Some(())
}

// A private helper may populate the new dialog. Before its first child it
// may declare locals and assign literal values, but cannot call or branch.
pub(super) fn adjacent(
    s: &Syntax<'_>,
    tree: &Value,
    imports: &Names,
    next: usize,
    axis: &str,
) -> Option<()> {
    let t = &s.items;
    let (owner, call) = window(s, next, tree, imports)?;
    let name = t.get(call)?.text;
    if kind(name).is_some() {
        return first_child(s, tree, imports, call, "DialogLastCreated()");
    }
    if t.get(call + 1)?.text != "(" || !owner.ends_with(&format!("[{axis}]")) {
        return None;
    }
    let end = s.closing_token(call + 1)? + 2;
    if words(t.get(call..end)?) != format!("{name}({owner},{axis});") {
        return None;
    }
    let (begin, finish) = definition(t, tree, imports, name)?;
    let host = t.get(begin + 3)?.text;
    let slot = t.get(begin + 6)?.text;
    if t.get(begin.checked_sub(1)?)?.text != "void"
        || words(t.get(begin..begin + 9)?) != format!("{name}(int{host},int{slot}){{")
    {
        return None;
    }
    let mut i = begin + 9;
    while i < finish && kind(t[i].text).is_none() {
        let stop = i + t[i..finish].iter().position(|v| v.text == ";")?;
        let statement = t[i..stop].iter().map(|v| v.text).collect::<Vec<_>>();
        match statement.as_slice() {
            ["int" | "text" | "string" | "fixed", id] if *id != host && *id != slot => (),
            ["const", "int", id, "=", value] | [id, "=", value]
                if *id != host && *id != slot && value.parse::<i32>().is_ok() =>
            {
                ()
            }
            _ => return None,
        }
        i = stop + 1;
    }
    first_child(s, tree, imports, i, host)
}

// The player loop may be empty. Check the first child of both the loop
// body and its fall-through before excluding the player iteration prefix.
pub(super) fn before_players(
    s: &Syntax<'_>,
    tree: &Value,
    imports: &Names,
    begin: usize,
    next: usize,
) -> Option<usize> {
    let t = &s.items;
    let test = begin
        + t.get(begin..next)?
            .iter()
            .rposition(|v| v.text == "while")?;
    let start = test.checked_sub(11)?;
    if start <= begin || t[start - 1].text != "}" || !stock(tree, imports, "PlayerGroupNextPlayer")
    {
        return None;
    }
    let group = t[start].text;
    let helper = t[start + 2].text;
    let seat = t[start + 6].text;
    if group==seat || words(t.get(start..next)?)!=format!(
        "{group}={helper}();{seat}=-1;while(true){{{seat}=PlayerGroupNextPlayer({group},{seat});if({seat}<0){{break;}}"
    ) {
        return None;
    }
    let (lo, hi) = definition(t, tree, imports, helper)?;
    let getter = t.get(lo..hi)?.iter().map(|v| v.text).collect::<Vec<_>>();
    if t.get(lo.checked_sub(1)?)?.text != "playergroup"
        || !matches!(
            getter.as_slice(),
            [_, "(", ")", "{", "return", _, ";", "}"]
                | [_, "(", ")", "{", "return", _, ".", _, ";", "}"]
        )
    {
        return None;
    }
    let exit = s.closing_token(test + 4)? + 1;
    for site in [next, exit] {
        let (_, child) = window(s, site, tree, imports)?;
        first_child(s, tree, imports, child, "DialogLastCreated()")?;
    }
    Some(start)
}
