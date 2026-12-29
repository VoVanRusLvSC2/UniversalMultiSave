//! Boundaries for editable includes and editor-generated triggers. Python
//! slices by Unicode scalar, while the camera writer uses byte positions.
use crate::{
    calls::Syntax,
    source::{self, ScalarText, View},
    templates::sections,
    tokens,
};

pub fn include_end(code: &str, native: bool) -> Option<usize> {
    let mut stream = tokens(code);
    let mut depth = 0usize;
    while let Some(tok) = stream.next() {
        let include = tok.ok()?;
        match include.text {
            // Only an include consumes a second token. Helpers generated
            // ahead of the import can have empty or nested adjacent braces.
            "{" => {
                depth += 1;
                continue;
            }
            "}" => {
                depth = depth.checked_sub(1)?;
                continue;
            }
            "include" if depth == 0 => {}
            _ => continue,
        }
        let name = stream.next()?.ok()?;
        if native && name.text != "\"TriggerLibs/NativeLib\"" {
            return None;
        }
        if !name.text.starts_with("\"TriggerLibs/") {
            continue;
        }
        let view = ScalarText::new(code);
        let start = view.byte(include.start);
        let end = view.byte(name.end);
        if !code[..start].rsplit('\n').next()?.trim().is_empty() {
            return None;
        }
        let trailing = code[end..].split('\n').next()?;
        if !trailing.trim().is_empty() {
            return None;
        }
        return Some(end + trailing.len());
    }
    None
}

pub fn trigger_span(code: &str) -> Option<(usize, usize)> {
    let tree = Syntax::parse(code).ok()?;
    let ts = &tree.items;
    let mut i = 0;
    let mut lib = 0;
    let mut first_use = None;
    let mut functions = Vec::new();
    let boundary = loop {
        let t = ts.get(i)?;
        // An existing UMS declaration is also a boundary, but has no room
        // for a second worker registry. Ignore mentions in comments and strings.
        if t.text == "revealer"
            && ts.get(i + 1)?.text == "UMSR47_VisRevealerLastCreated"
            && ts.get(i + 2)?.text == "("
        {
            return None;
        }
        if t.text == "bool"
            && ts.get(i + 1)?.text.starts_with("gt_")
            && ts[i + 1].text.ends_with("_Func")
            && ts.get(i + 2)?.text == "("
            && ts.get(tree.closes[i + 2] + 1)?.text == "{"
        {
            break t.start;
        }
        if t.text == "void" && ts.get(i + 1)?.text == "libA55E0401_InitLib" && lib == 0 {
            lib = t.start;
        }
        // Skip over function bodies for locating declarations, but keep track
        // of any authored factories that must see prototypes before the trigger.
        let end = if t.text == "{" {
            let close = tree.closes[i];
            functions.push((t.start, ts[close].end));
            close
        } else {
            i
        };
        if first_use.is_none() {
            first_use = ts[i..=end]
                .iter()
                .find(|t| t.text.starts_with("VisRevealer") || t.text == "VisRevealArea")
                .map(|t| t.start);
        }
        i = end + 1;
    };
    let Some(first) = first_use else {
        return Some((boundary, boundary));
    };
    let text = ScalarText::new(code);
    let visible = source::mask(text.slice(0, boundary), View::Recovery);
    let mut offset = 0;
    for line in visible.split_inclusive('\n') {
        let trim = line.trim_start();
        let pos = offset + line[..line.len() - trim.len()].chars().count();
        if pos > first {
            break;
        }
        if pos >= lib
            && (trim.starts_with("// Global Structures") || trim.starts_with("// Global Variables"))
            && !functions.iter().any(|&(a, b)| a <= pos && pos < b)
        {
            return Some((boundary, pos));
        }
        offset += line.chars().count();
    }
    None
}

/// Prefix for declaration discovery, untouched head, then editable suffix.
/// The two boundaries differ when an earlier helper needs prototypes.
pub fn trigger_parts(code: &str) -> Option<(&str, &str, &str)> {
    let (boundary, split) = trigger_span(code)?;
    let positions = ScalarText::new(code);
    let at = positions.byte(split);
    Some((&code[..positions.byte(boundary)], &code[..at], &code[at..]))
}

pub fn prototypes(runtime: &str) -> String {
    let mut out = galaxy!("VisionHeader").to_string();
    let optional = sections(galaxy!("VisionExtraHeaders"));
    for (signature, section) in [
        ("void UMSR50_SaveDurations()", "duration"),
        ("revealer UMSR47_CreatePlayableVision(", "playable"),
        ("void UMSR47_SaveTableSight()", "table"),
    ] {
        if runtime.contains(signature) {
            out.push('\n');
            out.push_str(optional[section]);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_real_trigger_definition_delimits_the_registry() {
        let head = "/*\nbool gt_fake_Func(){\n*/\nbool gt_A_Func(bool a);\n// 💎\n";
        let code = format!("{head}bool gt_A_Func(\n bool a) {{return true;}}");
        let at = head.chars().count();
        assert_eq!(trigger_span(&code), Some((at, at)));
        assert_eq!(trigger_span(head), None);
    }
    #[test]
    fn a_comment_inside_a_function_cannot_host_prototypes() {
        let code="void F(){\n// Global Variables\nVisRevealArea(1,r,t,false);}\nbool gt_A_Func(){return true;}";
        assert_eq!(trigger_span(code), None);
        let prefix = "/*\n// Global Variables\n*/\n// 💎\n";
        let safe = format!("{prefix}// Global Structures\n{code}");
        assert_eq!(trigger_span(&safe).unwrap().1, prefix.chars().count());
        assert!(prototypes("void UMSR47_SaveTableSight(){}").contains("DataTableSetRevealer"));
    }
    #[test]
    fn include_offsets_ignore_commented_examples() {
        let code =
            "/*\ninclude \"TriggerLibs/Example\"\n*/\n// 💎\ninclude \"TriggerLibs/NativeLib\"\n";
        assert_eq!(include_end(code, false), Some(code.len() - 1));
        assert_eq!(include_end(code, true), Some(code.len() - 1));
    }

    #[test]
    fn helpers_before_a_library_do_not_swallow_the_next_token() {
        let import = "include \"TriggerLibs/NativeLib\"";
        for head in [
            "void Empty(){}\n",
            "void Nested(){if(true){return;}}\n// 💎\n",
            "void Example(){\ninclude \"TriggerLibs/Ignore\"\n}\n",
            "void Inline(){return;}\n",
        ] {
            let code = format!("{head}{import}");
            for native in [true, false] {
                assert_eq!(include_end(&code, native), Some(code.len()), "{head}");
            }
        }
        assert_eq!(include_end(&format!("void F(){{\n{import}"), false), None);
    }

    #[test]
    fn preinstalled_prototypes_stop_before_reinstrumentation() {
        let handler = "bool gt_Run_Func() {return true;}";
        let head = galaxy!("VisionHeader");
        assert!(trigger_span(&format!("{head}{handler}")).is_none());
        assert!(trigger_span(&format!("/*{head}*/{handler}")).is_some());
        let crlf = "include \"TriggerLibs/NativeLib\"\r\n";
        assert_eq!(include_end(crlf, false), Some(crlf.len() - 1));
    }
}
