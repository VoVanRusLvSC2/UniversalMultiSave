//! Cell construction order comes from the Recovery graph. Prepare a whole
//! branch only at its earliest field, preserving publication order on ties.
use super::binding_key;
use std::collections::HashMap;
pub type Cells = Vec<(usize, String)>;
pub type Run = (usize, usize, Vec<String>);
pub type Builders = HashMap<String, (String, String)>;

pub fn repairs(
    order: &[String],
    groups: &[Vec<Run>],
    built: &Builders,
) -> Result<HashMap<String, Vec<String>>, String> {
    let mut first = HashMap::new();
    for (i, p) in order.iter().enumerate() {
        first.entry(p).or_insert(i);
    }
    let mut repairs: HashMap<String, Vec<String>> = HashMap::new();
    for runs in groups {
        let at = runs
            .iter()
            .flat_map(|(_, _, members)| members)
            .filter_map(|path| first.get(path))
            .min();
        let Some(&start_index) = at else { continue };
        let lines = repairs.entry(order[start_index].clone()).or_default();
        lines.push("    umsBranchRepair49=false;".into());
        for (start, count, members) in runs {
            let end = start.checked_add(*count).ok_or("branch range overflow")?;
            lines.extend([
                format!("    i0={start};"),
                format!("    while (i0<{end}) {{"),
            ]);
            for path in members {
                let (kind, parent) = built
                    .get(path)
                    .ok_or_else(|| format!("missing branch builder {path}"))?;
                lines.push(
                    galaxy!("BranchCell49")
                        .replace("@field", path)
                        .replace("@kind", kind)
                        .replace("@parent", parent)
                        .replace("@key", &binding_key(path, "Control"))
                        .trim_end()
                        .to_owned(),
                );
            }
            lines.extend(["        i0+=1;".to_owned(), "    }".to_owned()]);
        }
    }
    Ok(repairs)
}

pub fn idle(cells: &Cells, path: &str, value: &str, empty: &str, save: bool) -> String {
    let unused = cells
        .iter()
        .map(|(i, _)| format!("i0!={i}"))
        .collect::<Vec<_>>()
        .join(" && ");
    galaxy!("ImageUnused50")
        .trim()
        .replace("@unused", &unused)
        .replace("@image", value)
        .replace("@empty", empty)
        .replace("@error", if save { "UMS.Block" } else { "UMS.VerifyError" })
        .replace("@key", &binding_key(path, "Control"))
        .replace("@result", if save { "" } else { " false" })
}

pub fn emit(
    cells: &Cells,
    path: &str,
    value: &str,
    save: bool,
    stmt: &str,
    defaults: Option<(usize, String)>,
) -> (String, Vec<String>, Vec<String>) {
    let mut stock = vec![];
    let mut checks = vec![];
    let mut code = String::new();
    if save {
        if let Some((size, empty)) = defaults {
            let check = idle(cells, path, value, &empty, false);
            stock.push(format!("    i0=0; while (i0<{size}) {{ {check} i0+=1; }}"));
            code.push_str(&idle(cells, path, value, &empty, true));
            code.push(' ');
        }
        let base = binding_key(path, "Control");
        for (cell, parent) in cells {
            let key = format!("{base}_{cell}");
            let actual = path.replace("[i0]", &format!("[{cell}]"));
            let owner = binding_key(parent, "Dialog");
            checks.push(format!(
                "        if (!UMSF50_CellRecord(\"{key}\",\"{owner}\")) {{ return false; }}"
            ));
            stock.push(format!(
                "    if (!UMSF50_CellCheck(\"{key}\",{actual},{parent})) {{ return false; }}"
            ));
        }
    }
    // Existing Galaxy handlers prepend actions, but append readback checks.
    let action = galaxy!("ImageCellAction50")
        .lines()
        .nth(usize::from(!save))
        .unwrap();
    for (cell, parent) in cells.iter().rev() {
        code.push_str(
            &action
                .replace("@cell", &cell.to_string())
                .replace("@image", value)
                .replace("@window", parent),
        );
        code.push(' ');
    }
    code.push_str(stmt);
    (code, checks, stock)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn branch_starts_once_before_earliest_member() {
        let built = Builders::from([
            ("a".into(), ("kind".into(), "host".into())),
            ("b".into(), ("kind".into(), "host".into())),
        ]);
        let runs = vec![vec![(0, 3, vec!["a".into(), "b".into()])]];
        let out = repairs(&["b".into(), "a".into(), "b".into()], &runs, &built).unwrap();
        assert_eq!(out.len(), 1);
        assert!(out["b"][2].contains("i0<3"));
        assert!(repairs(&["a".into()], &runs, &Builders::new()).is_err());
    }
}
