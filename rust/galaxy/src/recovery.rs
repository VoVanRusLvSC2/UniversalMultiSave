//! Merge Recovery facts across complete top-level chunks. The JS worker
//! only sees one chunk at a time. A later body can shadow every earlier use.
use crate::source::{self, View};
use std::collections::{HashMap, HashSet};

pub type Site = (usize, usize, String);
type CallFacts = (Vec<String>, Vec<Site>);
type Declaration = (String, usize, usize, bool);
type Reference = (String, usize, usize);
type Body = (String, usize);
type OrderFacts = (Vec<Declaration>, Vec<Reference>, Vec<Reference>, Vec<Body>);

/// The VM may return null for invalid ASTs or raise a host-specific error.
/// Keep those results distinct from a well-formed file with zero references.
pub enum Error<E> {
    Host(E),
    Invalid(String),
}

pub fn calls<E>(
    text: &str,
    mut wanted: HashSet<String>,
    exclude_local: bool,
    mut query: impl FnMut(&str) -> Result<String, E>,
) -> Result<Option<Vec<Site>>, Error<E>> {
    let mut offset = 0;
    let mut parts = Vec::new();
    for (_, chunk) in source::chunks(text) {
        let json = query(chunk).map_err(Error::Host)?;
        let facts: Option<CallFacts> =
            serde_json::from_str(&json).map_err(|e| Error::Invalid(e.to_string()))?;
        let Some((local, sites)) = facts else {
            return Ok(None);
        };
        if exclude_local {
            for name in local {
                wanted.remove(&name);
            }
        }
        let mut part = Vec::new();
        let size = chunk.encode_utf16().count();
        for (start, end, name) in sites {
            if end < start || end > size {
                return Err(Error::Invalid(format!("Invalid Recovery span for {name}")));
            }
            if wanted.contains(&name) {
                part.push((start + offset, end + offset, name));
            }
        }
        offset += size;
        parts.push(part);
    }
    // Recovery pops nodes off a LIFO stack, including top-level declarations.
    Ok(Some(
        parts
            .into_iter()
            .rev()
            .flatten()
            .filter(|(_, _, name)| wanted.contains(name))
            .collect(),
    ))
}

#[derive(Default)]
pub struct BindingOrder {
    // Declarations have file scope, function bodies have project scope.
    bodies: HashMap<String, String>,
}

fn has_bindings(source: &str) -> bool {
    source.as_bytes().windows(3).enumerate().any(|(i, name)| {
        name.eq_ignore_ascii_case(b"ums")
            && !source[..i].chars().next_back().is_some_and(crate::word)
    })
}

#[derive(Copy, Clone)]
struct Location {
    part: usize,
    offset: usize,
    row: usize,
}

impl BindingOrder {
    pub fn check<E>(
        &mut self,
        path: &str,
        text: &str,
        mut query: impl FnMut(&str) -> Result<Option<String>, E>,
    ) -> Result<String, Error<E>> {
        if !has_bindings(text) {
            return Ok(String::new());
        }
        let mut declarations = Vec::new();
        let mut seen = HashSet::new();
        let mut references = HashMap::new();
        let mut invocations = HashMap::new();
        let mut report = format!("DeclarationOrder\t{path}\tGenerated bindings checked\n");
        for (part, (line, chunk)) in source::chunks(text).into_iter().enumerate() {
            if !has_bindings(chunk) {
                continue;
            }
            let masked = chunk
                .contains("/*")
                .then(|| source::mask(chunk, View::Recovery));
            let raw = query(masked.as_deref().unwrap_or(chunk)).map_err(Error::Host)?;
            let Some(json) = raw else {
                report=format!("RecoveryPartial\t{path}\tCannot validate generated binding order from line {}\n",line+1);
                break;
            };
            let (decls, refs, calls, bodies): OrderFacts =
                serde_json::from_str(&json).map_err(|e| Error::Invalid(format!("{path}: {e}")))?;
            for (name, row) in bodies {
                let location = format!("{path}:{}", line + row);
                if let Some(first) = self.bodies.get(&name) {
                    return Err(Error::Invalid(format!(
                        "{location}: duplicate function {name}, first defined at {first}"
                    )));
                }
                self.bodies.insert(name, location);
            }
            for (name, offset, row, function) in decls {
                if seen.insert(name.clone()) {
                    declarations.push((
                        name,
                        Location {
                            part,
                            offset,
                            row: line + row,
                        },
                        function,
                    ));
                }
            }
            for (target, items) in [(&mut references, refs), (&mut invocations, calls)] {
                for (name, offset, row) in items {
                    target.entry(name).or_insert(Location {
                        part,
                        offset,
                        row: line + row,
                    });
                }
            }
        }
        // Keep source order so the first reported problem is reproducible.
        for (name, decl, function) in declarations {
            let uses = if function { &invocations } else { &references };
            if let Some(site) = uses.get(&name) {
                if (site.part, site.offset) < (decl.part, decl.offset) {
                    return Err(Error::Invalid(format!(
                        "{path}:{}: {name} used before declaration on line {}",
                        site.row, decl.row
                    )));
                }
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_definitions_shadow_earlier_calls() {
        let prefix = format!("// {}\nvoid Start(){{}}", "🦀".repeat(400_000));
        let code = format!("{prefix}void Local(){{}}");
        let facts = [
            r#"[[],[[2,4,"Local"],[8,10,"Keep"]]]"#,
            r#"[["Local"],[[0,4,"Keep"]]]"#,
        ];
        let mut input = facts.into_iter();
        let result = calls(
            &code,
            HashSet::from(["Local".into(), "Keep".into()]),
            true,
            |_| Ok::<_, ()>(input.next().unwrap().into()),
        );
        let Ok(Some(sites)) = result else {
            panic!("expected two sites")
        };
        assert_eq!(sites.len(), 2);
        assert_eq!(sites[0].0, prefix.encode_utf16().count());
        assert_eq!(sites[1].0, 8);
    }

    #[test]
    fn file_and_project_scope() {
        let mut order = BindingOrder::default();
        let body = |_: &str| Ok::<_, ()>(Some(r#"[[],[],[],[["UMS_Test",3]]]"#.into()));
        assert!(order.check("a", "UMS_Test", body).is_ok());
        assert!(
            matches!(order.check("b","ums_Test",body),Err(Error::Invalid(message)) if message.contains("first defined at a:3"))
        );
        assert!(
            matches!(order.check("c","ums_Test",|_|Ok::<_,()>(None)),Ok(report) if report.contains("RecoveryPartial"))
        );
        assert!(matches!(
            order.check("d", "ums_Test", |_| Err("VM failed")),
            Err(Error::Host("VM failed"))
        ));
    }

    #[test]
    fn forward_invocation_and_prototype() {
        let mut order = BindingOrder::default();
        let early = r#"[[["UMS47",15,3,true]],[],[["UMS47",2,1]],[]]"#;
        let late = r#"[[["UMS47",1,1,true],["UMS47",15,3,true]],[],[["UMS47",2,1]],[]]"#;
        assert!(
            matches!(order.check("map","UMS47",|_|Ok::<_,()>(Some(early.into()))),Err(Error::Invalid(message)) if message.starts_with("map:1:"))
        );
        assert!(order
            .check("map", "UMS47", |_| Ok::<_, ()>(Some(late.into())))
            .is_ok());
    }
}
