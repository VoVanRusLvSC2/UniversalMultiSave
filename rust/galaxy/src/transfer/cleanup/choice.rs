//! An array of records can choose its point asset in a nested decision tree.
//! Track only constructors reached by the current invocation. Keep the
//! original expressions, including the coordinates and the branch tests.
use super::{ident, Proof, Tree, Words, CHOICE, END, LAST, SEND};
use std::ops::Range;
pub(super) const OBSERVE: &str = galaxy!("PointChoice114");
const CREATE: &str = "UMSV47_libNtve_gf_CreateActorAtPoint";
pub(super) const LOCAL: &str = "umsCreated114";
const NEW: &str = "UMSV114_Create";
pub(super) const CHOOSE: &str = "UMSV114_Choose";

fn pure(w: Words) -> bool {
    !w.is_empty()
        && w.iter().enumerate().all(|(i, &t)| match t {
            "(" => {
                i == 0
                    || !ident(w[i - 1])
                    || matches!(
                        w[i - 1],
                        "Point" | "AngleBetweenPoints" | "libNtve_gf_TextureSelectByID"
                    )
            }
            ")" | "[" | "]" | "." | "," | "==" | "!=" | "<" | ">" | ">=" | "<=" | "&&" | "||"
            | "!" | "-" | "+" => true,
            _ => t != LOCAL && (ident(t) || t.parse::<f64>().is_ok_and(f64::is_finite)),
        })
}
fn message(s: &str) -> bool {
    let Some(s) = s.strip_prefix('"').and_then(|v| v.strip_suffix('"')) else {
        return false;
    };
    s == "SetVisibility"
        || matches!(s.split_once(' '),Some(("AnimPlay"|"AnimSetPaused"|"ClearOpacity",v)) if !v.is_empty())
}

type Edits = Vec<(Range<usize>, String)>;
fn builder(tree: &Tree, i: usize, index: &str, edits: &mut Edits) -> Option<()> {
    let w = tree.w;
    let open = (0..i)
        .rev()
        .find(|&at| w[at] == "{" && tree.pairs[at] > i)?;
    if !matches!(w.get(open.checked_sub(6)?..open)?,["void",name,"(","int",idx,")"] if ident(name)&&*idx==index)
    {
        return None;
    }
    let mut at = open + 1;
    let init = format!("{{ actor {LOCAL}=null;");
    if tree.packed {
        if w.get(at..at + 5)? != ["actor", LOCAL, "=", "null", ";"] {
            return None;
        }
        at += 5;
    }
    edits.push((open..at, init));
    let mut count = 0;
    let mut tests = 0;
    while at < i {
        match w[at] {
            "if" => {
                if w[at + 1] != "(" {
                    return None;
                }
                let close = tree.pairs[at + 1];
                if close >= i || w[close + 1] != "{" || !pure(w.get(at + 2..close)?) {
                    return None;
                }
                tests += 1;
                at = close + 1;
            }
            "else" | "{" | "}" => at += 1,
            CREATE | LOCAL => {
                let (args, close) = if tree.packed {
                    if w.get(at..at + 6)? != [LOCAL, "=", NEW, "(", LOCAL, ","] {
                        return None;
                    }
                    (at + 6, tree.pairs[at + 3])
                } else {
                    if w.get(at..at + 2)? != [CREATE, "("] {
                        return None;
                    }
                    (at + 2, tree.pairs[at + 1])
                };
                if close >= i
                    || w.get(close + 1) != Some(&";")
                    || !matches!(w.get(args..close)?,[asset,",","Point","(",coords @ ..,")"] if asset.starts_with('"')&&asset.len()>2 && pure(coords) && tree.pairs[args+3]==close-1)
                {
                    return None;
                }
                edits.push((at..args, format!("{LOCAL}={NEW}({LOCAL},")));
                count += 1;
                at = close + 2;
            }
            SEND | "UMSV47_libNtve_gf_MakeModelFaceAngle" => {
                if w.get(at + 1..at + 6)? != ["(", LAST, "(", ")", ","] {
                    return None;
                }
                let close = tree.pairs[at + 1];
                if close >= i || w.get(close + 1) != Some(&";") {
                    return None;
                }
                match (w[at], w.get(at + 6..close)?) {
                    (SEND, [msg]) if message(msg) => {}
                    (SEND, ["libNtve_gf_TextureSelectByID", "(", args @ .., ")"])
                        if pure(args) && tree.pairs[at + 7] == close - 1 => {}
                    (
                        "UMSV47_libNtve_gf_MakeModelFaceAngle",
                        ["AngleBetweenPoints", "(", args @ .., ")"],
                    ) if pure(args) && tree.pairs[at + 7] == close - 1 => {}
                    _ => return None,
                }
                at = close + 2;
            }
            _ => return None,
        }
    }
    (at == i && count >= 2 && tests > 0).then_some(())
}

