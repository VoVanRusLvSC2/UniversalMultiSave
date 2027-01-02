//! Rectangle geometry, the current playable bounds and the ordered terrain
//! overrides have distinct lifetimes. Sample overrides at their call site.
use super::super::{
    handles::{ident, once},
    lifecycle::Hooks,
};
use crate::{
    field_schema::Schema,
    frames::registrations::patch,
    packed::{tokens, Words},
    vision::camera,
};
use std::collections::BTreeSet;

const JOURNAL: &str = galaxy!("TerrainJournal117");
const REPLAY: &str = galaxy!("TerrainReplay117");
const TAG: &str = "RegionEffects117\tregion\t";
const CAPTURE: &str = r#"if(!UMS117_Terrain(0)){DataTableSetString(true,"UMS.Block","Invalid terrain history");return false;}"#;
const PREFLIGHT: &str = r#"if(!UMS117_Terrain(1)){DataTableSetString(true,"UMS.Block","Invalid terrain record");return false;}"#;
const RESTORE: &str = r#"if(!UMS117_Terrain(2)){DataTableSetString(true,"UMS.VerifyError","Terrain restoration failed");return false;}"#;

fn candidates(rows: &[String]) -> BTreeSet<&str> {
    rows.iter()
        .filter_map(|s| {
            let mut cols = s.strip_prefix("MixedRect49\tregion\t")?.split('\t');
            let path = cols.next()?;
            let ids = cols.next()?;
            if !ident(path) || ids.is_empty() {
                return None;
            }
            let calls = cols.collect::<Vec<_>>();
            if !calls.contains(&"RegionPlayableMapSet/1/0")
                || !calls.contains(&"CameraSetBounds/3/1")
                || !calls.contains(&"VisRevealerCreate/2/1")
                || calls.iter().any(|s| {
                    !matches!(
                        *s,
                        "RegionPlayableMapSet/1/0"
                            | "CameraSetBounds/3/1"
                            | "VisRevealerCreate/2/1"
                            | "TerrainShowRegion/2/0"
                            | "VisExploreArea/4/1"
                            | "UnlistedOrigin"
                    )
                })
            {
                return None;
            }
            if calls.contains(&"UnlistedOrigin")
                && (!rows
                    .iter()
                    .any(|r| r.starts_with(&format!("RectangleWitness50\t{path}\t")))
                    || !rows.contains(&format!("RectangleVision50\t{path}")))
            {
                return None;
            }
            Some(path)
        })
        .collect()
}

fn lower(src: &str, paths: &BTreeSet<&str>) -> Result<Option<(String, usize)>, String> {
    if !src.contains("TerrainShowRegion") {
        return Ok(Some((src.into(), 0)));
    }
    let bom = usize::from(src.starts_with('\u{feff}'));
    let syntax = crate::calls::Syntax::parse(src.trim_start_matches('\u{feff}'))?;
    let t = &syntax.items;
    let mut edits = vec![];
    for (i, item) in t.iter().enumerate() {
        if item.text != "TerrainShowRegion" {
            continue;
        }
        if i == 0
            || !matches!(t[i - 1].text, "{" | ";" | "}")
            || t.get(i + 1).map(|t| t.text) != Some("(")
        {
            return Ok(None);
        }
        let Some(close) = syntax.closing_token(i + 1) else {
            return Ok(None);
        };
        let args = t[i + 2..close].iter().map(|t| t.text).collect::<Vec<_>>();
        let [area @ .., ",", "true" | "false"] = args.as_slice() else {
            return Ok(None);
        };
        let call = match area {
            ["RegionEntireMap" | "UMSR47_RegionEntireMap", "(", ")"] => "UMS117_All",
            [name] if paths.contains(name) => "UMS117_Part",
            ["RegionRect" | "UMSR47_RegionRect", "(", .., ")"]
                if syntax.closing_token(i + 3) == Some(close - 3) =>
            {
                "UMS117_Part"
            }
            _ => return Ok(None),
        };
        edits.push((item.start + bom, item.end + bom, call.into()));
    }
    let count = edits.len();
    Ok(Some((patch(src, edits)?, count)))
}

fn bound(words: Words, rows: &[String], path: &str) -> bool {
    let prefix = format!("MixedRect49\tregion\t{path}\t");
    let Some(row) = rows.iter().find(|r| r.starts_with(&prefix)) else {
        return false;
    };
    let requires = |effect: &str| row.split('\t').any(|cell| cell == effect);
    let player = |name: &str, tail: &[&str]| {
        words.windows(5 + tail.len()).any(|w| {
            w[0] == name
                && w[1] == "("
                && ident(w[2])
                && w[3] == ","
                && w[4] == path
                && &w[5..] == tail
        })
    };
    words
        .windows(4)
        .any(|w| w == ["UMSX_RegionPlayableMapSet", "(", path, ")"])
        && words.windows(10).any(|w| {
            w == [
                "UMS49_CameraSetBounds",
                "(",
                "PlayerGroupAll",
                "(",
                ")",
                ",",
                path,
                ",",
                "true",
                ")",
            ]
        })
        && player("UMSR47_VisRevealerCreate", &[")"])
        && (!requires("VisExploreArea/4/1")
            || player("UMSX_VisExploreArea", &[",", "false", ",", "false", ")"]))
        && (!requires("TerrainShowRegion/2/0")
            || words.windows(6).any(|w| {
                w[..4] == ["UMS117_Part", "(", path, ","]
                    && matches!(w[4], "true" | "false")
                    && w[5] == ")"
            }))
}

