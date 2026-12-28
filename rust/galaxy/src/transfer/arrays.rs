//! The sparse ordinal spans all array dimensions. Every 30 cells start a
//! new mask and color run, including the first fully transparent sample.
use super::{fill, Row, PARTS};
pub const DEFAULTS: &[(&str, &str)] = &[
    ("text", "null"),
    ("int", "0"),
    ("bool", "false"),
    ("unit", "null"),
    ("unitgroup", "UnitGroupEmpty()"),
    ("point", "null"),
    ("color", "umsPreviousColor47"),
];
pub(super) fn default_value(kind: &str) -> Option<&'static str> {
    DEFAULTS.iter().find(|(t, _)| *t == kind).map(|p| p.1)
}

impl Row {
    pub fn compact(&self) -> bool {
        self.default.is_some()
    }

    pub fn begin(&self) -> Vec<String> {
        let mut lines = vec![];
        if self.compact() {
            lines.extend(["    p=0;".to_owned(), "    mask=0;".to_owned()]);
        }
        let mut pad = "    ".to_owned();
        for (i, size) in &self.axes {
            lines.extend([
                format!("{pad}{i}=0;"),
                format!("{pad}while ({i}<{size}) {{"),
            ]);
            pad.push_str("    ");
        }
        lines.push(self.key_line.clone());
        lines
    }

    pub fn finish(&self, stmt: &str) -> Result<Vec<String>, String> {
        let mut lines = vec![];
        let mut pad = self.pad.clone();
        let v = &self.field;
        if let Some(default) = self.default {
            let cells = self
                .axes
                .iter()
                .try_fold(1u64, |n, (_, size)| n.checked_mul(size.parse().ok()?))
                .filter(|&n| n > 0)
                .ok_or_else(|| format!("Invalid sparse extent for {}", self.path))?;
            let present = match self.kind.as_str() {
                "unitgroup" => format!("{v}==null || UnitGroupCount({v},c_unitCountAll)>0"),
                "color" => {
                    let components = (0..4)
                        .map(|j| {
                            format!("ColorGetComponent({v},{j})!=ColorGetComponent({default},{j})")
                        })
                        .collect::<Vec<_>>();
                    format!("p%30==0 || {}", components.join(" || "))
                }
                _ => format!("{v}!={default}"),
            };
            // Render each template line separately. Embedded multiline statements
            // retain their own indentation, including string arguments.
            let last = (cells - 1).to_string();
            let args = [
                ("pad", pad.as_str()),
                ("keyline", self.key_line.as_str()),
                ("key", self.key.as_str()),
                ("last", &last),
                ("present", &present),
                ("stmt", stmt),
                ("field", v),
                ("default", default),
            ];
            let op = if self.save() {
                "sparseSave"
            } else {
                "sparseLoad"
            };
            lines.extend(PARTS[op].lines().map(|line| fill(line, &args)));
            if self.kind == "color" {
                lines.push(format!("{pad}{default}={v};"));
            }
            lines.extend(PARTS["budget"].lines().map(|line| fill(line, &args)));
        } else {
            lines.push(format!("{pad}{stmt}"));
        }
        for (index, _) in self.axes.iter().rev() {
            lines.push(format!("{pad}{index}+=1;"));
            pad.truncate(pad.len() - 4);
            lines.push(format!("{pad}}}"));
        }
        Ok(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Phase, Plan};
    #[test]
    fn one_mask_sequence_for_nested_dimensions() {
        let mut plan = Plan::default();
        plan.sparse.insert("gv_list[i0][i1]".into());
        let row = plan
            .row(
                "gv_list[i0][i1]",
                "int",
                vec![("i0".into(), "17".into()), ("i1".into(), "31".into())],
                Phase::Save,
            )
            .unwrap();
        assert_eq!(row.family, "gv_list[][]");
        assert!(row
            .key_line
            .ends_with("+\"_\"+IntToString(i0)+\"_\"+IntToString(i1);"));
        let tail = row.finish("Write();").unwrap().join("\n");
        assert!(tail.contains("p==526"));
        assert_eq!(tail.matches("p+=1;").count(), 1);
        assert!(tail.contains("Write();"));
    }
}