pub(super) fn prove(tree: &Tree, path: &str, skip: &[Range<usize>]) -> Option<Proof> {
    let (root, member) = path.split_once("[i0].")?;
    if !ident(root) || !ident(member) {
        return None;
    }
    let w = tree.w;
    // Sibling fields can have complex subscripts. Check the index of
    // every actual actor access separately before duplicating a cell.
    let mut uses = tree
        .uses(path, "actor", skip, |s| !s.is_empty())?
        .into_iter();
    let mut edits = vec![];
    let mut releases = vec![];
    let mut writes = 0;
    while let Some((i, end)) = uses.next() {
        if i < 3 || end >= w.len() {
            return None;
        }
        let sub = w.get(i + 2..end - 3)?;
        let simple = matches!(sub,[v] if ident(v));
        if !simple
            && !matches!(sub,[a,"[",v,"]"] if ident(a)&&(ident(v)||v.parse::<usize>().is_ok()))
        {
            return None;
        }
        let cell = w[i..end].concat();
        if w[end] == "=" {
            if !simple || !matches!(w[i - 1], "}" | ";" | "{") {
                return None;
            }
            if tree.packed && w.get(end + 1) == Some(&END) {
                let (j, after) = uses.next()?;
                if j != end + 3
                    || w[end + 2] != "("
                    || w[j..after] != w[i..end]
                    || w.get(after..after + 4)? != [",", r#""Destroy Immediate""#, ")", ";"]
                {
                    return None;
                }
                releases.push((end + 1, cell));
                continue;
            }
            builder(tree, i, sub[0], &mut edits)?;
            let next = if tree.packed {
                let (j, after) = uses.next()?;
                if j != end + 5
                    || w.get(end + 1..j)? != [CHOOSE, "(", LOCAL, ","]
                    || w[j..after] != w[i..end]
                    || w.get(after..after + 6)? != [",", LAST, "(", ")", ")", ";"]
                {
                    return None;
                }
                after + 5
            } else {
                if w.get(end + 1..end + 5)? != [LAST, "(", ")", ";"] {
                    return None;
                }
                end + 4
            };
            if w.get(next + 1) != Some(&"}") {
                return None;
            }
            edits.push((end + 1..next, format!("{CHOOSE}({LOCAL},{cell},{LAST}())")));
            writes += 1;
            continue;
        }
        if !matches!(w[i - 3], ";" | "{" | "}") || w[i - 2..i] != [SEND, "("] {
            return None;
        }
        let [",", msg, ")", ";"] = w.get(end..end + 4)? else {
            return None;
        };
        if *msg == r#""Destroy Immediate""# && simple && !tree.packed {
            releases.push((i - 2, cell));
        } else if !message(msg) {
            return None;
        }
    }
    (writes > 0 && !releases.is_empty()).then_some(Proof {
        kind: CHOICE,
        writes,
        explicit: 0,
        publications: edits,
        releases,
        models: vec![],
        workers: vec![],
    })
}
