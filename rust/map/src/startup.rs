//! Build the same GUI actions and Galaxy entry point from one bank plan.
use crate::components::invalid;
use crate::xml::escape;
use std::collections::BTreeSet;
use std::io;
use ums_galaxy::{delimiters::Delimiters, tokens};

const WORKER: &str = include_str!("../../../src/ums_scenario/galaxy/startup.galaxy");
const SETUP: &str = include_str!("../../../src/ums_scenario/galaxy/register_startup.galaxy");

/// Locate an unambiguous top-level entry using the same lexer and balanced
/// delimiter stack as the compiler. Offsets are Unicode scalar indices.
pub fn entry(code: &str) -> io::Result<(usize, usize)> {
    let mut delimiters = Delimiters::default();
    let mut recent = std::collections::VecDeque::new();
    let mut depth = 0usize;
    let mut start = None;
    let mut result = None;

    for (i, t) in tokens(code).enumerate() {
        let t = t.map_err(|e| invalid(e.to_string()))?;
        delimiters
            .push(t.text, t.line, i)
            .map_err(|e| invalid(e.to_string()))?;
        if depth == 0 {
            if t.text == "{" {
                if recent
                    .iter()
                    .map(|(_, text)| *text)
                    .eq(["void", "InitMap", "(", ")"])
                {
                    if result.is_some() {
                        return Err(invalid("Expected a single void InitMap() entry."));
                    }
                    start = Some(recent[0].0);
                }
                recent.clear();
            } else {
                if recent.len() == 4 {
                    recent.pop_front();
                }
                recent.push_back((t.start, t.text));
            }
        }
        match t.text {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 {
                    if let Some(from) = start.take() {
                        result = Some((from, t.start));
                    }
                }
            }
            "return" if start.is_some() => {
                return Err(invalid(
                    "InitMap can return before UMS registration. Use manual setup.",
                ))
            }
            _ => (),
        }
    }
    delimiters.finish().map_err(|e| invalid(e.to_string()))?;
    result.ok_or_else(|| invalid("The map has no editor InitMap function."))
}

pub fn checked_insert(
    code: &str,
    id: &str,
    title: &str,
    span: Option<(usize, usize)>,
) -> io::Result<String> {
    let actual = entry(code)?;
    if span.is_some_and(|expected| expected != actual) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Recovery and the Galaxy lexer disagree on InitMap bounds.",
        ));
    }
    insert(code, id, title, actual)
}

pub fn install(code: &str, id: &str, title: &str) -> io::Result<String> {
    insert(code, id, title, entry(code)?)
}

pub fn insert(code: &str, id: &str, title: &str, (a, b): (usize, usize)) -> io::Result<String> {
    if crate::bank_names(id).is_none() || title.contains(['"', '\\', '\r', '\n']) {
        return Err(invalid("Invalid UMS map identity."));
    }
    let mut indices = code.char_indices();
    let bad = || invalid("Invalid InitMap span.");
    let start = indices.nth(a).ok_or_else(bad)?.0;
    let delta = b
        .checked_sub(a)
        .and_then(|v| v.checked_sub(1))
        .ok_or_else(bad)?;
    let end = indices.nth(delta).ok_or_else(bad)?.0;
    let worker = WORKER
        .replace("\r\n", "\n")
        .replace("$map_id", id)
        .replace("$title", title);
    let setup = SETUP.replace("\r\n", "\n");
    Ok(format!(
        "{}{worker}\n{}\n{setup}{}",
        &code[..start],
        &code[start..end],
        &code[end..]
    ))
}

