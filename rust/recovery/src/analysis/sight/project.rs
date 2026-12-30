//! Choose exactly one editable owner of the visibility hooks. A GUI script
//! may need forward declarations before the first trigger. An include owns
//! its own imports and must never receive the GUI header twice.
use super::{Analysis, Binding, Check, Failure, Input};
use std::collections::HashMap;
use ums_galaxy::{
    inventory::policy::Field,
    vision::{anchors, Mixed, Registry},
};

#[derive(Default)]
pub struct Project {
    pub code: String,
    pub runtime: String,
    pub includes: Vec<String>,
    pub original: Option<String>,
    pub fields: Vec<Field>,
    pub ids: Vec<i32>,
    pub external: HashMap<String, i32>,
    pub entries: Vec<(usize, String)>,
    pub adopted: HashMap<String, i32>,
    pub labels: Vec<String>,
    pub motion: Vec<i32>,
    pub mixed: Mixed,
}

pub type Patch = (Option<usize>, Binding);

impl Analysis<'_> {
    pub fn map_vision(&mut self, project: Project) -> Result<Option<Patch>, Failure> {
        let Project {
            code,
            runtime,
            mut includes,
            original,
            fields,
            ids,
            external,
            adopted,
            entries,
            labels,
            motion,
            mixed,
        } = project;
        let handles = |s: &String| s.contains("VisRevealer");
        let areas = |s: &String| s.contains("VisRevealArea");
        let creates = code.contains("VisRevealerCreate") || runtime.contains("VisRevealerCreate");
        let include_handles = includes.iter().any(handles);
        if include_handles || (!creates && includes.iter().any(areas)) {
            if handles(&code) {
                return Ok(None);
            }
            let mut candidates = includes.iter().enumerate().filter(|(_, part)| {
                if include_handles {
                    handles(part)
                } else {
                    areas(part)
                }
            });
            let Some((index, _)) = candidates.next() else {
                return Ok(None);
            };
            if candidates.next().is_some() {
                return Ok(None);
            }
            let Some(registry) = Registry::new(ids, fields, None, external) else {
                return Ok(None);
            };
            let mut placed = if let Some(source) = original
                .as_ref()
                .filter(|s| s.contains("RegionEntireMap") && s.contains("VisRevealerLastCreated"))
            {
                let mut lowered = includes.clone();
                lowered.push(runtime.clone());
                self.vision_rules(source, &registry.fields, &[], &[], Check::Whole(&lowered))?
            } else {
                vec![]
            };
            if let Some(source) = original.as_deref() {
                let mut lowered: Vec<_> = includes.iter().map(String::as_str).collect();
                lowered.push(&runtime);
                placed.extend(ums_galaxy::vision::owned::discover_with_entries(
                    source,
                    &lowered,
                    &registry.fields,
                    &placed,
                    &entries,
                ));
            }
            let input = Input {
                source: includes.swap_remove(index),
                runtime,
                other: code,
                declarations: None,
                mixed,
                named: HashMap::new(),
                placed,
            };
            return Ok(self
                .bind_vision(&registry, input)?
                .map(|edits| (Some(index), edits)));
        }
        if !creates && !areas(&runtime) && !areas(&code) {
            return Ok(None);
        }
        let Some((prefix, head, body)) = anchors::trigger_parts(&code) else {
            return Ok(None);
        };
        let prefix_fields = self
            .declarations(prefix, vec![], false, true)?
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, kind, _)| kind == "revealer")
            .map(|(path, kind, axes)| Field { path, kind, axes })
            .collect::<Vec<_>>();
        let mut named = HashMap::new();
        if includes.is_empty() && !labels.is_empty() {
            for (name, labels) in self.named_vision(code.clone(), labels)? {
                named.insert(name, labels.len());
            }
        }
        let source = original.unwrap_or_else(|| {
            let mut s = code.clone();
            for part in &includes {
                s.push('\n');
                s.push_str(part);
            }
            s
        });
        let lowered = [body.to_owned(), runtime];
        let mut placed = self.vision_rules(
            &source,
            &prefix_fields,
            &ids,
            &motion,
            Check::Lowered(&lowered),
        )?;
        let Some(registry) = Registry::new(ids, fields, Some(prefix_fields), external) else {
            return Ok(None);
        };
        let mut compiled = vec![lowered[0].as_str(), lowered[1].as_str()];
        compiled.extend(includes.iter().map(String::as_str));
        placed.extend(ums_galaxy::vision::owned::discover_with_entries(
            &source,
            &compiled,
            &registry.fields,
            &placed,
            &entries,
        ));
        placed.extend(registry.adopted(&adopted, &placed));
        let [source, runtime] = lowered;
        let input = Input {
            source,
            runtime,
            other: String::new(),
            declarations: Some(prefix.into()),
            mixed,
            named,
            placed,
        };
        let Some(mut out) = self.bind_vision(&registry, input)? else {
            return Ok(None);
        };
        let headers = if head.len() < prefix.len() {
            anchors::prototypes(&out.runtime)
        } else {
            String::new()
        };
        out.source = format!("{head}{headers}{}", out.source);
        Ok(Some((None, out)))
    }
}
