use super::*;

// Never replay arbitrary actor messages or accept executable text from a save.
pub(super) fn scale(s: &str) -> bool {
    let Some(value) = s.strip_prefix('"').and_then(|v| v.strip_suffix('"')) else {
        return false;
    };
    let mut args = value.split(' ');
    if args.next() != Some("SetScale") {
        return false;
    }
    let mut n = 0;
    for arg in args {
        if !arg.bytes().all(|c| c.is_ascii_digit() || c == b'.')
            || !arg.parse::<f64>().is_ok_and(|v| v.is_finite() && v >= 0.0)
        {
            return false;
        }
        n += 1;
    }
    (1..=4).contains(&n)
}

pub(super) fn record<'a>(w: Words<'a>, at: usize) -> Option<(String, &'a str)> {
    let [base, ".", member, "[", axis, "]"] = w.get(at..at + 6)? else {
        return None;
    };
    if ![base, member, axis].iter().all(|s| identifier(s)) {
        return None;
    }
    Some((format!("{base}.{member}[i0]"), axis))
}

pub(super) fn artwork(p: &Program<'_>, at: usize, owner: &str) -> Option<(char, usize)> {
    let w = p.w;
    let (kind, n) = match bare(w[at]) {
        "libNtve_gf_CreateDialogItemImage" => ('I', 12),
        "libNtve_gf_CreateDialogItemLabel" => ('L', 10),
        _ => return None,
    };
    let end = call_end(p, at)?;
    sections::stock_args(p, at, n)?;
    if w[at + 2] != owner {
        return None;
    }
    if owner == "DialogLastCreated" {
        if !w[at + 3..].starts_with(&["(", ")", ","]) {
            return None;
        }
    } else if w[at + 3] != "," {
        return None;
    }
    if w[at + 3..end].windows(2).any(|s| {
        s[1] == "("
            && identifier(s[0])
            && !matches!(
                bare(s[0]),
                "StringToText"
                    | "StringExternal"
                    | "TextCase"
                    | "Color"
                    | "ColorWithAlpha"
                    | "UnitTypeGetName"
                    | "UnitGetType"
                    | "FixedToText"
                    | "IntToText"
                    | "PlayerGetPropertyInt"
            )
    }) {
        return None;
    }
    Some((kind, end))
}

fn guarded(p: &Program<'_>, start: usize) -> Option<()> {
    let w = p.w;
    let f = shapes::enter(p, start)?;
    let name = w[f + 1];
    let ["bool", form, ",", "bool", run] = w.get(f + 3..p.pairs[f + 2])? else {
        return None;
    };
    let g = f + 3 + w[f + 3..start].iter().position(|&s| s == "if")?;
    let guard=format!("if({form}){{if(!((TriggerGetExecCount(TriggerGetCurrent())==0))){{return false;}}}}if(!{run}){{return true;}}");
    if !w[g..start].starts_with(&tokens(&guard).ok()?) {
        return None;
    }
    let literal = format!("\"{name}\"");
    let site = single(positions(w, &[&literal]))?;
    if w.get(site.checked_sub(3)?..site)? != ["=", "TriggerCreate", "("]
        || positions(w, &[name, "("]).any(|i| i == 0 || w[i - 1] != "bool")
    {
        return None;
    }
    let trigger = w[site.checked_sub(4)?];
    let mut calls = 0;
    for i in positions(w, &[trigger]) {
        if i == site - 4 || w[i.checked_sub(1)?] == "trigger" && w[i + 1] == ";" {
            continue;
        }
        if w[i.checked_sub(2)?..i] != ["TriggerExecute", "("]
            || !w[i + 1..].starts_with(&[",", "true", ",", "true", ")", ";"])
        {
            return None;
        }
        calls += 1;
    }
    (calls > 0).then_some(())
}

