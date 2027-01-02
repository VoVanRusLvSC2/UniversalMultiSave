//! Models configured immediately after attachment can outlive a write to
//! the same array cell. Tag each generation with the cell's transfer key.
//! Reject all other reads, including tests for null and host aliases.
use super::{ident, Proof, Tree, Words, LAST, SEND};
use crate::keys::binding_key;
use std::ops::Range;

pub(super) const PUBLISH: &str = "UMSV65_Publish";

fn literal(s: &str) -> bool {
    s.starts_with('"') && s.len() > 2
}

fn transform(w: Words) -> bool {
    let number = |s: &&str| s.parse::<f64>().is_ok_and(f64::is_finite);
    match w {
        ["libNtve_gf_ModelSwap", "(", link, ",", variant, ")"] => {
            literal(link) && variant.parse::<u32>().is_ok()
        }
        ["libNtve_gf_SetTintColor", "(", "Color", "(", r, ",", g, ",", b, ")", ",", strength, ",", duration, ")"] => {
            [r, g, b, strength].into_iter().all(number) && duration.parse::<f64>() == Ok(0.0)
        }
        ["libNtve_gf_SetScale", "(", x, ",", y, ",", z, ",", duration, ")"] => {
            [x, y, z].into_iter().all(number) && duration.parse::<f64>() == Ok(0.0)
        }
        _ => false,
    }
}

pub(super) fn prove(tree: &Tree, path: &str, skip: &[Range<usize>]) -> Option<Proof> {
    if !path.ends_with("[i0]") {
        return None;
    }
    let w = tree.w;
    let refs = tree.uses(
        path,
        "actor",
        skip,
        |s| matches!(s,[i] if ident(i) || i.parse::<usize>().is_ok()),
    )?;
    let mut uses = refs.into_iter().peekable();
    let mut edits = vec![];
    let key = binding_key(path, "actor");
    while let Some((i, end)) = uses.next() {
        if i < 3 || w[i - 2..i] != [")", ";"] || w[end] != "=" {
            return None;
        }
        let open = tree.pairs[i - 2];
        if open < 2
            || !matches!(w[open - 2], "{" | ";" | "}")
            || w[open - 1] != "UMSV47_libNtve_gf_AttachModelToUnit"
        {
            return None;
        }
        let [host @ .., ",", link, ",", socket] = &w[open + 1..i - 2] else {
            return None;
        };
        if !(matches!(host,[id] if ident(id)) || host == ["UnitLastCreated", "(", ")"])
            || !literal(link)
            || !literal(socket)
        {
            return None;
        }
        let idx = w[end - 2];
        let wrapper = format!(r#"{PUBLISH}("{key}"+"_"+IntToString({idx}),{LAST}())"#);
        let rhs = if tree.packed {
            wrapper.clone()
        } else {
            format!("{LAST}()")
        };
        let tokens = crate::packed::tokens(&rhs).ok()?;
        let mut next = end + 1 + tokens.len();
        if w.get(end + 1..next)? != tokens || w.get(next)? != &";" {
            return None;
        }
        edits.push((end + 1..next, wrapper));
        next += 1;
        while let Some(&(j, after)) = uses.peek() {
            if j != next + 2 || w[next..j] != [SEND, "("] {
                break;
            }
            if w[i..end] != w[j..after] || w[after] != "," {
                return None;
            }
            let close = tree.pairs[next + 1];
            if w.get(close + 1)? != &";" || !transform(w.get(after + 1..close)?) {
                return None;
            }
            next = close + 2;
            uses.next();
        }
    }
    (!edits.is_empty()).then_some(Proof {
        kind: super::ATTACHED,
        writes: edits.len(),
        publications: edits,
        explicit: 0,
        releases: vec![],
        models: vec![],
        workers: vec![],
    })
}
