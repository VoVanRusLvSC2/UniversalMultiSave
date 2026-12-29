//! Expand Recovery declarations into stable, ordered checkpoint fields.
//! Dimensions on a use site precede dimensions inherited from typedefs.
use std::collections::{HashMap, HashSet};

pub type Decl = (String, String, Vec<Option<i64>>);
pub type Record = (String, Vec<Decl>);
pub type Schema = (Vec<Decl>, Vec<Record>, Vec<Decl>);
pub type Field = (String, String, Vec<(String, String)>);

#[derive(Clone, Default)]
struct Scope<'a> {
    path: String,
    axes: Vec<(String, String)>,
    ancestors: HashSet<&'a str>,
}

impl Scope<'_> {
    fn dimensions(&mut self, dimensions: &[Option<i64>]) -> bool {
        for &dim in dimensions {
            let Some(size @ 1..=2147483647) = dim else {
                return false;
            };
            let index = format!("i{}", self.axes.len());
            self.path.push_str(&format!("[{index}]"));
            self.axes.push((index, size.to_string()));
        }
        true
    }
}

/// Read the exact array triples emitted by the Recovery AST.
pub fn from_recovery(json: &str) -> Result<Vec<Field>, String> {
    let (roots, records, aliases): Schema =
        serde_json::from_str(json).map_err(|e| format!("Invalid storage declarations: {e}"))?;
    expand(&roots, &records, &aliases)
}

pub fn expand(roots: &[Decl], records: &[Record], aliases: &[Decl]) -> Result<Vec<Field>, String> {
    let records: HashMap<_, _> = records
        .iter()
        .map(|(name, fields)| (name.as_str(), fields))
        .collect();
    let aliases: HashMap<_, _> = aliases.iter().map(|decl| (decl.0.as_str(), decl)).collect();
    let mut fields = Vec::new();
    // The stack is deliberately explicit: user-defined records can be deeply nested.
    let mut stack: Vec<_> = roots
        .iter()
        .rev()
        .map(|root| (root, Scope::default()))
        .collect();
    while let Some(((name, declared, dims), mut scope)) = stack.pop() {
        scope.path.push_str(name);
        let mut kind = declared.as_str();
        let mut dimensions = vec![dims];
        // Alias cycles are local to a single type resolution. They are
        // independent of recursion through an enclosing record.
        let mut alias_path = HashSet::new();
        while let Some((_, target, extra)) = aliases.get(kind) {
            if !alias_path.insert(kind) {
                return Err(format!("Recursive Galaxy alias at {}", scope.path));
            }
            kind = target.as_str();
            dimensions.push(extra);
        }
        if !dimensions.into_iter().all(|d| scope.dimensions(d)) {
            fields.push((scope.path, "DynamicArray".into(), scope.axes));
            continue;
        }
        if let Some(children) = records.get(kind) {
            if scope.ancestors.insert(kind) {
                scope.path.push('.');
                stack.extend(children.iter().rev().map(|child| (child, scope.clone())));
                continue;
            }
        }
        fields.push((scope.path, kind.to_owned(), scope.axes));
    }
    Ok(fields)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn decl(name: &str, kind: &str, dims: &[Option<i64>]) -> Decl {
        (name.into(), kind.into(), dims.to_vec())
    }

    #[test]
    fn recovery_wire_format() {
        let data =
            r#"[[["gv_x","Alias",[3]]],[["Rec",[["value","int",[]]]]],[["Alias","Rec",[]]]]"#;
        assert_eq!(from_recovery(data).unwrap()[0].0, "gv_x[i0].value");
        assert!(from_recovery("[]").is_err());
    }

    #[test]
    fn aliases_structs_and_siblings() {
        let records = [(
            "T".into(),
            vec![decl("a", "int", &[Some(4)]), decl("b", "unit", &[])],
        )];
        let aliases = [decl("Ts", "T", &[Some(3)])];
        let roots = [decl("gv_x", "Ts", &[Some(2)]), decl("gv_y", "Ts", &[])];
        let rows = expand(&roots, &records, &aliases).unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].0, "gv_x[i0][i1].a[i2]");
        assert_eq!(rows[1].0, "gv_x[i0][i1].b");
        assert_eq!(
            rows[1].2,
            [("i0".into(), "2".into()), ("i1".into(), "3".into())]
        );
        assert_eq!(rows[2].0, "gv_y[i0].a[i1]");
        assert_eq!(rows[3].1, "unit");
    }

    #[test]
    fn preserve_partial_shape_and_reject_cycles() {
        for n in [None, Some(0), Some(-1), Some(2147483648)] {
            let rows = expand(&[decl("gv_x", "int", &[Some(5), n])], &[], &[]).unwrap();
            assert_eq!(
                rows,
                [(
                    "gv_x[i0]".into(),
                    "DynamicArray".into(),
                    vec![("i0".into(), "5".into())]
                )]
            );
        }
        let aliases = [decl("A", "B", &[]), decl("B", "A", &[])];
        assert_eq!(
            expand(&[decl("gv_x", "A", &[])], &[], &aliases).unwrap_err(),
            "Recursive Galaxy alias at gv_x"
        );
    }
}
