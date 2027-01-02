//! A non-suspending editor loop can publish several image layers per row.
//! Keep the chronological creation order separate from the storage axes.
use super::{address, normal, scalar, unguard, Index, Roster};
use crate::keys::binding_key;
use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

const IMAGE: &str = "libNtve_gf_CreateDialogItemImage";
const KIND: &str = "c_triggerControlTypeImage";

fn pattern<'a>(
    factory: &[&'a str],
    vars: &HashSet<&'a str>,
    offsets: &BTreeMap<&'a str, &'a str>,
    var: &str,
) -> Option<Vec<(String, Option<usize>)>> {
    let mut parts = factory.split_inclusive(|v| *v == ";");
    let mut started = false;
    let mut bound = false;
    let mut increments = HashSet::new();
    let mut slots = Vec::new();
    for stmt in &mut parts {
        let s = stmt.strip_suffix(&[";"])?;
        match s {
            [dest, "=", "(", source, "+", delta, ")"]
                if dest == source
                    && offsets.contains_key(dest)
                    && scalar(delta)? <= 32767
                    && bound
                    && increments.insert(*dest) =>
            {
                continue
            }
            _ if !increments.is_empty() => return None,
            [root, ".", field, "[", axis, "]", rest @ ..] if started && !bound && *axis == var => {
                let col = match rest {
                    ["=", "DialogControlLastCreated", "(", ")"] => None,
                    ["[", n, "]", "=", "DialogControlLastCreated", "(", ")"] if scalar(n)? < 64 => {
                        Some(scalar(n)?)
                    }
                    _ => return None,
                };
                slots.push((format!("{root}.{field}"), col));
                bound = true;
            }
            [IMAGE, "(", "DialogLastCreated", "(", ")", ",", args @ .., ")"]
                if !started || bound =>
            {
                // Constructors take constant artwork and arithmetic-free
                // geometry. Only the local offsets may vary by iteration.
                for (i, t) in args.iter().enumerate() {
                    if args.get(i + 1) == Some(&"(")
                        && !matches!(
                            *t,
                            "Color" | "ColorWithAlpha" | "StringToText" | "StringExternal"
                        )
                    {
                        return None;
                    }
                    if !(offsets.contains_key(t)
                        || t.starts_with("c_")
                        || t.starts_with('"')
                        || t.parse::<f64>().is_ok_and(f64::is_finite)
                        || matches!(
                            *t,
                            "Color"
                                | "ColorWithAlpha"
                                | "StringToText"
                                | "StringExternal"
                                | ","
                                | "("
                                | ")"
                                | "-"
                                | "true"
                                | "false"
                        ))
                    {
                        return None;
                    }
                }
                started = true;
                bound = false;
            }
            ["DialogControlFadeTransparency", "(", "DialogControlLastCreated", "(", ")", ",", "PlayerGroupAll", "(", ")", ",", duration, ",", alpha, ")"]
                if started
                    && duration.parse::<f64>().ok()? == 0.0
                    && (0.0..=100.0).contains(&alpha.parse::<f64>().ok()?) => {}
            ["libNtve_gf_SetDialogItemDesaturated", "(", "DialogControlLastCreated", "(", ")", ",", "true" | "false", ",", "PlayerGroupAll", "(", ")", ")"]
                if started => {}
            ["libNtve_gf_SetDialogItemDesaturationColor", "(", "DialogControlLastCreated", "(", ")", ",", "Color", "(", r, ",", g, ",", b, ")", ",", "PlayerGroupAll", "(", ")", ")"]
                if started
                    && [r, g, b]
                        .iter()
                        .all(|n| n.parse::<f64>().is_ok_and(|v| (0.0..=100.0).contains(&v))) => {}
            _ => return None,
        }
    }
    (bound
        && vars.contains(var)
        && increments.len() == offsets.len()
        && slots.iter().any(|s| s.1.is_some()))
    .then_some(slots)
}

