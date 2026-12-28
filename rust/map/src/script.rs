//! Expose a script-only map as a single editable include without replaying
//! the NativeLib initializer. Changes operate on actual tokens only.
use crate::components::invalid;
use crate::xml;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;
use ums_galaxy::{
    effects::{suspending, Effects},
    tokens,
};

const DEFAULT_INIT: &str = include_str!("../../../src/ums_scenario/galaxy/script_entry.galaxy");
const DESCRIPTOR: &[u8] = include_bytes!("../../../src/UniversalMultiSave.SC2Mod/Triggers.version");
const GUI: &str = r#"<TriggerData><Root><Item Type="CustomScript" Id="AB260010" /></Root><Element Type="CustomScript" Id="AB260010"><ScriptCode>
            include "UMSMapSource"
        </ScriptCode><InitFunc>umsSourceInit</InitFunc></Element></TriggerData>"#;

pub fn needs_gui(folder: &Path) -> io::Result<bool> {
    let path = folder.join("Triggers");
    if !path.try_exists()? {
        return Ok(true);
    }
    let text = xml::read(&path)?;
    let doc = xml::parse(&text, "Triggers")?;
    let root = doc.root_element();
    Ok(root.has_tag_name("TriggerData")
        && root.attributes().len() == 0
        && root.children().all(|n| {
            n.is_comment() || (n.is_text() && n.text().unwrap_or_default().trim().is_empty())
        }))
}

fn rewrite(code: &str) -> io::Result<String> {
    let fail = || invalid("A script-only map needs one void InitMap() entry.");
    let effects = Effects::catalog();
    let functions = effects.functions(code, None).map_err(invalid)?;
    let summaries: Vec<_> = functions
        .iter()
        .map(|f| {
            (
                f.name.clone(),
                f.calls.iter().map(|c| c.0.clone()).collect(),
                !f.waits.is_empty(),
            )
        })
        .collect();
    if suspending(&summaries).contains("InitMap") {
        return Err(invalid(
            "The script initializer can suspend. Move delayed actions to a map event.",
        ));
    }
    let stream = tokens(code)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| invalid(e.to_string()))?;
    let names: BTreeSet<_> = stream.iter().map(|t| t.text).collect();
    if code.contains("A55E0401") || names.contains("gt_UMSStart") {
        return Err(invalid("Choose the original script map without UMS."));
    }
    let mut renames = BTreeMap::new();
    let mut first = BTreeMap::new();
    for symbol in [
        "InitMap",
        "InitLibs",
        "InitCustomScript",
        "InitTriggers",
        "InitGlobals",
        "InitVariables",
        "InitBanks",
    ] {
        if symbol != "InitMap" && !names.contains(symbol) {
            continue;
        }
        let mut defs = functions.iter().filter(|f| f.name == symbol);
        let bad = || {
            if symbol == "InitMap" {
                fail()
            } else {
                invalid(format!("Ambiguous editor initializer {symbol}"))
            }
        };
        let f = defs.next().ok_or_else(bad)?;
        if defs.next().is_some()
            || f.kind != "void"
            || names.contains(format!("\"{symbol}\"").as_str())
        {
            return Err(bad());
        }
        let open = stream.partition_point(|t| t.start < f.arguments.0);
        if stream[open].start < f.arguments.1 {
            return Err(bad());
        }
        let replacement = if symbol == "InitMap" {
            "umsSourceInit".into()
        } else {
            format!("umsSource{symbol}")
        };
        if names.contains(replacement.as_str()) {
            return Err(invalid(
                "A script symbol collides with editor initialization.",
            ));
        }
        renames.insert(symbol, replacement);
        first.insert(symbol, stream.partition_point(|t| t.start < f.body.0));
    }
    let mut edits = Vec::new();
    let mut start = first["InitMap"];
    let is_call = |i: usize, name: &str| {
        stream
            .get(i..i + 4)
            .is_some_and(|s| s.iter().map(|t| t.text).eq([name, "(", ")", ";"]))
    };
    if is_call(start, "InitLibs") {
        start = *first.get("InitLibs").ok_or_else(fail)?;
    }
    let mut native = false;
    for (i, t) in stream.iter().enumerate() {
        if t.text == "libNtve_InitLib" && is_call(i, t.text) {
            if native || i != start {
                return Err(invalid(
                    "NativeLib initialization must be the first statement in InitMap.",
                ));
            }
            native = true;
            edits.push((t.start, stream[i + 3].end, ""));
        } else if t.text.eq_ignore_ascii_case("include") {
            if let Some(path) = stream.get(i + 1) {
                let name = path.text.replace('\\', "/").to_ascii_lowercase();
                if matches!(
                    name.as_str(),
                    "\"triggerlibs/nativelib\"" | "\"triggerlibs/nativelib.galaxy\""
                ) {
                    edits.push((t.start, path.end, ""));
                }
            }
        } else if let Some(new) = renames.get(t.text) {
            edits.push((t.start, t.end, new.as_str()));
        }
    }
    let mut out = String::with_capacity(code.len());
    let mut chars = code.chars();
    let mut position = 0;
    for (a, b, value) in edits {
        if a < position {
            return Err(invalid("Overlapping script edits."));
        }
        out.extend(chars.by_ref().take(a - position));
        chars.by_ref().nth(b - a - 1);
        out.push_str(value);
        position = b;
    }
    out.extend(chars);
    Ok(out)
}

pub fn expose(folder: &Path) -> io::Result<()> {
    let script = folder.join("MapScript.galaxy");
    let code = rewrite(&xml::read(&script)?)?;
    let local = folder.join("Base.SC2Data/UMSMapSource.galaxy");
    if local.try_exists()? || folder.join("UMSMapSource.galaxy").try_exists()? {
        return Err(invalid("UMSMapSource.galaxy already exists in this map."));
    }
    let path = folder.join("ComponentList.SC2Components");
    let text = xml::read(&path)?;
    let doc = xml::parse(&text, "ComponentList")?;
    let root = doc.root_element();
    if !root
        .children()
        .any(|n| n.has_tag_name("DataComponent") && n.attribute("Type") == Some("trig"))
    {
        let content = xml::serialize(
            root,
            r#"<DataComponent Type="trig">Triggers</DataComponent>"#,
        )?;
        xml::write(&path, &format!("{}{content}", xml::HEADER))?;
    }
    fs::create_dir_all(folder.join("Base.SC2Data"))?;
    xml::write(&local, &code)?;
    xml::write(&folder.join("Triggers"), &format!("{}{GUI}", xml::HEADER))?;
    let version = folder.join("Triggers.version");
    if !version.try_exists()? {
        fs::write(version, DESCRIPTOR)?;
    }
    xml::write(&script, &DEFAULT_INIT.replace("\r\n", "\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_graph_and_unicode() {
        let src="// Ж\ninclude \"TriggerLibs/NativeLib\"\nvoid InitLibs(){libNtve_InitLib();}\nvoid InitMap(){InitLibs();Run(\"InitMap example\");}";
        let expected="// Ж\n\nvoid umsSourceInitLibs(){}\nvoid umsSourceInit(){umsSourceInitLibs();Run(\"InitMap example\");}";
        assert_eq!(rewrite(src).unwrap(), expected);
        for bad in [
            "void InitMap(){Do();}void Do(){Wait(1,0);}",
            "void InitMap(){Act();libNtve_InitLib();}",
            "void InitMap(int a){}",
            "void InitMap(){InitBanks();}",
            "void InitMap(){}void umsSourceInit(){}",
        ] {
            assert!(rewrite(bad).is_err(), "{bad}");
        }
    }
}
