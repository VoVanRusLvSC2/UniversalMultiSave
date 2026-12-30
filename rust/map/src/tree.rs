//! Offline viewer shared by the Windows wizard and standalone CLI. Never put
//! author text into HTML markup. Even a JSON script block can be closed by
//! an unescaped </script> inside a Galaxy string.
use crate::{
    components::{invalid, relative},
    sources,
};
use serde_json::Value;
use std::{
    io::{self, Write},
    path::Path,
};

const PAGE: &str = include_str!("tree.html");

struct ScriptData<W>(W);
impl<W: Write> Write for ScriptData<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut start = 0;
        for (i, &byte) in bytes.iter().enumerate() {
            if byte == b'<' {
                self.0.write_all(&bytes[start..i])?;
                self.0.write_all(br"\u003c")?;
                start = i + 1;
            }
        }
        self.0.write_all(&bytes[start..])?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

pub fn summary(report: &Value) -> io::Result<(usize, usize, usize, usize)> {
    let count = |v: &Value| {
        v.as_array()
            .map(Vec::len)
            .ok_or_else(|| invalid("Incomplete scenario report"))
    };
    let audit = &report["audit"];
    let functions = audit["functions"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| invalid("Missing function count"))?;
    Ok((
        functions,
        count(&audit["sites"])?,
        count(&audit["waitingFunctions"])?,
        count(&report["risks"])?,
    ))
}

pub fn write(root: &Path, report: &Value, output: &Path) -> io::Result<()> {
    write_snapshot(root, sources::local(root)?.0, report, output)
}

/// The wizard preserves the exact sources seen by the audit before the
/// handler compiler writes startup hooks into the disposable staging copy.
pub(crate) fn write_snapshot(
    root: &Path,
    files: Vec<(std::path::PathBuf, String)>,
    report: &Value,
    output: &Path,
) -> io::Result<()> {
    let (head, foot) = PAGE.split_once("PAYLOAD").expect("viewer data slot");
    let trees = report["syntaxTrees"]
        .as_object()
        .ok_or_else(|| invalid("Tree output requires full audit"))?;
    if files.is_empty() || trees.len() != files.len() {
        return Err(invalid("Galaxy source inventory changed"));
    }
    let mut file = tempfile::NamedTempFile::new_in(output.parent().unwrap_or(Path::new(".")))?;
    {
        let mut out = io::BufWriter::new(file.as_file_mut());
        write!(out, "{head}[")?;
        for (index, (path, text)) in files.into_iter().enumerate() {
            let name = relative(root, &path)?;
            let tree = trees
                .get(&name)
                .ok_or_else(|| invalid(format!("Missing syntax tree for {name}")))?;
            if index != 0 {
                out.write_all(b",")?;
            }
            out.write_all(br#"{"file":"#)?;
            serde_json::to_writer(ScriptData(&mut out), &name)?;
            out.write_all(br#","text":"#)?;
            serde_json::to_writer(ScriptData(&mut out), &text)?;
            out.write_all(br#","tree":"#)?;
            serde_json::to_writer(ScriptData(&mut out), tree)?;
            if index == 0 {
                if let Some(summary) = report.get("handlerCompilation") {
                    out.write_all(br#","handlers":"#)?;
                    serde_json::to_writer(ScriptData(&mut out), summary)?;
                }
            }
            out.write_all(b"}")?;
        }
        write!(out, "]{foot}")?;
        out.flush()?;
    }
    file.persist_noclobber(output).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    #[test]
    fn inspect_untrusted_text_without_changing_sources_or_overwriting_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let output = root.join("report.html");
        let text = "// 🗺 </script><script>unexpected()</script>\nvoid InitMap(){}";
        fs::write(root.join("MapScript.galaxy"), text).unwrap();
        let bad = json!({"syntaxTrees":{"other":{}}});
        assert!(write(root, &bad, &output).is_err());
        assert!(!output.exists());
        let report = json!({"syntaxTrees":{"MapScript.galaxy":{"errors":["</SCRIPT>"]}},"handlerCompilation":{"error":"</script>"}});
        write(root, &report, &output).unwrap();
        let page = fs::read_to_string(&output).unwrap();
        let payload = page
            .split_once("id=\"payload\">")
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0;
        assert!(!payload.contains('<'));
        let docs: Value = serde_json::from_str(payload).unwrap();
        assert_eq!(docs[0]["text"], text);
        assert_eq!(docs[0]["handlers"]["error"], "</script>");
        assert_eq!(docs[0]["tree"]["errors"][0], "</SCRIPT>");
        assert!(write(root, &report, &output).is_err());
        assert_eq!(fs::read_to_string(&output).unwrap(), page);
    }
}