// The editor emits a signed-step test for computed bounds, and a
// shorter comparison when it can assume an ascending loop. Require
// the same induction variable and a proven stride of one in either form.
fn loop_bound(header: &[&str], constants: &BTreeMap<&str, &str>, var: &str) -> Option<usize> {
    let ["for", "(", ";", condition @ .., ";", inc, "+", "=", stride, ")"] = header else {
        return None;
    };
    let resolve = |token: &str| scalar(token).or_else(|| scalar(constants.get(token)?));
    if *inc != var || resolve(stride)? != 1 {
        return None;
    }
    let bound = match condition {
        [v, "<=", top] if *v == var => top,
        ["(", "(", step, ">=", "0", "&&", a, "<=", top, ")", "||", "(", step2, "<", "0", "&&", b, ">=", top2, ")", ")"]
            if step == step2 && step == stride && top == top2 && *a == var && a == b =>
        {
            top
        }
        _ => return None,
    };
    resolve(bound)
}

fn window_setup(mut setup: &[&str]) -> Option<()> {
    while !setup.is_empty() {
        setup = match setup {
            ["DialogSetImageVisible", "(", "DialogLastCreated", "(", ")", ",", "true" | "false", ")", ";", tail @ ..]
            | ["DialogSetVisible", "(", "DialogLastCreated", "(", ")", ",", "PlayerGroupAll", "(", ")", ",", "true" | "false", ")", ";", tail @ ..] => {
                tail
            }
            _ => return None,
        };
    }
    Some(())
}

pub(super) fn matched(
    parent: &str,
    body: &[&str],
    worker: &[&str],
    published: bool,
) -> Option<(Range<usize>, Roster)> {
    let recipe = unguard(body)?;
    let start = recipe.iter().position(|t| *t == "DialogCreate")?;
    let mut vars = HashSet::new();
    let mut constants = BTreeMap::new();
    let mut offsets = BTreeMap::new();
    let mut before = &recipe[..start];
    while !before.is_empty() {
        before = match before {
            ["int", v, ";", tail @ ..] if vars.insert(*v) => tail,
            ["const", "int", v, "=", n, ";", tail @ ..]
                if scalar(n).is_some() && constants.insert(*v, *n).is_none() =>
            {
                tail
            }
            [v, "=", n, ";", tail @ ..]
                if vars.contains(v)
                    && scalar(n).is_some()
                    && offsets.insert(*v, *n).is_none_or(|old| old == *n) =>
            {
                tail
            }
            _ => return None,
        };
    }
    let (root, field, setup) = super::dialog_start(parent, &recipe[start..])?;
    let begin = setup.iter().position(|&s| s == "for")?;
    let [properties @ .., var, "=", first, ";"] = &setup[..begin] else {
        return None;
    };
    window_setup(properties)?;
    let open = setup.iter().position(|&s| s == "{")?;
    let low = scalar(first)?;
    let high = loop_bound(setup.get(begin..open)?, &constants, var)?;
    if offsets.contains_key(var) || high >= 64 || low > high {
        return None;
    }
    let rest = &setup[open + 1..];
    let end = rest.iter().position(|t| *t == "}")?;
    let tail = &rest[end + 1..];
    if !(tail.is_empty()
        || matches!(tail,[temp,"=","-",n,";"] if vars.contains(temp) && scalar(n).is_some()))
    {
        return None;
    }
    let slots = pattern(&rest[..end], &vars, &offsets, var)?;
    if slots.len() * (high + 1) > 64 {
        return None;
    }
    let mut cells = Vec::new();
    let mut fields = BTreeMap::new();
    let mut seen = HashSet::new();
    for row in low..=high {
        for (base, col) in &slots {
            let name = if let Some(c) = col {
                format!("{base}[{row}][{c}]")
            } else {
                format!("{base}[{row}]")
            };
            let (field, key) = address(&name);
            if !seen.insert(key.clone()) {
                return None;
            }
            let size = (high + 1) * col.map_or(1, |c| c + 1);
            let current = fields.entry(field).or_insert(0);
            *current = size.max(*current);
            cells.push((name, KIND.into(), key));
        }
    }
    if fields.values().sum::<usize>() > 128 {
        return None;
    }
    let mut needle = recipe[start..recipe.len() - tail.len()].to_vec();
    let k = format!("\"{}\"", binding_key(parent, "Dialog"));
    if published {
        let at = needle.iter().position(|s| *s == "DialogLastCreated")?;
        needle.splice(
            at..at + 3,
            [
                "UMSF50_Publish",
                "(",
                &k,
                ",",
                root,
                ".",
                field,
                ",",
                "DialogLastCreated",
                "(",
                ")",
                ")",
            ],
        );
    }
    let w = worker.iter().map(|t| normal(t)).collect::<Vec<_>>();
    let mut starts = w
        .windows(needle.len())
        .enumerate()
        .filter(|(_, part)| *part == needle);
    let at = starts.next()?.0;
    if starts.next().is_some() || at == 0 || !matches!(w[at - 1], ";" | "{" | "}") {
        return None;
    }
    let prefix = &w[..at];
    // Initial geometry must dominate the first allocation. In a lowered
    // resume arm a saved local may bypass the assignment entirely.
    if prefix.iter().any(|t| {
        matches!(
            *t,
            "if" | "for" | "while" | "switch" | "return" | "}" | "Wait"
        )
    }) {
        return None;
    }
    for (name, value) in &constants {
        if prefix
            .windows(6)
            .filter(|s| *s == ["const", "int", *name, "=", *value, ";"])
            .count()
            != 1
        {
            return None;
        }
    }
    for (name, value) in &offsets {
        let mut writes = 0;
        for (i, t) in prefix.iter().enumerate() {
            if t != name {
                continue;
            }
            if i > 0 && prefix[i - 1] == "int" && prefix.get(i + 1) == Some(&";") {
                continue;
            }
            if i == 0 || prefix[i - 1] != ";" || !prefix[i + 1..].starts_with(&["=", *value, ";"]) {
                return None;
            }
            writes += 1;
        }
        if writes == 0
            || prefix
                .windows(3)
                .filter(|s| *s == ["int", *name, ";"])
                .count()
                != 1
        {
            return None;
        }
    }
    if prefix
        .windows(3)
        .filter(|s| *s == ["int", *var, ";"])
        .count()
        != 1
    {
        return None;
    }
    Some((at..at + needle.len(), Roster { cells, fields }))
}

