//! Dynamic trigger observers use Recovery callee spans. A literal callback
//! with a proved registration stays native. A computed callback must be
//! evaluated exactly once, even inside a nested destruction expression.
use super::{
    registrations::{patch, Names},
    CAPACITY,
};
use crate::{
    source::{mask, ScalarText, View},
    tokens, Kind,
};

pub type Site = (usize, String, Option<String>);

/// Only a real editor section at global scope separates embedded libraries
/// from the map. Reject headings in quoted examples and inside functions.
pub fn scope(code: &str) -> Result<usize, String> {
    section(code, None)
}

/// Embedded campaign libraries may each contain a section heading. The last
/// map-level heading before load_UMS marks the editable map's script.
pub fn last_scope_before(code: &str, end: usize) -> Result<usize, String> {
    section(code, Some(end))
}
fn section(code: &str, end: Option<usize>) -> Result<usize, String> {
    let mut latest = 0;
    if !code.contains("// Global Structures") {
        return Ok(0);
    }
    let mut lower = 0;
    let mut previous = "";
    let mut depth = 0usize;
    let mut blocks = Vec::new();
    let mut open = 0;
    for token in tokens(code) {
        let t = token.map_err(|e| e.to_string())?;
        if depth == 0 && previous == "void" && t.text == "libA55E0401_InitLib" && lower == 0 {
            lower = t.start;
        }
        match t.text {
            "{" => {
                if depth == 0 {
                    open = t.start;
                }
                depth += 1;
            }
            "}" => {
                depth = depth.checked_sub(1).ok_or("unbalanced map scope")?;
                if depth == 0 {
                    blocks.push((open, t.end));
                }
            }
            _ => {}
        }
        previous = t.text;
    }
    if depth != 0 {
        return Err("unbalanced map scope".into());
    }
    let mut start = 0;
    for row in mask(code, View::Recovery).split_inclusive('\n') {
        let trimmed = row.trim_start();
        if trimmed.starts_with("// Global Structures") {
            let at = start + row[..row.len() - trimmed.len()].chars().count();
            if at >= lower && !blocks.iter().any(|&(a, b)| a <= at && at < b) {
                match end {
                    None => return Ok(at),
                    Some(bound) if at >= bound => break,
                    _ => latest = at,
                }
            }
        }
        start += row.chars().count();
    }
    Ok(latest)
}

/// Prefer the editor's global section. Hand-written scripts may omit it,
/// so locate the first top-level trigger declaration, ignoring decoys in
/// comments, strings and locals. Both anchors use Galaxy scalar offsets.
pub fn map_body(code: &str) -> Result<(&str, &str), String> {
    let mut at = scope(code)?;
    if at == 0 && !code.starts_with("// Global Structures") {
        let mut depth = 0usize;
        let mut start = None;
        for token in tokens(code) {
            let t = token.map_err(|e| e.to_string())?;
            if let Some(pos) = start {
                if t.kind == Kind::Name && t.text.starts_with("gt_") {
                    at = pos;
                    break;
                }
            }
            match t.text {
                "{" => depth += 1,
                "}" => depth = depth.checked_sub(1).ok_or("unbalanced map scope")?,
                _ => {}
            }
            start = (depth == 0 && t.text == "trigger").then_some(t.start);
        }
    }
    let byte = ScalarText::new(code).byte(at);
    Ok(code.split_at(byte))
}

#[test]
fn export_boundary_skips_fake_declarations_and_keeps_unicode() {
    let head="// trigger gt_decoy;\nstring example=\"trigger gt_foo\";\nvoid f(){trigger gt_local;}\n// 📍\n";
    for body in [
        "trigger /* stub */ gt_start;",
        "// Global Structures\nint gv_a;",
    ] {
        let full = format!("{head}{body}");
        assert_eq!(map_body(&full).unwrap(), (head, body));
    }
    assert_eq!(map_body("void boot(){}").unwrap(), ("", "void boot(){}"));
}

pub struct Observer {
    pub unstable: Names,
    pub shadowed: Names,
}

