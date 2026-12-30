//! Capture an owned floating text tag across one delay. Work on typed
//! continuation siblings: two adjacent source lines may be different arms.
use super::continuation::{edit::statement, Program, Row};
use crate::{
    calls::Syntax,
    liveness::{locals::Storage, Live},
    source::ScalarText,
    templates::{fill, sections},
};
use std::{collections::HashMap, sync::LazyLock};

pub(super) static PARTS: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| sections(galaxy!("FrameCaption")));

fn call(row: &Row) -> Option<(&str, Vec<&str>)> {
    if !statement(row) {
        return None;
    }
    let tree = Syntax::parse(&row.1).ok()?;
    let c = tree.calls("TextTag").next()?;
    if c.index != 0 || tree.items.len() != c.after + 1 || tree.items[c.after].text != ";" {
        return None;
    }
    let text = ScalarText::new(&row.1);
    let params = c.spans.iter().map(|&(a, b)| text.slice(a, b)).collect();
    Some((c.name, params))
}

fn last(expr: &str) -> bool {
    Syntax::parse(expr).is_ok_and(|s| {
        s.items
            .iter()
            .map(|t| t.text)
            .eq(["TextTagLastCreated", "(", ")"])
    })
}

#[derive(Default)]
struct Recipe {
    cells: Vec<(&'static str, String)>,
    remaining: String,
    edits: Vec<(usize, String)>,
    replay: Vec<String>,
}

impl Recipe {
    fn capture(&mut self, kind: &'static str, expr: &str, out: &mut String) -> String {
        let name = format!("uwCaptionArg{}", self.cells.len());
        self.cells.push((kind, name.clone()));
        out.push_str(&fill(PARTS["capture"], &[("var", &name), ("value", expr)]));
        name
    }