fn element(kind: &str, id: u32, content: &str) -> String {
    format!(r#"<Element Type="{kind}" Id="{id:08X}">{content}</Element>"#)
}

fn argument(id: u32, library: &str, key: &str, value: &str, kind: &str) -> String {
    let value = escape(value);
    element(
        "Param",
        id,
        &format!(
            r#"<ParameterDef Type="ParamDef" Library="{library}" Id="{key}" /><Value>{value}</Value><ValueType Type="{kind}" />"#
        ),
    )
}

pub fn start_actions(id: &str, title: &str, before: &str) -> String {
    let mut out = element(
        "Trigger",
        0xAB260000,
        &format!(
            r#"<Identifier>UMSStart</Identifier><Label Type="Label" Library="Ntve" Id="00000011" /><Event Type="FunctionCall" Id="AB260001" />{before}<Action Type="FunctionCall" Id="AB260002" />"#
        ),
    );
    out += &element(
        "FunctionCall",
        0xAB260001,
        r#"<FunctionDef Type="FunctionDef" Library="Ntve" Id="00000120" />"#,
    );
    out += &element(
        "FunctionCall",
        0xAB260002,
        r#"<FunctionDef Type="FunctionDef" Library="A55E0401" Id="40E86460" /><Parameter Type="Param" Id="AB260003" /><Parameter Type="Param" Id="AB260004" /><Parameter Type="Param" Id="AB260005" />"#,
    );
    for (n, key, value, kind) in [
        (3, "A6BF8277", id, "string"),
        (4, "960617C6", title, "string"),
        (5, "79B8D09E", "1", "int"),
    ] {
        out += &argument(0xAB260000 + n, "A55E0401", key, value, kind);
    }
    out
}

pub struct Preloads {
    pub action: String,
    pub elements: String,
    pub review: String,
}

pub(crate) fn bank_plan(id: &str, slots: &[u8]) -> io::Result<(Vec<String>, String)> {
    if slots.is_empty()
        || slots.iter().any(|s| !(1..=15).contains(s))
        || slots.windows(2).any(|s| s[0] >= s[1])
    {
        return Err(invalid("Expected unique sorted player slots from 1 to 15."));
    }
    let names = crate::bank_names(id).ok_or_else(|| invalid("Invalid bank ID"))?;
    let players = slots
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let review = format!(
        "MapBanks\t{id}\t{}\nHumanSlots\t{players}\tMap bank preloads\n",
        names.join(" ")
    );
    Ok((names, review))
}

pub fn preloads(id: &str, slots: &[u8], used: &BTreeSet<String>) -> io::Result<Preloads> {
    let (names, review) = bank_plan(id, slots)?;
    let mut link = String::from("<Identifier>UMSMapBanks</Identifier><FlagAction />");
    let mut calls = String::new();
    let mut uid = 0xAB220001u32;
    for name in &names {
        for slot in slots {
            let a = uid + 1;
            let b = uid + 2;
            link += &format!(r#"<FunctionCall Type="FunctionCall" Id="{uid:08X}" />"#);
            calls += &element(
                "FunctionCall",
                uid,
                &format!(
                    r#"<FunctionDef Type="FunctionDef" Library="Ntve" Id="7D278C76" /><Parameter Type="Param" Id="{a:08X}" /><Parameter Type="Param" Id="{b:08X}" />"#
                ),
            );
            calls += &argument(a, "Ntve", "437A2BAF", name, "string");
            calls += &argument(b, "Ntve", "6B3940B7", &slot.to_string(), "int");
            uid += 3;
        }
    }
    if (0xAB220000..=uid).any(|n| used.contains(&format!("{n:08X}"))) {
        return Err(invalid(
            "Preload ID collision. Start from the original map.",
        ));
    }
    let mut elements = element("FunctionDef", 0xAB220000, &link);
    elements += &calls;
    elements += &element(
        "FunctionCall",
        uid,
        r#"<FunctionDef Type="FunctionDef" Id="AB220000" />"#,
    );
    let action = format!(r#"<Action Type="FunctionCall" Id="{uid:08X}" />"#);
    Ok(Preloads {
        action,
        elements,
        review,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_real_entry_and_unicode_offsets() {
        let src = "// Ж\nvoid f() { return; }\nvoid InitMap () { if(true) { Print(\"return\"); } }";
        let result = install(src, "a", "Карта").unwrap();
        assert_eq!(result.matches("libA55E0401_InitLib();").count(), 1);
        assert!(result.starts_with("// Ж\nvoid f() { return; }\ntrigger gt_UMSStart;"));
        assert!(result.ends_with("TriggerAddEventMapInit(gt_UMSStart);\n}"));
        for code in [
            "// void InitMap() {}",
            "void InitMap(){ return; }",
            "void InitMap(){}void InitMap(){}",
            "void InitMap() {",
        ] {
            assert!(entry(code).is_err());
        }
    }
    #[test]
    fn load_after_all_bank_pairs() {
        let plan = preloads("A_0", &[1, 3], &BTreeSet::new()).unwrap();
        assert_eq!(plan.elements.matches("Id=\"7D278C76\"").count(), 128);
        assert!(plan.elements.contains("<Value>UMS12A0X00B31</Value>"));
        assert!(preloads("A", &[1], &BTreeSet::from(["AB220003".into()])).is_err());
    }
}
