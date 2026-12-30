//! Select map-owned declarations before expanding storage. The UI export and
//! custom text can describe the same declaration. Assign it a single owner.
use super::{inventory, Alias, Constant, Inventory, Variable};
use crate::{
    declarations::{declarations, Detail},
    observers::API,
    source::ScalarText,
    tokens, Kind,
};
use std::collections::HashSet;

type Names = HashSet<String>;
pub type Script = (Option<String>, String);
pub type Source = (String, Names);

#[derive(Default)]
pub struct Declarations {
    pub constants: Vec<Constant>,
    pub records: Vec<(String, String)>,
    pub variables: Vec<Variable>,
}

fn kind<'a>(detail: &Detail<'a>) -> &'a str {
    match detail {
        Detail::Record { .. } => "struct",
        Detail::Constant(_) => "const",
        Detail::Variable { kind, .. } => kind,
    }
}

impl Declarations {
    /// Preserve the order selected by the provider, including a record type
    /// requested only upon encountering its first verified instance.
    pub fn append_selected(
        &mut self,
        source: &str,
        entries: Vec<crate::declarations::Declaration<'_>>,
        indices: &[usize],
    ) -> Result<(), String> {
        let text = ScalarText::new(source);
        let mut rows: Vec<_> = entries.into_iter().map(Some).collect();
        let selected = indices
            .iter()
            .map(|&i| {
                rows.get_mut(i)
                    .and_then(Option::take)
                    .ok_or_else(|| format!("Invalid or repeated provider declaration index {i}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        for entry in selected {
            self.add(&text, entry.name, entry.detail);
        }
        Ok(())
    }

    fn add(&mut self, text: &ScalarText<'_>, name: &str, detail: Detail<'_>) {
        match detail {
            Detail::Record { start, end } => self
                .records
                .push((name.into(), text.slice(start, end).to_owned())),
            Detail::Constant(value) => self
                .constants
                .push((name.into(), value.into_iter().map(String::from).collect())),
            Detail::Variable { kind, dimensions } => self.variables.push((
                kind.into(),
                name.into(),
                dimensions
                    .into_iter()
                    .map(|axes| axes.into_iter().map(String::from).collect())
                    .collect(),
            )),
        }
    }

    fn import(&mut self, other: Self, local: &Names) {
        self.constants.extend(
            other
                .constants
                .into_iter()
                .filter(|(name, _)| !local.contains(name)),
        );
        self.records.extend(
            other
                .records
                .into_iter()
                .filter(|(name, _)| !local.contains(name)),
        );
        self.variables.extend(
            other
                .variables
                .into_iter()
                .filter(|(_, name, _)| !local.contains(name)),
        );
    }
}

pub struct Plan {
    pub storage: Inventory,
    pub local: Names,
    pub unused: Names,
    pub scripts: HashSet<Option<String>>,
    pub banks: Vec<String>,
    pub warnings: Vec<String>,
}

fn include(source: &str) -> bool {
    let mut previous = false;
    for token in tokens(source).flatten() {
        if previous && token.kind == Kind::String {
            return true;
        }
        previous = token.text == "include";
    }
    false
}

pub fn collect(
    export: &str,
    includes: &[Source],
    libraries: &[String],
    scripts: &[Script],
    external: Declarations,
    aliases: Vec<Alias>,
) -> Result<Plan, String> {
    let mut items = Declarations::default();
    let mut unused = Names::new();
    let mut banks = vec![];
    let mut warnings = vec![];
    let mut active = HashSet::new();
    // Includes are supplied in publication order. A reference outside the
    // declaring file (including a dynamic lookup by name) keeps a bank live.
    for (id, (src, idle)) in includes.iter().enumerate() {
        let text = ScalarText::new(src);
        for decl in declarations(src)? {
            let name = decl.name;
            if kind(&decl.detail) == "bank"
                && idle.contains(name)
                && !export.contains(name)
                && includes
                    .iter()
                    .enumerate()
                    .all(|(i, (other, _))| id == i || !other.contains(name))
            {
                unused.insert(name.into());
            }
            items.add(&text, name, decl.detail);
        }
    }
    let prefixes = libraries
        .iter()
        .filter(|id| !id.is_empty() && *id != API)
        .map(|id| format!("lib{id}_"))
        .collect::<Vec<_>>();
    let owned = |kind: &str, name: &str| {
        prefixes.iter().any(|prefix| name.starts_with(prefix))
            && (matches!(kind, "struct" | "const") || name.contains("_gv_"))
    };
    let mut published = HashSet::new();
    if !prefixes.is_empty() || !scripts.is_empty() {
        let text = ScalarText::new(export);
        for decl in declarations(export)? {
            let ty = kind(&decl.detail);
            published.insert((ty, decl.name));
            if !owned(ty, decl.name) {
                continue;
            }
            if ty == "bank" {
                banks.push(format!(
                    "ExternalBank\tbank\t{}\tHandle only. Never rewind external files",
                    decl.name
                ));
            } else {
                items.add(&text, decl.name, decl.detail);
            }
        }
    }
    let local = items
        .constants
        .iter()
        .map(|(n, _)| n)
        .chain(items.records.iter().map(|(n, _)| n))
        .chain(items.variables.iter().map(|(_, n, _)| n))
        .cloned()
        .collect();
    items.import(external, &local);
    for (id, source) in scripts {
        let Ok(contents) = declarations(source) else {
            warnings.push(format!(
                "Unsupported\tCustomScript\t{}\tIncomplete declaration block",
                id.as_deref().unwrap_or("?")
            ));
            continue;
        };
        if !contents.is_empty() || (!includes.is_empty() && include(source)) {
            active.insert(id.clone());
        }
        let text = ScalarText::new(source);
        for decl in contents {
            let ty = kind(&decl.detail);
            if published.contains(&(ty, decl.name)) && !owned(ty, decl.name) {
                items.add(&text, decl.name, decl.detail);
            }
        }
    }
    let storage = inventory(items.constants, items.records, items.variables, aliases)?;
    Ok(Plan {
        storage,
        local,
        unused,
        scripts: active,
        banks,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_storage_wins_and_only_compiled_gui_blocks_contribute() {
        let source="const int libX_N=3; struct libX_T {int n;}; libX_T[libX_N] libX_gv_rows; bank libX_gv_file; bool resumed;";
        let imports = Declarations {
            variables: vec![("fixed".into(), "libX_gv_rows".into(), vec![])],
            ..Default::default()
        };
        let gui = vec![(Some("A".into()), format!("{source} int stale;"))];
        let plan = collect(source, &[], &["X".into()], &gui, imports, vec![]).unwrap();
        assert_eq!(plan.storage.fields.len(), 2);
        assert_eq!(plan.storage.fields[0].0, "libX_gv_rows[i0].n");
        assert_eq!(plan.storage.fields[1].0, "resumed");
        assert_eq!(plan.banks.len(), 1);
    }
    #[test]
    fn ignore_comment_includes_and_keep_foreign_references_live() {
        let src = vec![
            (
                "bank idleProfile,activeProfile;".into(),
                Names::from(["idleProfile".into(), "activeProfile".into()]),
            ),
            ("void Use(){Read(activeProfile);}".into(), Names::new()),
        ];
        let gui = vec![
            (Some("stub".into()), "/*\ninclude \"fake\"\n*/".into()),
            (Some("ok".into()), "include \"real\"".into()),
        ];
        let plan = collect("", &src, &[], &gui, Declarations::default(), vec![]).unwrap();
        assert_eq!(plan.unused, Names::from(["idleProfile".into()]));
        assert_eq!(plan.scripts, HashSet::from([Some("ok".into())]));
    }
}
