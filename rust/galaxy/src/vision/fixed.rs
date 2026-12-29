//! The compact path stores one presence bit per player. Only use it when
//! the AST proves that the same expression selects both player and slot.
use crate::{
    inventory::policy::Field,
    keys::fingerprint,
    templates::{render, sections},
    tokens,
    transfer::registry::layout::declaration,
};
use std::collections::HashMap;

pub type Factory = (String, String, String, String, String);
pub type Recipe = (usize, String, String);
pub type Fixed = Vec<(String, Recipe)>;

pub fn candidates(rows: &[Field]) -> Vec<String> {
    rows.iter()
        .filter(|row| row.axes.is_empty() || (row.axes.len() == 1 && row.path.ends_with("[i0]")))
        .map(|r| declaration(&r.path))
        .collect()
}

pub fn resolve(rows: &[Field], sites: &[Factory]) -> Fixed {
    let mut result = vec![];
    for field in rows {
        let path = declaration(&field.path);
        let mut matches = sites.iter().filter(|row| row.0 == path);
        let Some((_, player, index, create, arg)) = matches.next() else {
            continue;
        };
        if matches.next().is_some() {
            continue;
        }
        let size = match field.axes.as_slice() {
            [] if index.is_empty() && player.parse::<u32>().is_ok_and(|v| v <= 15) => 0,
            [(_, n)] if field.path.ends_with("[i0]") && !index.is_empty() && index == player => {
                let Some(width) = n.parse::<usize>().ok().filter(|v| (1..=32).contains(v)) else {
                    continue;
                };
                if index.parse::<usize>().is_ok_and(|i| i >= width) {
                    continue;
                }
                width
            }
            _ => continue,
        };
        let area = match create.as_str() {
            "RegionEntireMap" if arg.is_empty() => format!("{create}()"),
            "RegionFromId" if arg.parse::<i32>().is_ok_and(|id| id > 0) => {
                format!("{create}({arg})")
            }
            _ => continue,
        };
        result.push((field.path.clone(), (size, player.clone(), area)));
    }
    result
}

pub struct Output {
    pub source: String,
    pub owners: HashMap<String, String>,
}

pub fn emit(recipes: Fixed, transformed: &str) -> Output {
    let mut owners = HashMap::new();
    if recipes.is_empty() {
        return Output {
            source: String::new(),
            owners,
        };
    }
    let parts = sections(galaxy!("VisionFixed50"));
    let (mut native, mut forwarded) = (false, false);
    let mut prev = "";
    for token in tokens(transformed) {
        let Ok(value) = token else {
            native = true;
            break;
        };
        if value.text == "(" {
            native |= prev == "VisRevealerDestroy";
            forwarded |= prev == "UMSR_DropVision";
        }
        prev = value.text;
    }
    if native {
        let source = if forwarded {
            format!("{}\n", parts["forward"])
        } else {
            String::new()
        };
        return Output { source, owners };
    }
    let (mut drop, mut save, mut load) = (vec![], vec![], vec![]);
    for (path, (width, player, area)) in recipes {
        let key = format!("\"Vision{}\"", fingerprint(&format!("{path}{area}")));
        let field = path.replace("[i0]", "[i]");
        let check = if width == 0 && player != "0" {
            format!("\n{}", render(parts["positive"], &[("key", &key)]))
        } else {
            String::new()
        };
        let size = width.to_string();
        let kind = if width == 0 { "scalar" } else { "grid" };
        for (stage, lines) in [
            ("Drop", &mut drop),
            ("Save", &mut save),
            ("Load", &mut load),
        ] {
            let name = format!("{kind}{stage}");
            lines.push(render(
                parts[name.as_str()],
                &[
                    ("field", &field),
                    ("player", &player),
                    ("area", &area),
                    ("key", &key),
                    ("check", &check),
                    ("size", &size),
                ],
            ));
        }
        owners.insert(
            declaration(&path),
            format!("Tracked creation and release for {area}. Explored fog is engine-owned."),
        );
    }
    let source = render(
        parts["workers"],
        &[
            ("drop", &drop.join("\n")),
            ("save", &save.join("\n")),
            ("load", &load.join("\n")),
        ],
    ) + "\n";
    Output { source, owners }
}