// The generic presentation pass also records constant full-map calls.
// Leave its key dispatch intact, but don't apply an older reset after
// the ordered journal has replayed the smaller overrides.
fn supersede(repaint: &str) -> Result<Option<String>, String> {
    let syntax = crate::calls::Syntax::parse(repaint)?;
    let mut edits = Vec::new();
    let t = &syntax.items;
    for (i, item) in t.iter().enumerate() {
        if item.text != "TerrainShowRegion" {
            continue;
        }
        let Some(site) = t.get(i..i + 9) else {
            return Ok(None);
        };
        let call = site.iter().map(|t| t.text).collect::<Vec<_>>();
        if i == 0
            || t[i - 1].text != "{"
            || !matches!(
                call.as_slice(),
                [
                    "TerrainShowRegion",
                    "(",
                    "RegionEntireMap",
                    "(",
                    ")",
                    ",",
                    "true" | "false",
                    ")",
                    ";"
                ]
            )
        {
            return Ok(None);
        }
        edits.push((item.start, site[8].end, String::new()));
    }
    patch(repaint, edits).map(Some)
}

pub fn install(
    src: &mut String,
    frames: &mut String,
    repaint: &mut String,
    rows: &mut Vec<String>,
    schema: &mut Schema,
    checks: &mut Vec<String>,
    hooks: &mut Hooks,
) -> Result<Option<String>, String> {
    let paths = candidates(rows);
    if paths.is_empty()
        || !paths.iter().any(|p| {
            rows.iter().any(|s| {
                s.starts_with(&format!("MixedRect49\tregion\t{p}\t"))
                    && s.contains("TerrainShowRegion/2/0")
            })
        })
    {
        return Ok(None);
    }
    let Some((mut code, n)) = lower(src, &paths)? else {
        return Ok(None);
    };
    let Some((runtime, m)) = lower(frames, &paths)? else {
        return Ok(None);
    };
    let Some(at) = camera::native_header(&code) else {
        return Ok(None);
    };
    if n + m == 0 || !code.is_char_boundary(at) {
        return Ok(None);
    }
    let targets = paths.into_iter().map(str::to_owned).collect::<Vec<_>>();
    let mut effects = tokens(code.trim_start_matches('\u{feff}'))?;
    effects.extend(tokens(&runtime)?);
    if targets.iter().any(|path| !bound(&effects, rows, path)) {
        return Ok(None);
    }
    let mut changes = vec![];
    for path in &targets {
        let prefix = format!("Partial\tregion\t{path}\tPlaced ID or constructed rectangle");
        let Some(i) = rows.iter().position(|s| s.starts_with(&prefix)) else {
            return Ok(None);
        };
        changes.push((i,format!("Supported\tregion\t{path}\tPlaced ID or constructed rectangle. Geometry, playable bounds, camera journal, terrain overrides and vision bindings checked.")));
    }
    let Some(visual) = supersede(repaint)? else {
        return Ok(None);
    };
    code.insert_str(at, &format!("\n{JOURNAL}\n"));
    *repaint = visual;
    *src = code;
    *frames = runtime;
    for (i, text) in changes {
        rows[i] = text
    }
    for path in targets {
        rows.push(format!("{TAG}{path}\t{}", n + m))
    }
    schema.add("region-terrain-117", &[]);
    checks.push(PREFLIGHT.into());
    hooks
        .entry("capture".into())
        .or_default()
        .push(CAPTURE.into());
    hooks
        .entry("restore".into())
        .or_default()
        .push(RESTORE.into());
    Ok(Some(REPLAY.into()))
}

pub fn verify(words: Words, rows: &[String]) -> Result<(), String> {
    let records = rows
        .iter()
        .filter_map(|r| r.strip_prefix(TAG))
        .collect::<Vec<_>>();
    if records.is_empty() {
        if words.contains(&"UMS117_Terrain") {
            return Err("Unreported terrain journal".into());
        }
        return Ok(());
    }
    let mut paths = candidates(rows);
    let mut calls = 0usize;
    let journal = once(words, JOURNAL)?;
    for src in [
        REPLAY,
        CAPTURE,
        RESTORE,
        PREFLIGHT,
        "UMS49_CameraIO(true)",
        "UMSR47_LoadVision();",
    ] {
        once(words, src)?;
    }
    for (i, &v) in words.iter().enumerate() {
        if v == "TerrainShowRegion" && !journal.contains(&i) {
            return Err("Unobserved terrain override".into());
        }
        if matches!(v, "UMS117_All" | "UMS117_Part") {
            calls += 1
        }
    }
    let expected = calls
        .checked_sub(4)
        .filter(|n| *n > 0)
        .ok_or("Missing terrain overrides")?;
    for row in records {
        let (path, n) = row.split_once('\t').ok_or("Malformed terrain record")?;
        if !paths.remove(path)
            || n != expected.to_string()
            || !rows.iter().any(|s| {
                s.starts_with(&format!(
                    "Supported\tregion\t{path}\tPlaced ID or constructed rectangle."
                ))
            })
        {
            return Err(format!("Invalid terrain binding {path}"));
        }
        if !bound(words, rows, path) || !rows.contains(&format!("VisionField54\t{path}")) {
            return Err(format!("Incomplete region effects {path}"));
        }
    }
    if !paths.is_empty() {
        return Err("Missing terrain binding".into());
    }
    Ok(())
}
