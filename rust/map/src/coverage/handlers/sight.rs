//! Resolve revealers before circle events. The selected owner defines the
//! region constructor that the event journal must call during replay.
use super::{expanded, Analysis, Failure, Manifest};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    inventory::policy::Field,
    storage,
    vision::{
        codec::{Entry, Recipes, Rule},
        fixed,
    },
};
use ums_recovery::analysis::{region_origins::Regions, sight::Project};

#[derive(Default)]
pub struct Lifecycle {
    pub entries: Vec<Entry>,
    pub recipes: Recipes,
    pub owners: Vec<String>,
    pub capture: Vec<&'static str>,
    pub restore: Vec<&'static str>,
}

impl Lifecycle {
    pub fn artifact(&self) -> Value {
        let rules = self
            .recipes
            .iter()
            .map(|(key, rule)| {
                let recipe = match rule {
                    Rule::Dynamic => json!("dynamic"),
                    Rule::Owned => json!("owned"),
                    Rule::Adopted { recipe, id } => json!({"adopted":[recipe,id]}),
                    Rule::Empty => json!("empty"),
                    Rule::Entire => json!("entire"),
                    Rule::Placed(ids) => json!({"placed":ids}),
                };
                (key, recipe)
            })
            .collect::<BTreeMap<_, _>>();
        json!({"entries":self.entries,"owners":self.owners,"rules":rules,"capture":self.capture,"restore":self.restore})
    }
}

pub(super) struct Inputs<'a> {
    pub original: &'a str,
    pub references: &'a Manifest,
    pub regions: &'a Regions,
    pub external: HashMap<String, i32>,
    pub providers: &'a [(String, String)],
    pub fields: &'a [storage::Field],
    pub stored: &'a [storage::Field],
}

fn id(value: &i64) -> Result<i32, Failure> {
    i32::try_from(*value)
        .map_err(|_| Failure::InvalidPlan("Region identifier exceeds Galaxy int".into()))
}

fn revealers<'a>(rows: impl Iterator<Item = &'a storage::Field>) -> Vec<Field> {
    rows.filter(|(_, kind, _)| kind == "revealer")
        .map(|(path, kind, axes)| Field {
            path: path.clone(),
            kind: kind.clone(),
            axes: axes.clone(),
        })
        .collect()
}

