//! Match only complete direct statements selected by Recovery. Keep gaps
//! between siblings byte-for-byte, including the original GUI line endings.
use super::{
    comment,
    replay::{token, Journal},
};
use crate::{
    calls::{arguments, Syntax},
    keys::fingerprint,
    source::ScalarText,
    templates::{fill, sections},
    Kind,
};
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

pub(super) fn snippet(key: &str, values: &[(&str, &str)]) -> String {
    static SOURCE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    let templates = SOURCE.get_or_init(|| sections(galaxy!("PresentationActions")));
    fill(templates[key], values)
}

pub type Statement = (usize, usize, String);
struct Action<'a> {
    index: usize,
    name: &'a str,
    pad: &'a str,
    raw: &'a str,
}

fn chunks<'a>(
    body: &'a str,
    sites: &'a [Statement],
) -> Result<(Vec<String>, Vec<Action<'a>>), String> {
    let source = ScalarText::new(body);
    let len = body.chars().count();
    let mut previous = 0;
    let mut lines = Vec::new();
    let mut actions = Vec::new();
    for (lo, hi, name) in sites {
        if lo >= hi || *hi > len || source.byte(*lo) < previous {
            return Err("Invalid visual statement span".into());
        }
        let gap = &body[previous..source.byte(*lo)];
        let tail = gap.rsplit('\n').next().unwrap();
        let pad = if tail.trim().is_empty() { tail } else { "" };
        if gap.len() > pad.len() {
            lines.push(gap[..gap.len() - pad.len()].to_owned())
        }
        let statement = source.slice(*lo, *hi);
        if !name.is_empty() {
            let syntax = Syntax::parse(statement)?;
            let ts = &syntax.items;
            if ts.len() < 3
                || ts[0].text != name
                || ts[1].text != "("
                || syntax.closes[1] + 1 < ts.len() - 1
            {
                return Err(format!("Invalid visual call span for {name}"));
            }
            let view = ScalarText::new(statement);
            let raw = view.slice(ts[1].end, ts[syntax.closes[1]].start);
            actions.push(Action {
                index: lines.len(),
                name,
                pad,
                raw,
            });
        }
        let rest = &body[source.byte(*hi)..];
        let trimmed = rest.trim_start_matches([' ', '\t']);
        let end = trimmed
            .strip_prefix("\r\n")
            .or_else(|| trimmed.strip_prefix('\n'));
        previous = end.map_or(source.byte(*hi), |tail| body.len() - tail.len());
        lines.push(body[source.byte(*lo) - pad.len()..previous].to_owned());
    }
    lines.push(body[previous..].to_owned());
    Ok((lines, actions))
}

/// Destruction of a UI handle cannot change the event or inventory owner.
/// Accept only nested read-only calls with the right arity. A user function
/// in any position may advance a cursor and must stay single-evaluation.
fn player_selector(tree: &Syntax<'_>, mut start: usize, mut stop: usize) -> bool {
    let ts = &tree.items;
    let mut unit = false;
    while start + 3 <= stop && ts[start + 1].text == "(" && tree.closes[start + 1] + 1 == stop {
        let name = ts[start].text;
        if start + 3 == stop {
            return if unit {
                matches!(
                    name,
                    "EventUnit" | "EventUnitTargetUnit" | "EventUnitInventoryItem"
                )
            } else {
                matches!(
                    name,
                    "EventPlayer" | "PlayerGroupLoopCurrent" | "PlayerGroupLoopCurrentDeprecated"
                )
            };
        }
        if name
            != if unit {
                "UnitInventoryUnit"
            } else {
                "UnitGetOwner"
            }
        {
            return false;
        }
        unit = true;
        start += 2;
        stop -= 1;
    }
    false
}

fn stable_field(text: &str, action: &str) -> bool {
    if !text.starts_with("gv_") || comment(text) {
        return false;
    }
    let Ok(tree) = Syntax::parse(text) else {
        return false;
    };
    let ts = &tree.items;
    if ts.is_empty() || ts[0].kind != Kind::Name {
        return false;
    }
    let mut i = 1;
    while i < ts.len() {
        if ts[i].text == "." && ts.get(i + 1).is_some_and(|t| t.kind == Kind::Name) {
            i += 2;
        } else if ts[i].text == "[" {
            let end = tree.closes[i];
            let sub = &ts[i + 1..end];
            let literal = sub.len() == 1 && sub[0].text.bytes().all(|b| b.is_ascii_digit());
            let cursor =
                action == "TimerWindowDestroy" && sub.len() == 1 && sub[0].kind == Kind::Name;
            let event = matches!(action, "PingDestroy" | "TimerWindowDestroy")
                && player_selector(&tree, i + 1, end);
            if !(literal || cursor || event) {
                return false;
            }
            i = end + 1;
        } else {
            return false;
        }
    }
    true
}

