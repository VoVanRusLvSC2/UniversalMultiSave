//! Carry field identity through the separately restored vision registry.
//! The field pass runs before the emitters, including recovery loads.
use crate::{keys::binding_key, templates::render};
use std::collections::BTreeSet;

pub fn candidates<'a>(rows: impl Iterator<Item = &'a str>) -> BTreeSet<&'a str> {
    rows.filter_map(|row| {
        let mut cols = row.strip_prefix("MixedRect49\tregion\t")?.split('\t');
        let path = cols.next()?;
        cols.any(|v| v == "VisRevealerCreate/2/1").then_some(path)
    })
    .collect()
}

fn replace(script: &mut String, marker: &str, replacement: &str) -> Result<(), String> {
    let mut found = script.match_indices(marker);
    let Some((at, _)) = found.next() else {
        return Err(format!("Missing vision anchor {marker}"));
    };
    if found.next().is_some() {
        return Err(format!("Ambiguous vision anchor {marker}"));
    }
    script.replace_range(at..at + marker.len(), replacement);
    Ok(())
}

pub fn attach(script: &mut String, paths: &BTreeSet<&str>) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    if script.contains("UMSR54_") {
        return Err("Reserved rectangle vision function".into());
    }
    let mut names = vec![];
    let mut fields = vec![];
    let mut known = vec![];
    let mut back = vec![];
    let mut keys = BTreeSet::new();
    for &path in paths {
        let id = binding_key(path, "region");
        if !path.split('.').all(|part| {
            let mut chars = part.bytes();
            chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
        }) || !keys.insert(id.clone())
        {
            return Err(format!("Invalid rectangle field {path}"));
        }
        names.push(format!(r#"    if (area=={path}) {{ return "{id}"; }}"#));
        fields.push(format!(r#"    if (field=="{id}") {{ return {path}; }}"#));
        known.push(format!(r#"field=="{id}""#));
        back.push(format!(r#"UMSR54_Back("{id}",total)"#));
    }
    let helpers = render(
        galaxy!("VisionRect54"),
        &[
            ("names", &names.join("\n")),
            ("fields", &fields.join("\n")),
            ("known", &known.join(" || ")),
            ("back", &back.join(" && ")),
        ],
    );
    let save = "void UMSR47_SaveVision() {";
    replace(
        script,
        save,
        &format!("{helpers}\n{save}\n    string field54;\n    int count54=0;"),
    )?;
    let capture = "                if (umsr47Previous[i]>0) {";
    replace(
        script,
        capture,
        &format!(
            r#"                if (recipe==2 && umsr47Previous[i]==0) {{
                    field54=UMSR54_Name(umsr47Area[i]);
                    if (field54!="") {{
                        UMS_SaveString(key+"Rect54",field54);
                        UMS_SaveInt(field54+"Sight54",i);
                        count54+=1;
                    }}
                }}
{capture}"#
        ),
    )?;
    let count = "    UMS_SaveInt(\"SightLinks50\",links+1);";
    replace(
        script,
        count,
        &format!("{count}\n    UMS_SaveInt(\"SightRect54\",count54+1);"),
    )?;
    let validate = "bool UMSR47_ValidateVision() {";
    replace(
        script,
        validate,
        &format!("{validate}\n    string field54;\n    int count54=0;"),
    )?;
    let peer="        peer=UMS_LoadInt(key+\"A\");\n        if (libA55E0401_gf_GuiGet(\"I\"+key+\"A\")!=\"\") {";
    replace(
        script,
        peer,
        &format!(
            r#"        field54=UMS_LoadString(key+"Rect54");
        if (field54!="") {{
            if (recipe!=2 || UMS_LoadInt(key+"A")!=0 || !UMSR54_LinkValid(field54,key,i)) {{
                DataTableSetString(true,"UMS.Block","Invalid vision field "+key); return false;
            }}
            count54+=1;
        }}
{peer}"#
        ),
    )?;
    let legacy = "    // Old UMS12 banks have neither link rows nor the optional count.";
    replace(
        script,
        legacy,
        &format!(
            r#"    if (!UMSR54_AllLinks(count54,total)) {{
        DataTableSetString(true,"UMS.Block","Incomplete vision field links"); return false;
    }}
{legacy}"#
        ),
    )?;
    replace(script,
        "if (recipe==2) { area=RegionRect(PointGetX(low),PointGetY(low),PointGetX(high),PointGetY(high)); }",
        "if (recipe==2) { area=UMSR54_Restore(UMS_LoadString(key+\"Rect54\"),low,high); }")
}