impl Index<'_> {
    pub(super) fn grid_uses(&self, field: &str, seg: Range<usize>) -> Option<()> {
        let (base, rank) = if let Some(base) = field.strip_suffix("[i0][i1]") {
            (base, 2)
        } else {
            (field.strip_suffix("[i0]")?, 1)
        };
        let w = &self.words;
        let mut clears = 0;
        for (i, mut end) in self.references(base)? {
            if seg.contains(&i) {
                continue;
            }
            for _ in 0..rank {
                if w.get(end) != Some(&"[")
                    || w.get(end + 2) != Some(&"]")
                    || !matches!(
                        self.tree.items[end + 1].kind,
                        crate::Kind::Name | crate::Kind::Number
                    )
                {
                    return None;
                }
                end += 3;
            }
            if w[end..].starts_with(&["=", "c_invalidDialogControlId", ";"])
                && self.owner(i)?.2 == "InitGlobals"
            {
                clears += 1;
            } else if i < 2
                || w[i - 1] != "("
                || w.get(end) != Some(&",")
                || !matches!(
                    normal(w[i - 2]),
                    "DialogControlFadeTransparency"
                        | "DialogControlSetVisible"
                        | "libNtve_gf_SetDialogItemDesaturated"
                )
            {
                return None;
            }
        }
        // Uninitialized Galaxy integers are zero. Every unused address
        // also needs a vacant Raw48 marker at preflight.
        (clears <= 1).then_some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::builder_surfaces::Graph;
    const FACTORY: &str = r#"
        int j; int x; const int last=2; const int step=1; x=21;
        DialogCreate(90,60,c_anchorBottom,0,0,true);
        panel.win=DialogLastCreated();
        DialogSetImageVisible(DialogLastCreated(),false);
        DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
        j=1;
        for(; ((step>=0 && j<=last)||(step<0 && j>=last));j+=step){
            libNtve_gf_CreateDialogItemImage(DialogLastCreated(),40,35,c_anchorTop,x,0,StringToText(""),"a",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
            panel.icons[j][1]=DialogControlLastCreated();
            libNtve_gf_SetDialogItemDesaturated(DialogControlLastCreated(),true,PlayerGroupAll());
            libNtve_gf_CreateDialogItemImage(DialogLastCreated(),40,35,c_anchorTop,x,0,StringToText(""),"b",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
            DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,45);
            panel.glow[j]=DialogControlLastCreated();
            x=(x+42);
        }"#;
    fn tokens(source: &str) -> Vec<&str> {
        crate::tokens(source).map(|t| t.unwrap().text).collect()
    }
    fn check(recipe: &str, body: &str, uses: &str) -> Option<Roster> {
        let script=format!("State panel; void InitGlobals(){{panel.win=c_invalidDialogId;}} void Make(){{{body}}} void More(){{{uses}}}");
        let index = Index::parse(&script).unwrap();
        index
            .indexed("panel.win", &tokens(recipe), &Graph::default())
            .map(|pair| pair.1)
    }
    #[test]
    fn sparse_layered_images_keep_both_axes_and_their_interleaved_order() {
        let roster = check(
            FACTORY,
            FACTORY,
            "DialogControlSetVisible(panel.icons[j][k],PlayerGroupAll(),false);",
        )
        .unwrap();
        assert_eq!(roster.shape("panel.icons[i0][i1]"), Some((3, 2)));
        assert_eq!(
            roster.names(),
            [
                "panel.icons[1][1]",
                "panel.glow[1]",
                "panel.icons[2][1]",
                "panel.glow[2]"
            ]
        );
        assert_eq!(roster.unused_guards().len(), 5);
        let key = binding_key("panel.icons[i0][i1]", "Control");
        assert_eq!(roster.cells[2].2, format!("{key}_2_1"));
        let head = binding_key("panel.win", "Dialog");
        let shipped = FACTORY.replace(
            "=DialogLastCreated();",
            &format!(r#"=UMSF50_Publish("{head}",panel.win,DialogLastCreated());"#),
        );
        let worker = format!("{{{shipped}}}");
        assert_eq!(
            super::super::replay("panel.win", &tokens(FACTORY), &tokens(&worker), &[]),
            Some(roster)
        );
        for bad in [
            worker.replace("[1]", "[0]"),
            worker.replace("x+42", "x+41"),
            worker.replace("x=21", "x=20"),
            worker.replace("_Publish", "_Fake"),
        ] {
            assert!(
                super::super::replay("panel.win", &tokens(FACTORY), &tokens(&bad), &[]).is_none()
            );
        }
    }
    #[test]
    fn simple_and_signed_editor_loops_publish_the_same_layers() {
        let simple = FACTORY
            .replace(
                "((step>=0 && j<=last)||(step<0 && j>=last));j+=step",
                "j<=2;j+=1",
            )
            .replace("DialogSetImageVisible(DialogLastCreated(),false);", "")
            .replace(
                "DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);",
                "",
            );
        let expected = check(FACTORY, FACTORY, "").unwrap();
        assert_eq!(check(&simple, &simple, ""), Some(expected));
        for bad in [
            simple.replace("j+=1", "x+=1"),
            simple.replace("j+=1", "j+=2"),
            simple.replace("j<=2", "j<=limit"),
            simple.replace("j<=2", "x<=2"),
            FACTORY.replace("PlayerGroupAll()", "players"),
            FACTORY.replace("ImageVisible(DialogLastCreated()", "ImageVisible(other"),
            FACTORY.replace("j>=last", "j>=1"),
        ] {
            assert!(check(&bad, &bad, "").is_none());
        }
    }

    #[test]
    fn reject_branch_dynamic_columns_aliases_and_suspension() {
        for bad in [
            FACTORY.replace("[1]", "[j]"),
            FACTORY.replace("x=21", "if(open){x=21;}"),
            FACTORY.replace("step=1", "step=0"),
            FACTORY.replace("last=2", "last=90"),
            FACTORY.replace("x+42", "x+Next()"),
            FACTORY.replace("panel.glow[j]", "panel.icons[j][1]"),
            FACTORY.replace("panel.glow", "Wait(1,c_timeGame);panel.glow"),
        ] {
            assert!(check(&bad, &bad, "").is_none());
        }
        for alias in [
            "Take(panel.icons[j][1]);",
            "panel.glow[j]=foreign;",
            "other=panel;",
        ] {
            assert!(check(FACTORY, FACTORY, alias).is_none());
        }
    }
}