fn atom(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|x| x.is_ascii_alphanumeric() || x == b'_')
}
fn numeric_call(s: &str, head: &str) -> bool {
    s.strip_prefix(head)
        .and_then(|v| v.strip_suffix(')'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}
fn template(args: &[&str]) -> bool {
    let literal = |s: &str| {
        s.strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .is_some_and(atom)
    };
    match args {
        [model, point] => literal(model) && numeric_call(point, "PointFromId("),
        [scope, model, "null", "null", "null"] => {
            literal(model)
                && scope.strip_suffix("))").is_some_and(|s| {
                    numeric_call(s, "ActorScopeFromActor(ActorFromDoodad(DoodadFromId(")
                })
        }
        _ => false,
    }
}
fn actor_slot(statement: &str) -> Option<&str> {
    let (path, rhs) = statement.trim().split_once('=')?;
    let path = path.trim();
    (matches!(
        rhs.trim(),
        "ActorLastCreated();" | "libNtve_gf_ActorLastCreated();"
    ) && stable_field(path, "actor"))
    .then_some(path)
}

fn bound_player<'a>(name: &str, args: &[&'a str]) -> Option<&'a str> {
    match (name, args) {
        ("PlayerSetBounds", [_, _]) | ("CameraSetBounds", [_, _, "true" | "false"]) => {}
        _ => return None,
    }
    if args[1] != "RegionEntireMap()" && !numeric_call(args[1], "RegionFromId(") {
        return None;
    }
    let id = args[0]
        .strip_prefix("PlayerGroupSingle(")
        .and_then(|x| x.strip_suffix(')'))
        .unwrap_or(args[0]);
    (id == "uwEventPlayer" || (id.starts_with("auto") && id.ends_with("_var") && atom(id)))
        .then_some(id)
}