fn access(
    p: &Program<'_>,
    path: &str,
    assignment: usize,
    argument: Option<usize>,
    role: char,
) -> Option<()> {
    let w = p.w;
    let stem = tokens(path.strip_suffix("[i0]")?).ok()?;
    let sentinel = if role == 'D' {
        "c_invalidDialogId"
    } else {
        "c_invalidDialogControlId"
    };
    let mut init = false;
    for i in positions(w, &stem) {
        if i == assignment || Some(i) == argument {
            continue;
        }
        if w[i + 3] != "[" {
            return None;
        }
        let next = p.pairs[i + 3] + 1;
        if !init
            && w[next..].starts_with(&["=", sentinel, ";"])
            && matches!(
                w[shapes::enter(p, i)? + 1],
                "InitGlobals" | "umsSourceInitGlobals"
            )
        {
            init = true;
            continue;
        }
        if i < 2
            || w[i - 1] != "("
            || w[next] != ","
            || !matches!(
                (role, w[i - 2]),
                ('D', "DialogSetVisible")
                    | ('P', "DialogControlSetVisible")
                    | (
                        'L',
                        "libNtve_gf_SetDialogItemText" | "DialogControlSetVisible"
                    )
            )
        {
            return None;
        }
        call_end(p, i - 2)?;
    }
    init.then_some(())
}

// Constructors are checked both before and after the frame lowering pass.
// The initial model, position and size have to apply to every seat.
pub(super) fn setup(p: &Program<'_>, mut i: usize) -> Option<usize> {
    let w = p.w;
    for (op, arity) in [
        ("libNtve_gf_SetDialogItemModel", 3),
        ("DialogControlSetPosition", 5),
        ("DialogControlSetSize", 4),
    ] {
        if bare(w.get(i)?) != op {
            return None;
        }
        let end = call_end(p, i)?;
        sections::stock_args(p, i, arity)?;
        let args =
            w.get(i + 2..end - 1)?
                .strip_prefix(&["DialogControlLastCreated", "(", ")", ","])?;
        let group = ["PlayerGroupAll", "(", ")"];
        let values = if arity == 3 {
            args.strip_suffix(&group)?.strip_suffix(&[","])?
        } else {
            args.strip_prefix(&group)?.strip_prefix(&[","])?
        };
        if values.is_empty() || values.contains(&"(") {
            return None;
        }
        i = end + 1;
    }
    Some(i)
}

fn branch(p: &Program<'_>, block: usize) -> Option<(String, usize)> {
    let end = *p.pairs.get(block)?;
    let body = p.w.get(block..=end)?;
    let ["{", "ActorSend", "(", "ActorFromDialogControl", "(", "DialogControlLastCreated", "(", ")", ")", ",", literal, ")", ";", "}"] =
        body
    else {
        return None;
    };
    scale(literal).then(|| (literal.to_string(), end + 1))
}

fn helper(p: &Program<'_>, at: usize) -> Option<(usize, [String; 2])> {
    let w = p.w;
    if w[at.checked_sub(4)?] != "DialogControlCreate" || w[at - 1] != "," || w[at - 3] != "(" {
        return None;
    }
    let parent = w[at - 2];
    let head = single(positions(w, &["int", parent, ")", "{"]).filter(|&j| {
        j >= 6
            && j < at
            && p.pairs[j + 3] > at
            && w[j - 1] == ","
            && w[j - 3] == "int"
            && w[j - 4] == "("
            && w[j - 6] == "int"
    }))?;
    let name = w[head - 5];
    let player = w[head - 2];
    let init = w.get(head + 4..at - 4)?;
    if !init.is_empty()
        && !matches!(init,["int",local,";",target,"=","c_invalidDialogId",";"] if local==target && *local!=parent && *local!=player)
    {
        return None;
    }
    let i = setup(p, at + 3)?;
    let wait =
        tokens("PortraitWaitForLoad(PortraitGetTriggerControl(DialogControlLastCreated())); if (")
            .ok()?;
    if !w.get(i..)?.starts_with(&wait) {
        return None;
    }
    let cond = i + wait.len();
    let close = p.pairs[cond - 1];
    if w.get(cond..close)?
        .windows(2)
        .any(|s| identifier(s[0]) && s[1] == "(")
    {
        return None;
    }
    let (a, els) = branch(p, close + 1)?;
    if *w.get(els)? != "else" {
        return None;
    }
    let (b, tail) = branch(p, els + 1)?;
    let team=format!("PortraitSetTeamColor(PortraitGetTriggerControl(DialogControlLastCreated()),libNtve_gf_ConvertPlayerColorToColor(PlayerGetColorIndex({player},false)));");
    let rest = w
        .get(tail..p.pairs[head + 3])?
        .strip_prefix(tokens(&team).ok()?.as_slice())?;
    if !matches!(
        rest,
        [
            "libNtve_gf_SetDialogItemRenderType",
            "(",
            "DialogControlLastCreated",
            "(",
            ")",
            ",",
            "c_triggerRenderTypeLDR" | "c_triggerRenderTypeHDR",
            ",",
            "PlayerGroupAll",
            "(",
            ")",
            ")",
            ";",
            "return",
            "DialogControlLastCreated",
            "(",
            ")",
            ";"
        ]
    ) {
        return None;
    }
    let call = single(positions(w, &[name, "("]).filter(|&i| i > 0 && w[i - 1] != "int"))?;
    Some((call, [a, b]))
}

