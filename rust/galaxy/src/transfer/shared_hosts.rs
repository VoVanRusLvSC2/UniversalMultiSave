//! Recover dialog parents from groups of children without evaluating map code.
//! Work with source indices so the caller can keep unmodified AST descriptors.
use super::{Names, Routes};
use crate::keys::binding_key;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Field {
    pub path: String,
    pub kind: String,
    /// None denotes a scalar. Multi-dimensional rows are not seat projections.
    pub width: Option<String>,
}

pub type Origins = HashMap<String, (String, usize)>;

pub fn bindings(
    fields: &[Field],
    origins: &Origins,
    includes: &Names,
    excluded: &Names,
) -> Vec<(String, String, String)> {
    fields
        .iter()
        .filter_map(|field| {
            let Field { path, kind, width } = field;
            let root = path.strip_suffix("[i0]").unwrap_or(path);
            let (witness, line) = origins.get(root)?;
            let size = width.as_ref()?;
            if includes.contains(root)
                || excluded.contains(path)
                || kind != witness
                || !size.bytes().all(|c| c.is_ascii_digit())
                || !(2..=30).contains(&size.parse::<usize>().ok()?)
            {
                return None;
            }
            let info = format!(
                "SharedUI\t{kind}\t{path}\tOne property record, slot mask and per-seat flags. \
             Single group assignment at line {line}. Requires live handle."
            );
            Some((path.clone(), kind.clone(), info))
        })
        .collect()
}

#[derive(Default, Debug)]
pub struct Descriptor {
    pub name: String,
    pub parent: String,
    pub field: Option<String>,
    pub single: bool,
}

#[derive(Debug)]
pub struct Family {
    pub name: String,
    pub path: String,
    pub children: Vec<usize>,
    /// A named dialog already has a bank identity. Only inferred dialogs
    /// need a synthetic declaration and a consensus probe.
    pub probe: Option<(String, String)>,
}

struct Registry<'a> {
    fields: HashMap<&'a str, &'a Field>,
    shared: &'a Routes,
    excluded: &'a Names,
    entries: &'a [Descriptor],
    source: &'a str,
}

impl Registry<'_> {
    fn scalar(&self, path: &str, kind: &str) -> bool {
        self.fields
            .get(path)
            .is_some_and(|f| f.kind == kind && f.width.is_none())
    }

    fn family(&self, root: &Descriptor, children: Vec<usize>) -> Option<Family> {
        let id = root.name.strip_prefix('#')?;
        let named = root.field.as_deref().filter(|s| !s.is_empty());
        let name = named.map(str::to_owned).unwrap_or_else(|| {
            format!("umsHost47{}", binding_key(&format!("{id}[i0]"), "Control"))
        });
        if self.excluded.contains(&name) || children.is_empty() {
            return None;
        }
        let path = if named.is_some() {
            if !self.scalar(&name, "Dialog") {
                return None;
            }
            name.clone()
        } else {
            if self.source.contains(&name) {
                return None;
            }
            format!("{name}[i0]")
        };

        // A partial roster cannot establish ownership. Validate all members
        // before adding either the parent or its scalar siblings to the plan.
        let mut probes = String::new();
        let mut flags = Vec::new();
        for &idx in &children {
            let child = &self.entries[idx];
            let field = if child.single {
                if self.excluded.contains(&child.name) || !self.scalar(&child.name, "Control") {
                    return None;
                }
                child.name.clone()
            } else {
                let key = format!("{}[i0]", child.name);
                if self.shared.get(&key)?.as_str() != "Control" {
                    return None;
                }
                key
            };
            let width = self
                .fields
                .get(field.as_str())?
                .width
                .as_deref()
                .unwrap_or("1");
            if named.is_none() {
                probes.push_str(
                    &galaxy!("SharedUIProbeChild")
                        .replace("@count", width)
                        .replace("@child", &field.replace("[i0]", "[slot]")),
                );
                flags.push(format!(
                    "UMS_LoadInt(\"{}Slots47\")>1",
                    binding_key(&field, "Control")
                ));
            }
        }
        let probe = named.is_none().then(|| {
            (
                galaxy!("SharedUIProbe")
                    .replace("@host", &name)
                    .replace("@children", probes.trim_end())
                    .replace("@key", &binding_key(&path, "Dialog")),
                format!(" || ((mask>0)!=({}))", flags.join(" || ")),
            )
        });
        Some(Family {
            name,
            path,
            children,
            probe,
        })
    }
}

pub fn families(
    source: &str,
    fields: &[Field],
    entries: &[Descriptor],
    shared: &Routes,
    excluded: &Names,
) -> HashMap<usize, Family> {
    let mut groups = HashMap::<&str, Vec<usize>>::new();
    for (i, d) in entries.iter().enumerate() {
        if d.parent.starts_with('#') {
            groups.entry(&d.parent).or_default().push(i);
        }
    }
    let reg = Registry {
        fields: fields.iter().map(|f| (f.path.as_str(), f)).collect(),
        shared,
        excluded,
        entries,
        source,
    };
    let mut out = HashMap::new();
    for (i, d) in entries.iter().enumerate() {
        if d.parent.starts_with('#') || !d.name.starts_with('#') {
            continue;
        }
        if let Some(children) = groups.get(d.name.as_str()) {
            if let Some(family) = reg.family(d, children.clone()) {
                out.insert(i, family);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_siblings_must_have_one_proven_owner() {
        let fields = [
            Field {
                path: "buttons[i0]".into(),
                kind: "Control".into(),
                width: Some("17".into()),
            },
            Field {
                path: "caption".into(),
                kind: "Control".into(),
                width: None,
            },
        ];
        let entries = [
            Descriptor {
                name: "#buttons".into(),
                ..Default::default()
            },
            Descriptor {
                name: "buttons".into(),
                parent: "#buttons".into(),
                ..Default::default()
            },
            Descriptor {
                name: "caption".into(),
                parent: "#buttons".into(),
                single: true,
                ..Default::default()
            },
        ];
        let shared = Routes::from([("buttons[i0]".into(), "Control".into())]);
        let run =
            |source: &str, excluded: Names| families(source, &fields, &entries, &shared, &excluded);
        let out = run("", Names::new());
        let f = &out[&0];
        let (body, guard) = f.probe.as_ref().unwrap();
        assert_eq!(f.children, [1, 2]);
        assert!(body.contains("slot<17"));
        assert!(body.contains("DialogControlGetDialog(caption)"));
        assert_eq!(guard.matches("Slots47").count(), 2);
        assert!(run(&f.name, Names::new()).is_empty());
        assert!(run("", Names::from(["caption".into()])).is_empty());
        assert!(families("", &fields, &entries, &Routes::new(), &Names::new()).is_empty());
    }
    #[test]
    fn only_complete_seat_masks_are_admitted() {
        let origins = Origins::from([("b".into(), ("Control".into(), 7))]);
        let field = Field {
            path: "b[i0]".into(),
            kind: "Control".into(),
            width: Some("30".into()),
        };
        let run = |f: Field| bindings(&[f], &origins, &Names::new(), &Names::new());
        assert_eq!(run(field.clone()).len(), 1);
        for size in ["+4", "1", "31", "N"] {
            assert!(run(Field {
                width: Some(size.into()),
                ..field.clone()
            })
            .is_empty());
        }
    }
}
