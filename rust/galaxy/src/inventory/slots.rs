//! Final storage layout, after trigger aliases have been removed. Selection
//! proof belongs to the owner array. Never serialize the later engine ID as
//! an ordinary sparse integer just because the editor erased its type.
use super::{domains::root, policy::Field};
use crate::transfer::{registry::layout::declaration, Names, DEFAULTS};
use std::collections::{BTreeMap, HashMap};

pub struct Candidates<'a> {
    fields: &'a [Field],
    indices: HashMap<&'a str, usize>,
    pub dimensions: Vec<(&'a str, usize)>,
}

#[derive(Default)]
pub struct Layout {
    pub aliases: Vec<(String, usize)>,
    pub clicks: Names,
    pub inferred: Names,
    pub notes: Vec<String>,
    pub sparse: Names,
    pub colors: bool,
}

fn cells(field: &Field) -> Result<u64, String> {
    field
        .axes
        .iter()
        .try_fold(1u64, |size, (_, limit)| {
            size.checked_mul(limit.parse::<u64>().ok()?)
        })
        .filter(|&n| n > 0)
        .ok_or_else(|| format!("Invalid field dimensions for {}", field.path))
}

impl<'a> Candidates<'a> {
    pub fn collect(fields: &'a [Field], boards: &Names, expanded: bool) -> Result<Self, String> {
        let mut triggers = 0u64;
        let mut controls = vec![];
        let mut integers = vec![];
        let mut unique = HashMap::<&str, Option<usize>>::new();
        for (index, field) in fields.iter().enumerate() {
            if field.kind == "trigger" {
                triggers = triggers.saturating_add(cells(field)?);
                if triggers > 1024 {
                    return Err("More than 1024 trigger registrations.".into());
                }
            }
            if !expanded || field.path.contains('.') {
                continue;
            }
            let key = root(&field.path);
            match field.kind.as_str() {
                "Control" => controls.push(key),
                "int" if !boards.contains(&declaration(&field.path)) => integers.push(key),
                _ => continue,
            }
            unique
                .entry(key)
                .and_modify(|v| *v = None)
                .or_insert(Some(index));
        }
        let mut indices = HashMap::new();
        let mut dimensions = vec![];
        if !controls.is_empty() {
            for name in controls.into_iter().chain(integers) {
                if let Some(&Some(i)) = unique.get(name) {
                    indices.insert(name, i);
                    dimensions.push((name, fields[i].axes.len()));
                }
            }
        }
        Ok(Self {
            fields,
            indices,
            dimensions,
        })
    }

    pub fn resolve(
        &self,
        origins: BTreeMap<String, String>,
        absent: &Names,
        expanded: bool,
    ) -> Result<Layout, String> {
        let mut out = Layout::default();
        for (dest, src) in origins {
            let Some(&index) = self.indices.get(dest.as_str()) else {
                continue;
            };
            let field = &self.fields[index];
            let path = &field.path;
            if src == "EventDialogControl" {
                if field.kind != "Control" || !field.axes.is_empty() {
                    continue;
                }
                out.clicks.insert(path.clone());
                out.notes.push(format!(
                    "EventToken\tControl\t{path}\tSame-session click ID only"
                ));
                continue;
            }
            let Some(&owner) = self.indices.get(src.as_str()) else {
                continue;
            };
            if owner == index || self.fields[owner].kind != "Control" {
                continue;
            }
            if field.kind != "Control" {
                out.inferred.insert(path.clone());
            }
            out.aliases.push((path.clone(), owner));
            out.notes
                .push(format!("ControlAlias\tControl\t{path}\tIndex into {src}"));
        }
        if expanded {
            for field in self.fields {
                if absent.contains(&field.path)
                    || out.inferred.contains(&field.path)
                    || !DEFAULTS.iter().any(|(name, _)| *name == field.kind)
                {
                    continue;
                }
                if cells(field)? >= 512 {
                    out.sparse.insert(field.path.clone());
                    out.colors |= field.kind == "color";
                }
            }
        }
        Ok(out)
    }
}

impl Layout {
    /// Change the descriptive line only for a proven integer-to-control alias.
    /// No report text participates in determining the actual storage type.
    pub fn update_note(&self, line: &str) -> Option<String> {
        let mut columns = line.splitn(4, '\t');
        let _mode = columns.next()?;
        let kind = columns.next()?;
        let path = columns.next()?;
        (kind=="int" && self.inferred.contains(path) && columns.next().is_some()).then(||
            format!("Partial\tControl\t{path}\tAST selection reference, depends on the owning control array"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn field(name: &str, kind: &str, size: &str) -> Field {
        Field {
            path: name.into(),
            kind: kind.into(),
            axes: if size.is_empty() {
                vec![]
            } else {
                vec![("i0".into(), size.into())]
            },
        }
    }
    #[test]
    fn inferred_handles_are_not_sparse_numbers() {
        let fields = [
            field("owner[i0]", "Control", "7"),
            field("cursor[i0]", "int", "512"),
            field("grid[i0]", "color", "512"),
            field("board[i0]", "int", "9"),
            field("click", "Control", ""),
        ];
        let query = Candidates::collect(&fields, &Names::from(["board[]".into()]), true).unwrap();
        assert_eq!(
            query.dimensions,
            [("owner", 1), ("click", 0), ("cursor", 1)]
        );
        let origins = BTreeMap::from([
            ("click".into(), "EventDialogControl".into()),
            ("cursor".into(), "owner".into()),
            ("board".into(), "owner".into()),
        ]);
        let out = query.resolve(origins, &Names::new(), true).unwrap();
        assert_eq!(out.aliases, [("cursor[i0]".into(), 0)]);
        assert!(out.clicks.contains("click"));
        assert!(out.colors);
        assert_eq!(out.sparse, Names::from(["grid[i0]".into()]));
        assert!(out
            .update_note("Supported\tint\tcursor[i0]\tdefault")
            .unwrap()
            .starts_with("Partial\tControl"));
        assert!(out.update_note("Supported\tint\tother\tdefault").is_none());
    }
    #[test]
    fn trigger_limit_and_sparse_threshold_include_inner_axes() {
        let mut grid = field("grid[i0][i1]", "trigger", "32");
        grid.axes.push(("i1".into(), "32".into()));
        let mut fields = vec![grid];
        let names = Names::new();
        assert!(Candidates::collect(&fields, &names, true).is_ok());
        fields.push(field("last", "trigger", ""));
        assert!(Candidates::collect(&fields, &names, true).is_err());
        fields[0].kind = "int".into();
        let q = Candidates::collect(&fields, &names, true).unwrap();
        assert!(q
            .resolve(BTreeMap::new(), &names, true)
            .unwrap()
            .sparse
            .contains("grid[i0][i1]"));
        let empty = Names::from(["grid[i0][i1]".into()]);
        assert!(q
            .resolve(BTreeMap::new(), &empty, true)
            .unwrap()
            .sparse
            .is_empty());
    }
}
