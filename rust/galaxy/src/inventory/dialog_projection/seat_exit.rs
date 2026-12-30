//! A generated seat loop only sets initial visibility. Its typed children
//! remain eligible for the ordinary generation journal if neither implicit
//! handle can escape between the publication and the next allocations.
use crate::transfer::Names;
use serde_json::{Map, Value};

/// Some(true) means both old cursors are dead. Some(false) is a safe prefix
/// on an optional path. None means a caller may still observe an old ID.
fn visit(events: &Value, mut new_window: bool, imports: &Names, depth: usize) -> Option<bool> {
    if depth > 8 {
        return None;
    }
    for event in events.as_array()? {
        let [kind, name, data] = event.as_array()?.as_slice() else {
            return None;
        };
        let id = name.as_str()?;
        if imports.contains(id) {
            return None;
        }
        match kind.as_str()? {
            "branch" if id.is_empty() => {
                // A zero-trip loop or untaken branch preserves both cursors.
                // Validate its reads, but never export its allocations.
                visit(data, new_window, imports, depth + 1)?;
            }
            "predicate" if !id.is_empty() => {
                // Recovery projected the complete, unique bool body. A
                // nested helper, a wait or a cursor access is not a predicate.
                for read in data.as_array()? {
                    let [op, target, argc] = read.as_array()?.as_slice() else {
                        return None;
                    };
                    let target = target.as_str()?;
                    if op != "call"
                        || imports.contains(target)
                        || !matches!(target, "PlayerStatus" | "PlayerType")
                        || argc != 1
                    {
                        return None;
                    }
                }
            }
            "allocate" => match (id, data.as_u64()?) {
                ("DialogCreate", 6) => new_window = true,
                ("libNtve_gf_CreateDialogItemButton", 9)
                | ("libNtve_gf_CreateDialogItemLabel", 10)
                | ("libNtve_gf_CreateDialogItemCheckBox", 8)
                | ("DialogControlCreate", 2)
                    if new_window =>
                {
                    return Some(true)
                }
                _ => return None,
            },
            "call" => match (id, data.as_u64()?) {
                ("DialogLastCreated", 0)
                | ("DialogSetTitle", 2)
                | ("DialogSetPositionRelative", 6)
                    if new_window => {}
                ("PlayerGroupActive", 0)
                | (
                    "PlayerGroupCount"
                    | "StringExternal"
                    | "StringToText"
                    | "PlayerName"
                    | "libNtve_gf_ConvertPlayerColorToColor",
                    1,
                )
                | ("PlayerGetColorIndex" | "TextWithColor", 2)
                | ("Color", 3)
                | ("ColorWithAlpha", 4) => {}
                _ => return None,
            },
            _ => return None,
        }
    }
    Some(false)
}

/// Consume the optional AST witness here. Only the original retained-window
/// shape may proceed to the same lifetime, child, publication and packed checks.
pub(super) fn resolve(
    owner: &str,
    row: &mut Value,
    imports: &Names,
    dialogs: &Map<String, Value>,
    children: &Map<String, Value>,
) -> bool {
    let Some(fields) = row.as_array_mut() else {
        return false;
    };
    if fields.len() == 3 || (fields.len() == 4 && fields[3] == "presence") {
        return true;
    }
    if !(fields.len() == 4 || (fields.len() == 5 && fields[3] == "presence")) {
        return false;
    }
    let Some(tail) = fields.pop() else {
        return false;
    };
    dialogs.contains_key(owner)
        && fields[2].as_array().is_some_and(|members| {
            !members.is_empty()
                && members.iter().all(|member| {
                    member
                        .as_str()
                        .and_then(|id| children.get(id))
                        .is_some_and(|recipe| recipe[0] == owner)
                })
        })
        && ![
            "PlayerGroupSingle",
            "DialogSetVisible",
            "DialogLastCreated",
            "DialogControlLastCreated",
            "DialogCreate",
            "c_invalidDialogId",
            "c_invalidDialogControlId",
        ]
        .iter()
        .any(|id| imports.contains(*id))
        && visit(&tail, false, imports, 0) == Some(true)
}