pub(super) fn inspect(p: &Program<'_>, at: usize, eligible: &Eligible) -> Option<Portrait> {
    let w = p.w;
    let (call, scale) = helper(p, at)?;
    let lhs = call.checked_sub(7)?;
    let (face, axis) = record(w, lhs)?;
    let (window, seat) = record(w, call + 4)?;
    if axis != seat
        || w[call - 1] != "="
        || w.get(call + 2..call + 4)? != [axis, ","]
        || w.get(call + 10..call + 12)? != [")", ";"]
    {
        return None;
    }
    let target = tokens(&window).ok()?;
    let start = single(positions(w, &target[..3]).filter(|&j| {
        w[j + 3..].starts_with(&["[", axis, "]", "=", "DialogLastCreated", "(", ")", ";"])
    }))?;
    if start < 2
        || start >= lhs
        || w[start - 2..start] != [")", ";"]
        || w[p.pairs[start - 2].checked_sub(1)?] != "DialogCreate"
    {
        return None;
    }
    guarded(p, start)?;
    let create = p.pairs[start - 2] - 1;
    let before = format!(",{axis});if({axis}<0){{break;}}");
    let suffix = tokens(&before).ok()?;
    if !w[..create].ends_with(&suffix) {
        return None;
    }
    let next = create.checked_sub(suffix.len() + 3)?;
    if w[next..next + 2] != ["PlayerGroupNextPlayer", "("]
        || w[next.checked_sub(2)?..next] != [axis, "="]
    {
        return None;
    }
    let mut recipe = String::new();
    let mut i = start + 11;
    while i < lhs {
        if w[i] == "libNtve_gf_SetDialogItemStyle" && recipe.ends_with('L') {
            let end = call_end(p, i)?;
            if !w[i + 1..].starts_with(&["(", "DialogControlLastCreated", "(", ")", ","]) {
                return None;
            }
            i = end + 1;
        } else {
            let (kind, end) = artwork(p, i, "DialogLastCreated")?;
            recipe.push(kind);
            i = end + 1;
        }
    }
    if i != lhs || recipe.is_empty() {
        return None;
    }
    recipe.push('P');
    i = call + 12;
    let hide = format!(
        "DialogControlSetVisible({},PlayerGroupAll(),false);",
        face.replace("[i0]", &format!("[{axis}]"))
    );
    let args = tokens(&hide).ok()?;
    if !w[i..].starts_with(&args) {
        return None;
    }
    i += args.len();
    while bare(w[i]).starts_with("libNtve_gf_CreateDialogItem") {
        let (kind, end) = artwork(p, i, "DialogLastCreated")?;
        recipe.push(kind);
        i = end + 1;
    }
    let (label, index) = record(w, i)?;
    if axis != index
        || !recipe.ends_with('L')
        || recipe.len() > 24
        || !w[i + 6..].starts_with(&[
            "=",
            "DialogControlLastCreated",
            "(",
            ")",
            ";",
            "}",
            "DialogCreate",
            "(",
        ])
    {
        return None;
    }
    let width = eligible.get(&window)?.1;
    if width == 0
        || eligible.get(&window) != Some(&("Dialog", width))
        || eligible.get(&face) != Some(&("Control", width))
        || eligible.get(&label) != Some(&("Control", width))
        || label == face
    {
        return None;
    }
    access(p, &window, start, Some(call + 4), 'D')?;
    access(p, &face, lhs, None, 'P')?;
    access(p, &label, i, None, 'L')?;
    Some(Portrait {
        window,
        face,
        label,
        recipe,
        scale,
        width,
        worker: String::new(),
    })
}
