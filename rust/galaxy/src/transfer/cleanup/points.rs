//! Point actors that remain addressable across repeated assignments.
//! A setter or a comparison with null is not a release. Only accept
//! a closed set of operations already handled by ActorOwners.
use super::{ident, Proof, Tree, Words, LAST, SEND};
use crate::{keys::binding_key, packed::tokens};
use std::ops::Range;

pub(super) const PUBLISH: &str = "UMSV112_Publish";
pub(super) const OBSERVE: &str = galaxy!("PointPublish112");

fn subscript(w: Words) -> bool {
    matches!(w,[s] if ident(s)||s.parse::<usize>().is_ok())
        || matches!(w,[array,"[",i,"]"] if ident(array) && i.parse::<usize>().is_ok())
}

fn message(args: Words) -> bool {
    if let [msg] = args {
        let Some(s) = msg.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
            return false;
        };
        let mut words = s.split_ascii_whitespace();
        return match words.next() {
            Some("SetScale" | "SetHeight" | "SetOpacity") => {
                words.clone().next().is_some()
                    && words.all(|v| v.parse::<f64>().is_ok_and(f64::is_finite))
            }
            Some("AnimPlay" | "AnimSetPaused" | "AnimBracketStart" | "AnimBracketStop") => {
                words.next().is_some()
            }
            _ => false,
        };
    }
    matches!(
        args,
        [
            "libNtve_gf_SetTeamColor"
                | "libNtve_gf_SetFacing"
                | "libNtve_gf_SetHeight"
                | "libNtve_gf_SetScale",
            "(",
            ..,
            ")"
        ]
    )
}

fn setter(tree: &Tree, i: usize, end: usize) -> Option<()> {
    let w = tree.w;
    if i < 3 || !matches!(w[i - 3], ";" | "{" | "}") || w[i - 1] != "(" || w[end] != "," {
        return None;
    }
    let close = tree.pairs[i - 1];
    let args = w.get(end + 1..close)?;
    if args.is_empty()
        || w.get(close + 1) != Some(&";")
        || args.iter().any(|s| matches!(*s, "=" | ";" | "{" | "}"))
    {
        return None;
    }
    if w[i - 2] == SEND {
        if !message(args) {
            return None;
        }
        if args.len() > 1 && tree.pairs[end + 2] != close - 1 {
            return None;
        }
    } else if w[i - 2] != "UMSV47_libNtve_gf_MakeModelFaceAngle" {
        return None;
    }
    Some(())
}

pub(super) fn prove(tree: &Tree, path: &str, skip: &[Range<usize>]) -> Option<Proof> {
    let root = path.strip_suffix("[i0]")?;
    if !ident(root) {
        return None;
    }
    let w = tree.w;
    let key = binding_key(path, "actor");
    let mut edits = vec![];
    let mut reads = 0;
    let mut uses = tree.uses(path, "actor", skip, subscript)?.into_iter();
    while let Some((i, end)) = uses.next() {
        if i < 3 || end >= w.len() {
            return None;
        }
        if matches!(w[end], "==" | "!=")
            && w[i - 1] == "("
            && w.get(end + 1..end + 3)? == ["null", ")"]
        {
            continue;
        }
        if w[end] != "=" {
            setter(tree, i, end)?;
            reads += 1;
            continue;
        }
        // The extra read of the previous cell cannot recompute an
        // expression or execute user code.
        if end != i + 4 || w[i - 2..i] != [")", ";"] {
            return None;
        }
        let open = tree.pairs[i - 2];
        if open < 2
            || !matches!(w[open - 2], ";" | "{" | "}")
            || w[open - 1] != "UMSV47_libNtve_gf_CreateActorAtPoint"
            || w[open + 2] != ","
        {
            return None;
        }
        let asset = w[open + 1];
        if !asset.starts_with('"') || asset.len() < 3 {
            return None;
        }
        let index = w[i + 2];
        let wrapper = format!(
            r#"{PUBLISH}("{key}"+"_"+IntToString({index}),{root}[{index}],{LAST}(),{asset})"#
        );
        let expr = if tree.packed {
            tokens(&wrapper).ok()?
        } else {
            vec![LAST, "(", ")"]
        };
        let next = end + 1 + expr.len();
        if w.get(end + 1..next)? != expr || w.get(next) != Some(&";") {
            return None;
        }
        if tree.packed {
            let previous = end + 1 + expr.iter().position(|&s| s == root)?;
            if uses.next()? != (previous, previous + 4) {
                return None;
            }
        }
        edits.push((end + 1..next, wrapper));
    }
    if edits.is_empty() || reads == 0 {
        return None;
    }
    Some(Proof {
        kind: super::POINT_HISTORY,
        writes: edits.len(),
        publications: edits,
        explicit: 0,
        releases: vec![],
        models: vec![],
        workers: vec![],
    })
}
