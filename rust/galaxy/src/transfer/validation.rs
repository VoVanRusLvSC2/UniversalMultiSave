//! Readback and preflight share the same dimensions and local renaming as
//! capture. No generated name can shadow a map root inside a bank check.
use super::{
    fill,
    names::rename,
    phases::{Setup, PARTS},
    Routes,
};
use crate::{tokens, Kind};
use std::collections::HashSet;

fn variables(rank: usize) -> Vec<String> {
    let mut vars = vec!["    string k;".to_owned()];
    vars.extend((0..rank).map(|i| format!("    int i{i};")));
    vars
}

impl Setup {
    pub fn prepare(
        &self,
        stock: &[String],
        shared: bool,
        labels: &Routes,
    ) -> Result<String, String> {
        self.prepare_with_graph(stock, shared, labels, false)
    }

    pub fn prepare_with_graph(
        &self,
        stock: &[String],
        shared: bool,
        labels: &Routes,
        graph: bool,
    ) -> Result<String, String> {
        let mut prepare = galaxy!("PrepareUI").replace(
            "// @graph_apply",
            if graph {
                r#"if (DataTableGetString(true,"UMS.VerifyError")=="") { UMSJ_Apply(); }"#
            } else {
                ""
            },
        );
        if prepare.matches("    // @stock_checks").count() != 1 {
            return Err("Expected one UI readback insertion point".into());
        }
        if !stock.is_empty() {
            let mut vars = variables(self.axes.max(usize::from(shared)));
            if shared {
                vars.extend(["    int p;".into(), "    int mask;".into()]);
            }
            prepare = prepare.replacen(
                "    if (!runActions)",
                &format!("{}\n    if (!runActions)", vars.join("\n")),
                1,
            );
        }
        let source = prepare.replace("    // @stock_checks", &stock.join("\n"));
        rename(&source, labels)
    }

    pub fn validation(
        &self,
        mut checks: Vec<String>,
        labels: &Routes,
        shared: bool,
        references: bool,
        vision: bool,
    ) -> Result<Vec<String>, String> {
        if vision {
            checks.push(PARTS["checkVision"].into());
        }
        if self.visuals && self.table_visuals {
            checks.push(
                "        if (!UMSV47_TableRecord()) { DataTableSetString(true,\"UMS.Block\",\"Invalid actor table\"); return false; }".into(),
            );
        }
        let mut lines: Vec<String> = PARTS["validation"].lines().map(String::from).collect();
        if shared {
            lines.push("    int p;".into());
        }
        if shared || references {
            lines.push("    int mask;".into());
        }
        if !checks.is_empty() {
            lines.extend(variables(self.axes));
        }
        if !self.revision.is_empty() {
            lines.extend(
                fill(PARTS["revision"], &[("revision", &self.revision)])
                    .lines()
                    .map(String::from),
            );
        }
        lines.extend(
            fill(PARTS["schema"], &[("schema", &self.schema)])
                .lines()
                .map(String::from),
        );
        if self.motion {
            lines.push(PARTS["checkMotion"].into());
        }
        if !checks.is_empty() {
            // Avoid a jump over the entire preflight in large maps. The
            // revision and schema checks above already guard runActions.
            if checks.iter().map(String::len).sum::<usize>() > 24_000 {
                lines.push("    if (!runActions) { return true; }".into());
                lines.extend(checks);
            } else {
                lines.push("    if (runActions) {".into());
                lines.extend(checks);
                lines.push("    }".into());
            }
        }
        lines.extend(["    return true;".into(), "}".into()]);
        if !labels.is_empty() {
            for line in &mut lines {
                *line = rename(line, labels)?;
            }
        }
        Ok(lines)
    }
}

/// A reverse scan replaces repeated joins of the entire remaining function.
/// Keep an empty line in place of each unused declaration for diagnostics.
pub fn prune(lines: &mut [String]) -> Result<(), String> {
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        index += 1;
        if !line.starts_with("void UMS_Auto") || !line.ends_with("() {") {
            continue;
        }
        let end = lines[index..]
            .iter()
            .position(|s| s == "}")
            .ok_or_else(|| format!("missing end of {line}"))?
            + index;
        let mut used = HashSet::new();
        for line in lines[index..end].iter_mut().rev() {
            if let Some(name) = line
                .strip_prefix("    int ")
                .or_else(|| line.strip_prefix("    string "))
                .and_then(|l| l.strip_suffix(';'))
            {
                if !name.is_empty()
                    && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                    && !used.contains(name)
                {
                    line.clear();
                    continue;
                }
            }
            for item in tokens(line) {
                let t = item.map_err(|e| e.to_string())?;
                if t.kind == Kind::Name {
                    used.insert(t.text.to_owned());
                }
            }
        }
        index = end + 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_table_before_replacing_shared_actor_keys() {
        for table_visuals in [false, true] {
            let setup = Setup {
                visuals: true,
                table_visuals,
                ..Default::default()
            };
            let body = setup
                .validation(vec![], &Routes::new(), false, false, false)
                .unwrap()
                .join("\n");
            assert_eq!(body.contains("if (!UMSV47_TableRecord())"), table_visuals);
        }
    }

    #[test]
    fn preflight_preserves_authored_global() {
        let labels = Routes::from([("k".into(), "umsLocal_k".into())]);
        let checks = vec![r#"        k="a"; if (@global@k==0) { return false; }"#.to_owned()];
        let body = Setup::default()
            .validation(checks, &labels, false, false, false)
            .unwrap()
            .join("\n");
        assert!(body.contains("string umsLocal_k;"));
        assert!(body.contains(r#"umsLocal_k="a"; if (k==0)"#));
        assert!(!body.contains("@global@"));
    }
    #[test]
    fn string_contents_do_not_keep_locals_alive() {
        let mut lines = [
            "void UMS_AutoSave() {",
            "    int p;",
            "    string k;",
            r#"    k="p";"#,
            "}",
        ]
        .map(String::from);
        prune(&mut lines).unwrap();
        assert_eq!(lines[1], "");
        assert_eq!(lines[2], "    string k;");
    }
}