    fn from(program: &Program, ids: &[usize], delay: &str) -> Option<Self> {
        let (&start, setters) = ids.split_first()?;
        let ("TextTagCreate", args) = call(&program.rows[start])? else {
            return None;
        };
        let kinds = [
            "text",
            "int",
            "point",
            "fixed",
            "bool",
            "bool",
            "playergroup",
        ];
        if args.len() != kinds.len() {
            return None;
        }
        let mut r = Self::default();
        let mut first = String::new();
        let vars = kinds
            .into_iter()
            .zip(args)
            .map(|(kind, arg)| r.capture(kind, arg, &mut first))
            .collect::<Vec<_>>();
        let create = fill(PARTS["create"], &[("args", &vars.join(","))]);
        first.push_str(&create);
        r.replay.push(create);
        r.edits.push((start, first));
        r.remaining = "uwDelay".into();
        let mut duration = false;
        for &idx in setters {
            let (func, args) = call(&program.rows[idx])?;
            let [who, which, expr] = args.as_slice() else {
                return None;
            };
            if !last(who) {
                return None;
            }
            let mut line = String::new();
            if func == "TextTagAttachToUnit" {
                let unit = r.capture("visualunit", which, &mut line);
                let offset = r.capture("fixed", expr, &mut line);
                let attach = fill(PARTS["attach"], &[("unit", &unit), ("offset", &offset)]);
                line.push_str(&attach);
                r.edits.push((idx, line));
                r.replay.push(attach);
                continue;
            }
            let (value, replay) = match (func, *which) {
                ("TextTagSetTime", "c_textTagTimeDuration") if !duration => {
                    duration = true;
                    if *expr != delay {
                        let time = r.capture("fixed", expr, &mut line);
                        r.remaining = format!("({time}-({delay}-uwDelay))");
                        (time, r.remaining.clone())
                    } else {
                        (delay.to_string(), "uwDelay".to_string())
                    }
                }
                ("TextTagSetTime", "c_textTagTimeFadeOut")
                | ("TextTagSetColor", "c_textTagColorText") => {
                    let kind = if func == "TextTagSetColor" {
                        "color"
                    } else {
                        "fixed"
                    };
                    let v = r.capture(kind, expr, &mut line);
                    (v.clone(), v)
                }
                _ => return None,
            };
            let setter = |v: &str| {
                fill(
                    PARTS["setter"],
                    &[("func", func), ("which", which), ("value", v)],
                )
            };
            line.push_str(&setter(&value));
            r.edits.push((idx, line));
            r.replay.push(setter(&replay));
        }
        // Some maps rely solely on explicit cleanup after Wait, without
        // setting a native duration at all. The delay still owns this tag.
        Some(r)
    }
}

/// A plain integer slot would hold an ID from another game. Only the recipe
/// enters the schema. The running ID is local and is retired before rollover.
pub fn bind(
    program: &mut Program,
    storage: &mut Storage,
    required: &mut Live,
    replay: &mut Vec<String>,
) -> Result<(), String> {
    let Some(sites) = sites(program)? else {
        return unowned(program, storage, replay);
    };
    if sites.is_empty() {
        return Ok(());
    }
    if storage.declarations.iter().any(|d| d.contains("uwCaption"))
        || program.rows.iter().any(|r| r.1.contains("uwCaption"))
    {
        return Err("reserved caption local collision".into());
    }
    storage.declarations.push(PARTS["local"].into());
    // A worker can contain hundreds of consecutive captions. Reuse a
    // single typed layout, since only one instruction can be parked at once.
    for &(kind, ref name) in &sites[0].recipe.cells {
        let ty = super::slots::storage_type(kind);
        storage.declarations.push(format!("{ty} {name};"));
        storage.variables.push((kind.into(), name.clone()));
    }
    for Site { wait, end, recipe } in sites {
        let pc = program.rows[wait].0;
        required
            .entry(pc)
            .or_default()
            .extend(recipe.cells.into_iter().map(|(_, n)| n));
        for (i, line) in recipe.edits {
            program.rows[i].1 = line;
        }
        program.rows[wait].2.push("caption".into());
        program.rows[end].1 = PARTS["finish"].into();
        replay.push(fill(
            PARTS["replay"],
            &[
                ("pc", &pc.to_string()),
                ("make", &recipe.replay.join("\n    ")),
                ("remaining", &recipe.remaining),
            ],
        ));
    }
    Ok(())
}

struct Site {
    wait: usize,
    end: usize,
    recipe: Recipe,
}

fn sites(program: &Program) -> Result<Option<Vec<Site>>, String> {
    let mut sites: Vec<Site> = Vec::new();
    for siblings in program.blocks()? {
        for (idx, &end) in siblings.iter().enumerate() {
            let Some(("TextTagDestroy", args)) = call(&program.rows[end]) else {
                continue;
            };
            if args.len() != 1 || !last(args[0]) {
                continue;
            }
            let Some((&wait, before)) = siblings[..idx].split_last() else {
                return Ok(None);
            };
            let (_, clock, args) = &program.rows[wait];
            let [delay] = args.as_slice() else {
                return Ok(None);
            };
            let delay = delay.trim();
            if !matches!(clock.as_str(), "real" | "game")
                || !delay.parse::<f64>().is_ok_and(|v| v.is_finite() && v > 0.0)
            {
                return Ok(None);
            }
            let Some(start) = before
                .iter()
                .rposition(|&i| call(&program.rows[i]).is_some_and(|(n, _)| n == "TextTagCreate"))
            else {
                return Ok(None);
            };
            let Some(recipe) = Recipe::from(program, &before[start..], delay) else {
                return Ok(None);
            };
            if sites
                .first()
                .is_some_and(|s| s.recipe.cells != recipe.cells)
            {
                return Ok(None);
            }
            sites.push(Site { wait, end, recipe });
        }
    }
    // A different type of suspension cannot inherit these bank cells.
    Ok((sites.len() == program.count).then_some(sites))
}

/// Legacy visual scripts may have a shared or animated caption, with no
/// private constructor at the suspension. A resumed callback must not remove
/// a different player's most recent caption. Keep the original calls on
/// ordinary entry and publish the visual limitation separately.
fn unowned(
    program: &mut Program,
    storage: &mut Storage,
    replay: &mut Vec<String>,
) -> Result<(), String> {
    let mut guarded = false;
    for row in &mut program.rows {
        let Some((name, params)) = call(row) else {
            continue;
        };
        if name == "TextTagCreate" {
            // A new creation after resume establishes a fresh local owner.
            row.1 = fill(PARTS["new"], &[("call", &row.1)]);
            guarded = true;
        } else if name == "TextTagDestroy" && params.len() == 1 && last(params[0]) {
            row.1 = fill(PARTS["keep"], &[("call", &row.1)]);
            guarded = true;
        } else if name.starts_with("TextTagSet")
            && params.first().is_some_and(|s| last(s))
            && params
                .iter()
                .skip(1)
                .all(|s| Syntax::parse(s).is_ok_and(|t| t.items.len() == 1))
        {
            // Pure arguments can safely be skipped when the owner is absent.
            row.1 = fill(PARTS["property"], &[("call", &row.1)]);
            guarded = true;
        }
    }
    if guarded {
        if storage.declarations.iter().any(|d| d.contains("uwCaption")) {
            return Err("reserved caption local collision".into());
        }
        storage.declarations.push(PARTS["unowned"].into());
        replay.push(PARTS["unpin"].into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        effects::Effects,
        frames::{
            allocation::Stores,
            continuation::{emit, lower},
        },
    };

    const SOURCE: &str = r#"if (enabled) {
TextTagCreate(PlayerName(p),NextSize(),Point(3,4),2.0,true,false,PlayerGroupSingle(p));
TextTagSetColor(TextTagLastCreated(),c_textTagColorText,NextColor());
TextTagSetTime(TextTagLastCreated(),c_textTagTimeFadeOut,1.0);
TextTagSetTime(TextTagLastCreated(),c_textTagTimeDuration,2.0);
Wait(2.0,c_timeReal);
TextTagDestroy(TextTagLastCreated());
Reward();
}"#;

    #[test]
    fn caption_owns_the_handle_but_only_saves_inputs() {
        let mut p = lower(SOURCE, &Default::default(), &Effects::catalog()).unwrap();
        let mut store = Storage::default();
        let mut live = Live::new();
        let mut replay = vec![];
        bind(&mut p, &mut store, &mut live, &mut replay).unwrap();
        assert_eq!(store.variables.len(), 9);
        assert!(store
            .variables
            .iter()
            .all(|(_, name)| name != "uwCaptionId" && live[&1].contains(name)));
        let script = emit::render(
            &p.rows,
            &emit::Worker::default(),
            &Stores::default(),
            String::new(),
            false,
        )
        .unwrap()
        .join("\n");
        assert!(script.contains("UMSW_CaptionPin(uwSlot,uwCaptionId)"));
        assert!(!script.contains("TextTagLastCreated"));
        let restored = replay.join("\n");
        assert!(restored.contains("c_textTagTimeDuration,uwDelay"));
        for call in ["PlayerName(", "NextSize(", "NextColor(", "Reward("] {
            assert_eq!(script.matches(call).count(), 1);
            assert!(!restored.contains(call));
        }
    }

    #[test]
    fn caption_without_a_native_expiry_still_has_an_explicit_owner() {
        let src = SOURCE
            .lines()
            .filter(|l| !l.starts_with("TextTagSet"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut p = lower(&src, &Default::default(), &Effects::catalog()).unwrap();
        let mut replay = vec![];
        bind(
            &mut p,
            &mut Storage::default(),
            &mut Live::new(),
            &mut replay,
        )
        .unwrap();
        assert_eq!(replay.len(), 1);
        assert!(replay[0].contains("TextTagCreate("));
        assert!(!replay[0].contains("TextTagSetTime("));
    }
    #[test]
    fn repeated_captions_share_cells_and_resume_only_their_own_site() {
        // Sibling blocks can be visited in stack order. Each continuation must
        // match its source delay even when the recipes have the same layout.
        let script = (3..=5)
            .map(|delay| SOURCE.replace("Wait(2.0", &format!("Wait({delay}.0")))
            .collect::<Vec<_>>()
            .join("\n");
        let mut p = lower(&script, &Default::default(), &Effects::catalog()).unwrap();
        let mut store = Storage::default();
        let mut replay = vec![];
        bind(&mut p, &mut store, &mut Live::new(), &mut replay).unwrap();
        assert_eq!(store.variables.len(), 10);
        assert_eq!(replay.len(), 3);
        for pc in 1..=3 {
            let guard = format!("uwPc=={pc} && (uwCaptionArg9-({}.0-uwDelay))", pc + 2);
            assert_eq!(replay.iter().filter(|s| s.contains(&guard)).count(), 1);
        }
    }

    #[test]
    fn caption_rejects_split_owners_and_unmatched_lifetimes() {
        for src in [
            SOURCE.replace("Wait(2.0", "Wait(Dynamic()"),
            SOURCE.replace("Wait(", "}\nif (other) {\nWait("),
            SOURCE.replace("Wait(", "AnotherAction();\nWait("),
            SOURCE.replace("TextTagSetColor", "TextTagSetText"),
        ] {
            let mut p = lower(&src, &Default::default(), &Effects::catalog()).unwrap();
            assert!(sites(&p).unwrap().is_none());
            let mut store = Storage::default();
            let mut replay = vec![];
            bind(&mut p, &mut store, &mut Live::new(), &mut replay).unwrap();
            assert!(store.variables.is_empty());
            assert!(p
                .rows
                .iter()
                .any(|r| r.1.contains("else if (!uwCaptionResumed)")));
            assert_eq!(replay, [PARTS["unpin"]]);
        }
    }
}
