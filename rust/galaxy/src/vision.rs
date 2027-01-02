//! Vision projection for both GUI maps and script-only includes.
//! Produce a complete plan before changing any caller-owned source or registry.
pub mod anchors;
pub mod camera;
pub mod codec;
pub mod fixed;
pub mod hooks;
pub mod owned;
pub mod packed;
pub mod proofs;
pub mod rectangles;
#[cfg(test)]
mod tests;

use crate::{inventory::policy::Field, templates::render, transfer::registry::layout::declaration};
use codec::{Codec, Entry, Recipes};
use proofs::Proof;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub type Mixed = BTreeMap<String, (Vec<i32>, Vec<String>)>;
#[derive(Default)]
pub struct Registry {
    pub ids: Vec<i32>,
    pub fields: Vec<Field>,
    adoption: Vec<String>,
}

fn adoption(root: &str, width: &str, id: i32) -> String {
    format!("    p=0; while (p<{width}) {{ UMSR47_Adopt({root}[p],p,RegionFromId({id})); p+=1; }}")
}

impl Registry {
    pub fn new(
        ids: Vec<i32>,
        rows: Vec<Field>,
        prefix: Option<Vec<Field>>,
        external: HashMap<String, i32>,
    ) -> Option<Self> {
        let mut prefix = prefix;
        let mut adoption = vec![];
        for row in &rows {
            let root = row.path.split('[').next()?;
            let Some(id) = external.get(root) else {
                continue;
            };
            let [(_, width)] = row.axes.as_slice() else {
                return None;
            };
            if width.parse::<usize>().ok()? > 16 || !ids.contains(id) {
                return None;
            }
            adoption.push(self::adoption(root, width, *id));
            if let Some(fields) = &mut prefix {
                if fields.iter().all(|other| other.path != row.path) {
                    fields.push(Field {
                        path: row.path.clone(),
                        kind: row.kind.clone(),
                        axes: row.axes.clone(),
                    });
                }
            }
        }
        Some(Self {
            ids,
            fields: prefix.unwrap_or(rows),
            adoption,
        })
    }

    /// Only a proven producer that publishes into its owner's exact seat
    /// can use the remapped alias codec. Other providers keep the live route.
    pub fn adopted(&self, sources: &HashMap<String, i32>, known: &[Proof]) -> Vec<Proof> {
        self.fields
            .iter()
            .filter_map(|row| {
                let root = row.path.strip_suffix("[i0]")?;
                let [(_, width)] = row.axes.as_slice() else {
                    return None;
                };
                let id = *sources.get(root)?;
                if row.kind != "revealer"
                    || known.iter().any(|r| r.0 == row.path)
                    || !self.adoption.contains(&adoption(root, width, id))
                {
                    return None;
                }
                let recipe = self.ids.iter().position(|v| *v == id)? + 4;
                Some((row.path.clone(), 1, codec::Rule::Adopted { recipe, id }))
            })
            .collect()
    }