impl Inputs<'_> {
    pub fn fixed(&self, ast: &mut Analysis) -> Result<fixed::Fixed, Failure> {
        if !self.original.contains("VisRevealerCreate") {
            return Ok(vec![]);
        }
        // A shared last-created cursor (including anonymous reveals) needs
        // the full journal. The compact path cannot retire anonymous owners.
        if let Ok(syntax) = ums_galaxy::calls::Syntax::parse(self.original) {
            let mut creates = 0;
            let mut captures = 0;
            for c in syntax.calls("VisRevealer") {
                match c.name {
                    "VisRevealerCreate" => creates += 1,
                    "VisRevealerLastCreated"
                        if c.index > 0 && syntax.items[c.index - 1].text == "=" =>
                    {
                        captures += 1
                    }
                    "VisRevealerLastCreated" => return Ok(vec![]),
                    _ => {}
                }
            }
            if creates != captures {
                return Ok(vec![]);
            }
        }
        let declarations = ast
            .declarations(self.original, vec![], true, true)?
            .unwrap_or_default();
        ast.fixed_vision(
            self.original.to_owned(),
            &revealers(declarations.iter()),
            true,
        )
    }

    pub fn apply(
        self,
        ast: &mut Analysis,
        fixed: fixed::Fixed,
        output: &mut expanded::Output,
        includes: &mut [(String, String)],
    ) -> Result<Lifecycle, Failure> {
        if !self.original.contains("VisReveal") {
            return Ok(Lifecycle::default());
        }
        let runtime = &mut output.runtime.frames.script;
        if !fixed.is_empty() {
            let transformed = std::iter::once(output.code.as_str())
                .chain(std::iter::once(runtime.as_str()))
                .chain(includes.iter().map(|(_, body)| body.as_str()))
                .collect::<Vec<_>>()
                .join("\n");
            let emitted = fixed::emit(fixed, &transformed);
            if emitted.owners.is_empty() {
                return Ok(Lifecycle::default());
            }
            runtime.insert_str(0, &emitted.source);
            let mut owners = emitted.owners.into_keys().collect::<Vec<_>>();
            owners.sort();
            return Ok(Lifecycle {
                owners,
                capture: vec!["UMSR_SaveVision();"],
                restore: vec!["UMSR_LoadVision();"],
                ..Default::default()
            });
        }

        let mut mixed = ums_galaxy::vision::Mixed::new();
        for (key, (ids, names, witnesses)) in &self.regions.rectangles {
            // Rectangle candidates with outstanding witnesses cannot be replayed.
            if witnesses.is_empty() {
                mixed.insert(
                    key.clone(),
                    (
                        ids.iter().map(id).collect::<Result<Vec<_>, _>>()?,
                        names.clone(),
                    ),
                );
            }
        }
        let mut adopted = HashMap::new();
        for (root, id) in &self.external {
            let mut sources = self.providers.iter().filter(|(_, s)| s.contains(root));
            let Some((_, provider)) = sources.next() else {
                continue;
            };
            if sources.next().is_none()
                && ast.vision_origin(provider, root, &[*id], true)? == Some(*id)
                && ast.player_vision(&format!("{provider}\n{}", self.original), root, &[*id])?
                    == Some(*id)
            {
                adopted.insert(root.clone(), *id);
            }
        }
        let entries = output
            .notes
            .iter()
            .chain(&output.runtime.frames.notes)
            .filter_map(|row| {
                let mut columns = row.split('\t');
                if columns.next()? != "RecursiveEntry" {
                    return None;
                }
                let owner = columns.next()?.parse().ok()?;
                let function = columns.next()?.to_owned();
                columns.next().is_none().then_some((owner, function))
            })
            .collect();
        let project = Project {
            entries,
            adopted,
            original: Some(self.original.to_owned()),
            code: output.code.clone(),
            runtime: runtime.clone(),
            includes: includes.iter().map(|(_, body)| body.clone()).collect(),
            fields: revealers(self.stored.iter().chain(self.fields)),
            external: self.external,
            ids: self.references.regions.ids.clone(),
            labels: self.references.regions.labels.clone(),
            motion: self
                .references
                .moving
                .iter()
                .map(id)
                .collect::<Result<_, _>>()?,
            mixed,
        };
        let Some((owner, patch)) = ast.map_vision(project)? else {
            return Ok(Lifecycle::default());
        };
        match owner {
            Some(i) => super::replace_include(includes, &mut output.files, i, patch.source)?,
            None => output.code = patch.source,
        }
        *runtime = patch.runtime;
        let p = patch.program;
        Ok(Lifecycle {
            entries: p.entries,
            recipes: p.recipes,
            owners: p.owners,
            capture: p.capture,
            restore: p.restore,
        })
    }
}

pub(super) fn camera(
    ast: &mut Analysis,
    output: &mut expanded::Output,
    includes: &mut [(String, String)],
) -> Result<usize, Failure> {
    let units = std::iter::once(&output.code)
        .chain(std::iter::once(&output.runtime.frames.script))
        .chain(includes.iter().map(|(_, body)| body));
    if !units.clone().any(|s| s.contains("CameraSetBounds")) {
        return Ok(0);
    }
    let Some((texts, count)) = ast.camera_bounds(units.cloned().collect())? else {
        return Ok(0);
    };
    if texts.len() != includes.len() + 2 {
        return Err(Failure::InvalidPlan(
            "Incomplete camera source inventory".into(),
        ));
    }
    let mut parts = texts.into_iter();
    output.code = parts.next().unwrap();
    output.runtime.frames.script = parts.next().unwrap();
    for (index, text) in parts.enumerate() {
        if includes[index].1 != text {
            super::replace_include(includes, &mut output.files, index, text)?;
        }
    }
    Ok(count)
}