fn allowed(name: &str) -> bool {
    [
        "libNtve_gf_",
        "libVCMI_gf_",
        "Actor",
        "GameSetLighting",
        "EnvironmentShow",
        "FogSetDensity",
        "UISet",
        "CinematicFade",
        "CutsceneFade",
        "TerrainShowRegion",
        "RegionPlayableMapSet",
        "CameraSetBounds",
        "PlayerSetBounds",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
}

pub fn observe(
    body: &str,
    sites: &[Statement],
    vision: bool,
    doodads: &BTreeSet<i32>,
    mut closed: impl FnMut(&str) -> Result<bool, String>,
) -> Result<(String, Journal), String> {
    let (mut lines, actions) = chunks(body, sites)?;
    let mut journal = Journal::default();
    for Action {
        index: i,
        name,
        pad,
        raw,
    } in actions
    {
        let args = arguments(raw)?;
        let line = lines[i].trim();
        if matches!(name, "libNtve_gf_CreateActorAtPoint" | "ActorCreate") && template(&args) {
            if let Some(slot) = lines.get(i + 1).and_then(|s| actor_slot(s)) {
                let prop = fingerprint(&format!("actor:{slot}"));
                let key = fingerprint(&format!("{slot}{line}"));
                journal.actors.push((slot.into(), prop.clone()));
                journal
                    .recipes
                    .push((key.clone(), format!("{line} {}", lines[i + 1].trim())));
                let mark = snippet("observe", &[("prop", &prop), ("key", &key)]);
                lines[i + 1] = format!("{}\n{pad}{mark}\n", lines[i + 1].trim_end());
                journal.counts.push("ActorTemplate".into());
                continue;
            }
        }
        if name == "ActorSend"
            && args.len() == 2
            && args[1] == "\"Destroy\""
            && stable_field(args[0], "actor")
            && !comment(line)
        {
            let prop = fingerprint(&format!("actor:{}", args[0]));
            let drop = snippet("drop_actor", &[("field", args[0])]);
            let mark = snippet("observe", &[("prop", &prop), ("key", "absent")]);
            lines[i] = format!("{pad}{drop}\n{pad}{mark}\n");
            journal.counts.push("ActorRetire".into());
            continue;
        }
        if vision && name == "VisRevealerDestroy" {
            lines[i] = lines[i].replacen(name, "UMSR_DropVision", 1);
        } else if matches!(
            name,
            "TimerWindowDestroy" | "ObjectiveDestroy" | "PingDestroy"
        ) {
            if comment(line) || !stable_field(raw.trim(), name) {
                continue;
            }
            let drop = snippet("drop_handle", &[("field", raw), ("action", name)]);
            lines[i] = format!("{pad}{drop}\n");
        } else if !allowed(name) {
            continue;
        } else if let Some(player) = bound_player(name, &args) {
            // The token may also occur inside a comment before this operand.
            if comment(line) {
                continue;
            }
            let mut added = String::new();
            for seat in 1..16 {
                let id = seat.to_string();
                let call = line.replacen(player, &id, 1);
                let key = format!("{name}:{}", args[0].replacen(player, &id, 1));
                let mark = journal.record(call, &key);
                let condition = snippet(
                    "seat",
                    &[("player", player), ("seat", &id), ("mark", &mark)],
                );
                added.push_str(&format!("{pad}{condition}\n"));
            }
            lines[i].push_str(&added);
        } else if let Some(placed) = journal.placed(name, &args, doodads, pad, &mut closed)? {
            lines[i] = format!("{}\n{placed}", lines[i].trim_end());
        } else if let Some(property) = token(name, &args, &mut closed)? {
            let key = fingerprint(line);
            let replay = if matches!(name, "CinematicFade" | "CutsceneFade") {
                if args.len() < 3 {
                    continue;
                }
                let mut values = args;
                values[1] = "0.0";
                *values.last_mut().unwrap() = "false";
                format!("{name}({});", values.join(","))
            } else {
                line.to_owned()
            };
            journal.recipes.push((key.clone(), replay));
            let mark = snippet(
                "observe",
                &[("prop", &fingerprint(&property)), ("key", &key)],
            );
            lines[i] = format!("{}\n{pad}{mark}\n", lines[i].trim_end());
        } else {
            continue;
        }
        journal.counts.push(name.into());
    }
    Ok((lines.concat(), journal))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(s: &str, name: &str) -> String {
        observe(
            s,
            &[(0, s.chars().count(), name.into())],
            false,
            &BTreeSet::new(),
            |_| Ok(true),
        )
        .unwrap()
        .0
    }
    #[test]
    fn computed_window_selector_is_not_replayed() {
        let call = "TimerWindowDestroy(gv_win[Next()]);";
        assert_eq!(run(call, "TimerWindowDestroy"), call);
        assert!(
            run("TimerWindowDestroy(gv_win[i]);", "TimerWindowDestroy").contains("gv_win[i]=0;")
        );
    }
    #[test]
    fn nested_read_only_indices_are_distinct_from_computed_indices() {
        let name = "TimerWindowDestroy";
        let target = "gv_w[UnitGetOwner(UnitInventoryUnit(EventUnitInventoryItem()))].slot";
        let source = format!("{name}({target});");
        assert!(run(&source, name).contains(&format!("{target}=0;")));
        for arg in [
            "Advance()",
            "EventUnit(),Next()",
            "EventUnit()+Next()",
            "EventUnit(Next())",
        ] {
            let code = source.replace("EventUnitInventoryItem()", arg);
            assert_eq!(run(&code, name), code);
        }
        let code = "TimerWindowDestroy /* retain */ (gv_w);";
        assert_eq!(run(code, name), code);
    }

    #[test]
    fn actor_messages_must_be_literals_and_variables_must_be_closed() {
        assert_eq!(
            token(
                "ActorSend",
                &["ActorFromDoodad(DoodadFromId(7))", "\"SetScale 2\""],
                &mut |_| Ok(true)
            )
            .unwrap()
            .as_deref(),
            Some("SetScale:ActorFromDoodad(DoodadFromId(7))")
        );
        assert!(token(
            "ActorSend",
            &["ActorFromDoodad(Select())", "\"SetScale 2\""],
            &mut |_| Ok(true)
        )
        .unwrap()
        .is_none());
        assert!(token(
            "ActorSend",
            &["ActorFromDoodad(DoodadFromId(7))", "\"SetScale 2\""],
            &mut |_| Ok(false)
        )
        .unwrap()
        .is_none());
    }
    #[test]
    fn seat_projection_changes_only_the_player_operand() {
        let s = "CameraSetBounds(PlayerGroupSingle(uwEventPlayer), RegionEntireMap(), true);";
        let (_, output) = observe(
            s,
            &[(0, s.len(), "CameraSetBounds".into())],
            false,
            &BTreeSet::new(),
            |_| Ok(true),
        )
        .unwrap();
        assert_eq!(output.recipes.len(), 15);
        assert!(output.recipes[14].1.contains("PlayerGroupSingle(15)"));
    }
}
