//! The early camera journal may coexist with per-seat restoration. Replaying
//! it again in the late terrain stage silently overwrites the restored bounds.
use super::{invalid, io, phases, stream, Value};

fn count(words: &[&str], pattern: &[&str]) -> usize {
    words
        .windows(pattern.len())
        .filter(|w| *w == pattern)
        .count()
}

fn body<'a>(words: &'a [&'a str], open: &[&str]) -> io::Result<&'a [&'a str]> {
    let mut defs = words
        .windows(open.len())
        .enumerate()
        .filter(|(_, s)| *s == open);
    let Some((i, _)) = defs.next() else {
        return Ok(&[]);
    };
    if defs.next().is_some() {
        return Err(invalid("Duplicate camera phase"));
    }
    let body = &words[i + open.len()..];
    let mut depth = 1;
    for (offset, t) in body.iter().enumerate() {
        match *t {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Ok(&body[..offset]);
        }
    }
    Err(invalid("Unterminated camera phase"))
}

pub(super) fn verify(data: &Value, words: &[&str], rows: &[String]) -> io::Result<()> {
    let sites = data["regionOwnership"]["cameraSites"].as_u64().unwrap_or(0);
    let recipe = data["presentation"]["repaint"].as_str().unwrap_or_default();
    let claims: Vec<_> = rows
        .iter()
        .filter(|s| s.starts_with("CameraStage49\t"))
        .collect();
    let camera = ["CameraSetBounds", "("];
    let source = stream(recipe)?;
    let tracked = sites > 0 && count(&source, &camera) > 0;
    if !tracked {
        return if claims.is_empty() {
            Ok(())
        } else {
            Err(invalid("Unexpected per-seat camera claim"))
        };
    }
    if claims.len() != 1 || claims[0].split('\t').nth(1) != Some(sites.to_string().as_str()) {
        return Err(invalid("Missing or inconsistent camera observer count"));
    }
    let linked = phases::linked(recipe)?;
    let expected = stream(&linked)?;
    let stage = &["void", "UMSR_Stage", "(", ")", "{"];
    let late = body(words, stage)?;
    let early = body(
        words,
        &[
            "bool",
            "UMSX_Repaint",
            "(",
            "bool",
            "testConds",
            ",",
            "bool",
            "runActions",
            ")",
            "{",
        ],
    )?;
    if count(early, &camera) != count(&expected, &camera) {
        return Err(invalid("Camera recipe count changed during linking"));
    }
    if count(late, &camera) > 0 || count(late, &["UMS49_CameraSetBounds", "("]) > 0 {
        return Err(invalid("Late terrain stage overwrites camera bounds"));
    }
    if late != body(&expected, stage)?
        || count(words, &["UMSR_Stage", "(", ")", ";"]) != usize::from(!late.is_empty())
    {
        return Err(invalid("Packed terrain stage differs from the camera plan"));
    }
    for (phase, handler) in [
        ("17", "\"UMSX_Repaint\""),
        ("18", "\"UMS49_CameraRestore\""),
    ] {
        if count(
            words,
            &[
                "UMSX_Bind",
                "(",
                phase,
                ",",
                "TriggerCreate",
                "(",
                handler,
                ")",
                ")",
                ";",
            ],
        ) != 1
        {
            return Err(invalid("Missing or duplicate camera restore binding"));
        }
    }
    // A surviving call under a different recipe key cannot replay the snapshot.
    for (i, pair) in expected
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| *pair == camera)
    {
        let start = i
            .checked_sub(7)
            .ok_or_else(|| invalid("Invalid camera entry"))?;
        let n = expected[i + pair.len()..]
            .iter()
            .position(|t| *t == ";")
            .ok_or_else(|| invalid("Unterminated camera entry"))?;
        let entry = &expected[start..=i + pair.len() + n];
        if !entry.starts_with(&["if", "(", "key", "=="]) || count(early, entry) != 1 {
            return Err(invalid("Packed camera journal key or arguments differ"));
        }
    }
    Ok(())
}

#[test]
fn keep_early_camera_keys_and_late_masks_only() {
    let replay = r#"bool UMSX_Repaint(bool testConds,bool runActions){if(key=="a"){CameraSetBounds(group,area,true);matched=true;}}
        void UMSR_Stage(){if(key=="b"){TerrainShowRegion(area,false);}}"#;
    let data =
        serde_json::json!({"regionOwnership":{"cameraSites":2},"presentation":{"repaint":replay}});
    let rows = vec!["CameraStage49\t2\tObserved".to_owned()];
    let script = format!(
        r#"{} UMSR_Stage();UMSX_Bind(17,TriggerCreate("UMSX_Repaint"));UMSX_Bind(18,TriggerCreate("UMS49_CameraRestore"));"#,
        phases::linked(replay).unwrap()
    );
    let check = |s: &str| verify(&data, &stream(s).unwrap(), &rows);
    check(&script).unwrap();
    for broken in [
        script.replace("\"a\"", "\"changed\""),
        script.replace("area,false", "area,true"),
        script.replace("UMSR_Stage();", ""),
        script.replace("Bind(18", "Bind(17"),
        script.replace("Stage(){", "Stage(){CameraSetBounds(group,area,true);"),
    ] {
        assert!(check(&broken).is_err());
    }
    assert!(verify(&data, &stream(&script).unwrap(), &[]).is_err());
}
