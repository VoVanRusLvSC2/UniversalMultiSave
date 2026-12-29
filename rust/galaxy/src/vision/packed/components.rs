//! Physical includes are checked separately so two equal copies of a helper
//! cannot collapse into one when validating the assembled script.
use super::{hooks, positions, tokens};
use crate::calls::Syntax;
use std::collections::HashMap;

pub(super) fn cleanup(retire: bool) -> Result<String, String> {
    let template = galaxy!("VisionOwners");
    let start = template
        .find("void UMSR47_VisRevealerDestroy(")
        .ok_or("Missing vision destructor")?;
    if retire {
        hooks::release(&template[start..])
    } else {
        Ok(template[start..].into())
    }
}

pub fn cursor(sources: &[String], durations: Option<usize>) -> Result<usize, String> {
    let template = galaxy!("VisionOwners");
    // External adoption is inserted just before Enable.
    let start = template
        .find("int[4097] umsr47Previous;")
        .ok_or("Missing registry")?;
    let end = template
        .find("void UMSR47_VisRevealerEnable(")
        .ok_or("Missing registry end")?;
    let registry = tokens(&template[start..end])?;
    let regular = cleanup(false)?;
    let retired = cleanup(true)?;
    let (release, witness) = (tokens(&regular)?, tokens(&retired)?);
    let deadlines = tokens(galaxy!("VisionDuration50"))?;
    let mut totals = [0usize; 4];
    for component in sources {
        if ![
            "VisRevealerLastCreated",
            "UMSR47_VisRevealerDestroy",
            "UMSR50_SaveDurations",
        ]
        .iter()
        .any(|s| component.contains(s))
        {
            continue;
        }
        let words = tokens(component)?;
        let destructor = if words.contains(&"UMSR50_RememberRelease") {
            &witness
        } else {
            &release
        };
        totals[0] += positions(&words, &registry).count();
        totals[1] += positions(&words, destructor).count();
        totals[2] += positions(&words, &["VisRevealerLastCreated", "("]).count();
        totals[3] += positions(&words, &deadlines).count();
    }
    if totals[..3] != [1, 1, 2] {
        return Err("Untracked vision cursor or altered registry helper".into());
    }
    if durations.is_some_and(|expected| totals[3] != expected) {
        return Err("Altered timed vision scheduler".into());
    }
    Ok(totals[0])
}

pub fn table_writes(sources: &[String], declared: bool) -> Result<usize, String> {
    const RAW: &str = "DataTableSetRevealer";
    const WRAPPED: &str = "UMSR47_DataTableSetRevealer";
    const STEPS: [&str; 5] = [
        "UMSR47_SaveVision",
        "UMSR47_SaveTableSight",
        "UMSR47_ClearTableSight",
        "UMSR47_LoadVision",
        "UMSR47_LoadTableSight",
    ];
    let mut counts = HashMap::new();
    for source in sources {
        if !source.contains(RAW) && !source.contains("UMSR47_") {
            continue;
        }
        let words = tokens(source)?;
        for (i, pair) in words.windows(2).enumerate() {
            let name = pair[0];
            if pair[1] == "("
                && (i == 0 || words[i - 1] != "void")
                && (name == RAW || name == WRAPPED || STEPS.contains(&name))
            {
                *counts.entry(name).or_insert(0usize) += 1;
            }
        }
    }
    let raw = counts.get(RAW).copied().unwrap_or_default();
    let wrapped = counts.get(WRAPPED).copied().unwrap_or_default();
    if !declared {
        if raw != 0 || wrapped != 0 {
            return Err("Revealer table writes without a declared checkpoint route".into());
        }
        return Ok(0);
    }
    if raw != 1 || wrapped < 2 {
        return Err("Missing wrapped revealer table writes or raw aliases".into());
    }
    for name in STEPS {
        if counts.get(name) != Some(&1) {
            return Err(format!("Expected one call to {name}"));
        }
    }
    Ok(wrapped - 1)
}

pub fn area_routes(
    sources: &[String],
    declared: bool,
) -> Result<HashMap<&'static str, usize>, String> {
    let (mut managed, mut native, mut cliffs) = (0, 0, 0);
    for source in sources {
        if !source.contains("VisRevealArea") && !source.contains("UMSR50_Reveal") {
            continue;
        }
        let syntax = Syntax::parse(source)?;
        let items = &syntax.items;
        let mut skip = 0;
        for (i, item) in items.iter().enumerate() {
            if i < skip
                || !matches!(
                    item.text,
                    "UMSR50_Reveal" | "UMSR50_RevealPlayable" | "VisRevealArea"
                )
                || items.get(i + 1).is_none_or(|t| t.text != "(")
            {
                continue;
            }
            let end = syntax.closes[i + 1];
            let wrapper = item.text != "VisRevealArea";
            if i > 0 && items[i - 1].text == "void" {
                // Fallbacks inside these verified scheduler helpers must not
                // count as map actions, including their nested calls.
                if wrapper && items.get(end + 1).is_some_and(|t| t.text == "{") {
                    skip = syntax.closes[end + 1] + 1;
                }
                continue;
            }
            if !wrapper {
                native += 1;
                if items[end - 1].text == "true" {
                    cliffs += 1;
                }
                continue;
            }
            let mut j = i + 2;
            let mut begin = j;
            let mut commas = 0;
            while j < end {
                if items[j].text == "," {
                    if begin == j {
                        break;
                    }
                    commas += 1;
                    begin = j + 1;
                }
                j = (syntax.closes[j].max(j)) + 1;
            }
            if j != end || commas != 3 || begin + 1 != end || items[begin].text != "false" {
                return Err(format!("Unverified area reveal at line {}", item.line));
            }
            managed += 1;
        }
    }
    if (managed != 0) != declared {
        return Err("Area reveal calls disagree with the duration registry".into());
    }
    Ok(HashMap::from([
        ("managed", managed),
        ("native", native),
        ("cliffs", cliffs),
    ]))
}
