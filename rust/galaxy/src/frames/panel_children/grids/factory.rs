//! Require the same direct constructor at the original publication and
//! the generated UI-only builder, including its capture and prepare keys.
use super::super::variants::call_end;
use super::*;
use crate::keys::binding_key;

pub(super) fn site(p: &Program<'_>, parent: &str, packed: bool) -> Option<usize> {
    let w = p.w;
    let address = binding_key(parent, "Dialog");
    let factory = format!("UMSX_UI{address}");
    let mut native = None;
    let mut helper = None;
    for i in positions(w, &[parent, "=", "DialogLastCreated", "(", ")", ";"]) {
        let scope = shapes::enter(p, i)?;
        if packed && w[scope + 1] == factory {
            if helper.is_some() || w[scope] != "void" {
                return None;
            }
            let body = p.pairs[scope + 2] + 1;
            let ctor = body + single(positions(&w[body..i], &["DialogCreate", "("]))?;
            if !w[..ctor].ends_with(&["if", "("])
                || !w[p.pairs[ctor + 1] + 1..i].starts_with(&["<=", "0", ")", "{"])
                || p.pairs[p.pairs[ctor + 1] + 4] + 1 != i
            {
                return None;
            }
            helper = Some(&w[ctor..=p.pairs[ctor + 1]]);
        } else {
            let ctor = p.pairs[i.checked_sub(2)?].checked_sub(1)?;
            if native.is_some()
                || w[ctor] != "DialogCreate"
                || call_end(p, ctor)? + 1 != i
                || w[ctor + 2..i].contains(&"(")
            {
                return None;
            }
            native = Some((i, &w[ctor..=p.pairs[ctor + 1]]));
        }
    }
    let (index, ctor) = native?;
    if packed {
        if helper? != ctor {
            return None;
        }
        check::once(
            w,
            &format!(r#"k="{address}";UMS_SaveBool(k+"Live",{parent}>0);"#),
        )
        .ok()?;
        check::once(
            w,
            &format!(r#"k="{address}";if(UMS_LoadBool(k+"Live")&&{parent}<=0){{{factory}();}}"#),
        )
        .ok()?;
    }
    Some(index)
}