    pub fn generate(
        &self,
        ctx: &Context,
        named: &HashMap<String, usize>,
        verified: &[Proof],
        mixed: &Mixed,
    ) -> Result<Option<Program>, String> {
        let mut modules = vec![galaxy!("VisionOwners"), galaxy!("VisionState")];
        if ctx.timed {
            modules.push(galaxy!("VisionDuration50"));
        }
        if ctx.playable {
            modules.push(galaxy!("VisionPlayable"));
        }
        if ctx.table {
            modules.push(galaxy!("VisionTable"));
        }
        if !self.adoption.is_empty() {
            modules.push(galaxy!("VisionAdopt"));
        }
        let used = hooks::reserved(ctx.namespace);
        if modules
            .iter()
            .any(|text| !hooks::reserved(text).is_disjoint(&used))
        {
            return Ok(None);
        }
        let Some(entries) = proofs::inventory(&self.fields, named, verified) else {
            return Ok(None);
        };
        let recipes: Recipes = entries
            .iter()
            .filter_map(|(path, _, _)| {
                verified
                    .iter()
                    .find(|r| &r.0 == path)
                    .map(|r| (path.clone(), r.2.clone()))
            })
            .collect();
        let codec = Codec::build(&entries, &recipes)?;
        let mut keys = vec![];
        let mut values = vec![];
        for (i, id) in self.ids.iter().enumerate() {
            keys.push(format!(
                "    if (area==RegionFromId({id})) {{ return {}; }}",
                i + 4
            ));
            values.push(format!(
                "    if (recipe=={}) {{ return RegionFromId({id}); }}",
                i + 4
            ));
        }
        // A placed ID has priority over the dynamic constructor cache.
        let fallbacks = mixed
            .iter()
            .filter(|(_, (allowed, surfaces))| {
                surfaces.iter().any(|s| s == "VisRevealerCreate/2/1")
                    && allowed.iter().all(|id| self.ids.contains(id))
            })
            .map(|(field, _)| format!("    if (area=={field}) {{ return 2; }}"))
            .collect::<Vec<_>>();
        if !fallbacks.is_empty() {
            if ctx.namespace.contains("UMSR49_MixedRecipe")
                || ctx.other.contains("UMSR49_MixedRecipe")
            {
                return Ok(None);
            }
            keys.push("    if (UMSR49_MixedRecipe(area)==2) { return 2; }".into());
        }
        let mut header = render(
            galaxy!("VisionOwners"),
            &[
                ("placedKeys", &keys.join("\n")),
                ("placedValues", &values.join("\n")),
            ],
        );
        let mut capture = vec![];
        let mut restore = vec![];
        if !self.adoption.is_empty() {
            let adopt = render(
                galaxy!("VisionAdopt"),
                &[("bindings", &self.adoption.join("\n"))],
            );
            header=header.replace("void UMSR47_VisRevealerEnable(", &format!("{adopt}\nvoid UMSR47_VisRevealerEnable("))
                .replace("    VisRevealerEnable(h,enabled);","    if (h!=null && slot==0) { UMSR47_ExternalVision(); slot=UMSR47_Find(h); }\n    VisRevealerEnable(h,enabled);");
            capture.push("UMSR47_ExternalVision();");
            restore.push("UMSR47_ExternalVision();");
        }
        if !codec.release.is_empty() {
            if used
                .iter()
                .any(|n| n.starts_with("UMSR50_RememberRelease") || n.starts_with("umsr50Retired"))
            {
                return Ok(None);
            }
            header = format!(
                "void UMSR50_RememberRelease(revealer h);\n{}",
                hooks::release(&header)?
            );
        }
        capture.push("UMSR47_SaveVision();");
        restore.push("UMSR47_LoadVision();");
        let mut append = |text: &str| {
            header.push('\n');
            header.push_str(text);
        };
        if ctx.playable {
            append(galaxy!("VisionPlayable"));
        }
        if ctx.timed {
            append(galaxy!("VisionDuration50"));
            capture.push("UMSR50_SaveDurations();");
        }
        if ctx.table {
            append(galaxy!("VisionTable"));
            capture.push("UMSR47_SaveTableSight();");
            restore.push("UMSR47_LoadTableSight();");
        }
        let mut state = ctx.state(&entries, codec);
        if !fallbacks.is_empty() {
            header.insert_str(0, "int UMSR49_MixedRecipe(region area);\n");
            state.insert_str(
                0,
                &format!(
                    "int UMSR49_MixedRecipe(region area) {{\n{}\n    return 0;\n}}\n",
                    fallbacks.join("\n")
                ),
            );
        }
        let owners = entries
            .iter()
            .map(|(path, _, _)| declaration(path))
            .collect();
        Ok(Some(Program {
            header,
            state,
            entries,
            recipes,
            owners,
            capture,
            restore,
        }))
    }
}

pub struct Program {
    pub header: String,
    pub state: String,
    pub entries: Vec<Entry>,
    pub recipes: Recipes,
    pub owners: Vec<String>,
    pub capture: Vec<&'static str>,
    pub restore: Vec<&'static str>,
}

#[derive(Default)]
pub struct Context<'a> {
    pub namespace: &'a str,
    pub other: &'a str,
    pub table: bool,
    pub timed: bool,
    pub playable: bool,
}
impl Context<'_> {
    fn state(&self, entries: &[Entry], codec: Codec) -> String {
        let mut vars = BTreeSet::from(["n", "slot", "count"]);
        for (_, axes, _) in entries {
            vars.extend(axes.iter().map(|(v, _)| v.as_str()));
        }
        let mut locals = vars
            .iter()
            .map(|v| format!("    int {v};\n"))
            .collect::<String>();
        locals.push_str("    string key;");
        let (start, mut ready, mut check, clear) = if self.table {
            (
                "    umsr47SightReady=false;",
                "    umsr47SightReady=true;".to_string(),
                "    if (!UMSR47_CheckSightTable(total)) { return false; }".to_string(),
                "    UMSR47_ClearTableSight();",
            )
        } else {
            ("", String::new(), String::new(), "")
        };
        if self.timed {
            check.push_str("\n    if (!UMSR50_CheckDurations(total)) { DataTableSetString(true,\"UMS.Block\",\"Invalid vision deadlines\"); return false; }");
            ready.insert_str(0, "    UMSR50_LoadDurations();\n");
        }
        let template = galaxy!("VisionState").replace("    string key;", &locals);
        codec.release
            + &render(
                &template,
                &[
                    ("saveFields", &codec.capture),
                    ("loadFields", &format!("{}\n{}", codec.load, codec.readback)),
                    ("preflight", &codec.validate),
                    ("tableStart", start),
                    ("tableReady", &ready),
                    ("checkTable", &check),
                    ("clearTable", clear),
                ],
            )
    }
}
