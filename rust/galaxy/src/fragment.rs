//! Salvage only completed top-level declarations in editor fragments.
//! Full maps still go through Recovery. No substring matching inside bodies.
use crate::{
    declarations::{declarations, Detail},
    delimiters::Delimiters,
    storage::{self, Field},
    Cursor,
};
use std::collections::HashMap;

fn prefix(source: &str) -> &str {
    let mut cursor = Cursor::default();
    let mut nesting = Delimiters::default();
    let mut end = 0;
    while let Ok(Some(token)) = cursor.next_token(source) {
        if nesting.push(token.text, token.line, token.start).is_err() {
            break;
        }
        if nesting.is_empty() && matches!(token.text, ";" | "}") {
            end = cursor.byte;
        }
    }
    &source[..end]
}

pub fn fields(source: &str, mut sizes: HashMap<String, i32>) -> Result<Vec<Field>, String> {
    let source = prefix(source);
    let mut typedefs = vec![];
    let nodes = crate::declarations::with_aliases(source, &mut typedefs)?;
    let mut conflicts = std::collections::HashSet::new();
    for node in &nodes {
        if let Detail::Constant(words) = &node.detail {
            let value = crate::integer::fold(words, |key| sizes.get(key).copied());
            if conflicts.contains(node.name)
                || sizes.get(node.name).is_some_and(|&old| Some(old) != value)
                || value.is_none()
            {
                conflicts.insert(node.name);
                sizes.remove(node.name);
            } else if let Some(size) = value {
                sizes.insert(node.name.to_owned(), size);
            }
        }
    }
    let resolve = |dims: Vec<Vec<&str>>| {
        dims.into_iter()
            .map(|d| crate::integer::fold(&d, |key| sizes.get(key).copied()).map(i64::from))
            .collect()
    };
    let (mut roots, mut records) = (vec![], vec![]);
    // Record offsets refer to characters. Advance one shared iterator for
    // all structures to keep large localized files linear.
    let mut chars = source.chars();
    let mut prev = 0;
    for node in nodes {
        match node.detail {
            Detail::Record { start, end } => {
                let body: String = chars
                    .by_ref()
                    .skip(start - prev)
                    .take(end - start)
                    .collect();
                prev = end;
                let mut fields = vec![];
                for field in declarations(&body)? {
                    if let Detail::Variable { kind, dimensions } = field.detail {
                        fields.push((field.name.to_owned(), kind.to_owned(), resolve(dimensions)));
                    }
                }
                records.push((node.name.to_owned(), fields));
            }
            Detail::Variable { kind, dimensions }
                if node.name.starts_with("gv_") || node.name.starts_with("gt_") =>
            {
                roots.push((node.name.to_owned(), kind.to_owned(), resolve(dimensions)));
            }
            _ => (),
        }
    }
    let mut aliases = Vec::new();
    for alias in typedefs {
        if let Detail::Variable { kind, dimensions } = alias.detail {
            aliases.push((alias.name.to_owned(), kind.to_owned(), resolve(dimensions)));
        }
    }
    storage::expand(&roots, &records, &aliases)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_declarations() {
        let src = r#"/* } */ string title="🎮";
            typedef int[N] Scores;
            struct Leaf { Scores lv_a; };
            struct Row { Leaf[2] lv_b; };
            Row gv_grid;
            void f() { int gv_skip; }
            trigger gt_action;
            void incomplete() { string gv_local="}"; int gv_local2; "#;
        let rows = fields(src, HashMap::from([("N".to_owned(), 4)])).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].0, "gv_grid.lv_b[i0].lv_a[i1]");
        assert_eq!(rows[0].2[1].1, "4");
        assert_eq!(rows[1].0, "gt_action");
    }
    #[test]
    fn conflicting_sizes_are_unknown() {
        let src = "const int N=4; int[N] gv_x; /* broken";
        let result = fields(src, HashMap::from([("N".to_owned(), 2)])).unwrap();
        assert_eq!(result[0].1, "DynamicArray");
    }
}
