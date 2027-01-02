//! Closed, synchronous UI wrappers. Resolve the real parent and kind at
//! the native call. A panel argument used only for positioning does not
//! imply that a child was created in that panel.
use super::{ident, native, paired_delimiters, BTreeMap, Words};
#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum Shape {
    Window,
    Panel,
    Typed,
}
pub(super) type Helpers = BTreeMap<String, Shape>;

pub(super) fn collect(w: Words, raw: bool) -> Option<Helpers> {
    let p = paired_delimiters(w).ok()?;
    let mut list = Helpers::new();
    for i in 1..w.len().saturating_sub(4) {
        if w[i - 1] != "void" || w[i + 1] != "(" || w[i].starts_with("UMS") || !ident(w[i]) {
            continue;
        }
        let open = p[i + 1] + 1;
        if w.get(open) != Some(&"{") {
            continue;
        }
        let params = &w[i + 2..open - 1];
        let body = &w[open + 1..p[open]];
        let Some(&first) = body.first() else { continue };
        let shape =
            if params.is_empty() && native(first) == "DialogCreate" && body.get(1) == Some(&"(") {
                Shape::Window
            } else if native(first) == "DialogControlCreate"
                && (raw || first.starts_with("UMSX_"))
                && params.starts_with(&["int"])
            {
                let Some(["(", parent, ",", ty, ")", ";"]) = body.get(1..7) else {
                    continue;
                };
                if Some(parent) == params.get(1) && *ty == "c_triggerControlTypePanel" {
                    Shape::Panel
                } else if params.get(2..4) == Some(&[",", "int"][..])
                    && Some(parent) == params.get(4)
                    && Some(ty) == params.get(1)
                {
                    Shape::Typed
                } else {
                    continue;
                }
            } else {
                continue;
            };
        let mut valid = true;
        for j in 1..body.len() {
            let name = native(body[j]);
            if matches!(name, "return" | "break" | "continue" | "++" | "--")
                || name == "=" && body[j - 1] != "!"
            {
                valid = false;
                break;
            }
            if body.get(j + 1) != Some(&"(") || !ident(body[j]) {
                continue;
            }
            if matches!(name, "PlayerGroupAll" | "FixedToInt" | "if") {
                continue;
            }
            let (last, setter) = match shape {
                Shape::Window => (
                    "DialogLastCreated",
                    matches!(
                        name,
                        "DialogSetImageVisible"
                            | "DialogSetVisible"
                            | "DialogSetFullscreen"
                            | "DialogSetPosition"
                            | "DialogSetSize"
                            | "DialogSetTitle"
                    ),
                ),
                _ => (
                    "DialogControlLastCreated",
                    matches!(
                        name,
                        "DialogControlSetPosition"
                            | "DialogControlSetSize"
                            | "libNtve_gf_SetDialogItemImageType2"
                    ) && (raw || body[j].starts_with("UMSX_")),
                ),
            };
            if name != last && (!setter || !body[j + 2..].starts_with(&[last, "(", ")", ","])) {
                valid = false;
                break;
            }
        }
        if valid && list.insert(w[i].to_owned(), shape).is_some() {
            return None;
        }
    }
    Some(list)
}

// A temporary handle may only select geometry for another child. Never
// discard a slot read after a yield, copied out or used as an event key.
pub(super) fn temporary(w: Words, p: &[usize], eq: usize, helpers: &Helpers) -> bool {
    if eq < 2 || !matches!(w[eq - 2], ";" | "{" | "}") {
        return false;
    }
    let id = w[eq - 1];
    let Some(open) = (0..eq).rev().find(|&j| {
        w[j] == "{"
            && p[j] > eq
            && j > 0
            && w[j - 1] == ")"
            && p[j - 1] >= 2
            && matches!(w[p[j - 1] - 2], "bool" | "void")
    }) else {
        return false;
    };
    let body = &w[open..p[open]];
    if body.contains(&"Wait") || !body.windows(3).any(|s| s == ["int", id, ";"]) {
        return false;
    }
    for j in open..p[open] {
        if w[j] != id || j == eq - 1 || w[j - 1] == "int" {
            continue;
        }
        if j < eq && w[j + 1..].starts_with(&["=", "c_invalidDialogControlId", ";"]) {
            continue;
        }
        if j < eq {
            return false;
        }
        if w.get(j + 1) != Some(&",")
            || j < 9
            || w[j - 5..j] != [",", "DialogLastCreated", "(", ")", ","]
            || w[j - 7] != "("
            || helpers.get(w[j - 8]) != Some(&Shape::Typed)
        {
            return false;
        }
    }
    true
}