impl Observer {
    /// Input may be an unbalanced editor snippet. Recovery owns the syntax.
    /// Check all offsets before emitting a single replacement.
    pub fn rewrite(
        &self,
        code: &str,
        sites: Vec<Site>,
        local: Names,
    ) -> Result<(String, Vec<usize>), String> {
        let mut edits = Vec::new();
        let mut creates = Vec::new();
        let mut pos = 0;
        let mut line = 1;
        let mut chars = code.chars();
        for (start, name, literal) in sites {
            if local.contains(&name) || self.shadowed.contains(&name) {
                continue;
            }
            let target = match name.as_str() {
                "TriggerDestroy" => "UMSW_WatchDestroy",
                "TriggerCreate" if literal.as_ref().is_none_or(|n| self.unstable.contains(n)) => {
                    "UMSW_WatchCreate"
                }
                "TriggerCreate" => continue,
                _ => return Err(format!("invalid trigger site {name}")),
            };
            if start < pos {
                return Err("overlapping trigger sites".into());
            }
            for _ in pos..start {
                if chars.next().ok_or("invalid trigger position")? == '\n' {
                    line += 1;
                }
            }
            if !chars.as_str().starts_with(&name) {
                return Err("stale trigger site".into());
            }
            pos = start;
            if name == "TriggerCreate" {
                creates.push(line);
            }
            edits.push((start, start + name.len(), target.into()));
        }
        Ok((patch(code, edits)?, creates))
    }
}

/// Offset after the NativeLib import including its newline. The editor
/// accepts both separators and an optional .galaxy suffix.
fn import_end(code: &str) -> Result<usize, String> {
    let mut depth = 0;
    let mut include = false;
    for item in tokens(code) {
        let token = item.map_err(|e| e.to_string())?;
        if include && token.kind == Kind::String {
            let path = token
                .text
                .trim_matches('"')
                .replace('\\', "/")
                .to_ascii_lowercase();
            if matches!(
                path.as_str(),
                "triggerlibs/nativelib" | "triggerlibs/nativelib.galaxy"
            ) {
                let end = ScalarText::new(code).byte(token.end);
                let rest = &code[end..];
                let tail = rest.split('\n').next().unwrap_or("").trim();
                if !tail.is_empty() && !tail.starts_with("//") {
                    return Err("ambiguous NativeLib include boundary".into());
                }
                return Ok(end + rest.find('\n').map_or(rest.len(), |i| i + 1));
            }
        }
        match token.text {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ => {}
        }
        include = depth == 0 && token.text.eq_ignore_ascii_case("include");
    }
    Ok(0)
}

pub fn install(code: &str) -> Result<(String, String), String> {
    let at = import_end(code)?;
    let module = galaxy!("DynamicTriggers")
        .replace("\r\n", "\n")
        .replace("@slots", &(CAPACITY + 1).to_string())
        .replace("@capacity", &CAPACITY.to_string());
    let newline = if at > 0 && !code[..at].ends_with('\n') {
        "\n"
    } else {
        ""
    };
    Ok((
        format!("{}{newline}{module}\n{}", &code[..at], &code[at..]),
        module,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_global_headings_and_imports_are_anchors() {
        let code="/*\ninclude \"TriggerLibs/NativeLib\"\n*/\ninclude \"triggerlibs\\NativeLib.galaxy\" // 🟩\nvoid Init(){\n// Global Structures\n}\n// Global Structures\n";
        let at = scope(code).unwrap();
        assert_eq!(
            code.chars().skip(at).collect::<String>(),
            "// Global Structures\n"
        );
        assert_eq!(import_end(code).unwrap(), code.find("void Init").unwrap());
    }
    #[test]
    fn observer_uses_scalars_and_rejects_stale_positions() {
        let plan = Observer {
            unstable: Names::new(),
            shadowed: Names::new(),
        };
        let code = "// 💎\nTriggerDestroy(TriggerCreate(Pick()));";
        let rows = vec![
            (5, "TriggerDestroy".into(), None),
            (20, "TriggerCreate".into(), None),
        ];
        let (patched, lines) = plan.rewrite(code, rows.clone(), Names::new()).unwrap();
        assert_eq!(
            patched,
            "// 💎\nUMSW_WatchDestroy(UMSW_WatchCreate(Pick()));"
        );
        assert_eq!(lines, [2]);
        assert!(plan
            .rewrite(&format!(" {code}"), rows, Names::new())
            .is_err());
    }
}
