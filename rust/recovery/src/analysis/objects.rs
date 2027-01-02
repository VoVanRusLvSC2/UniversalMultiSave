//! Object construction and reference evidence shared by script and GUI clients.
use super::{input, invalid, literal, Analysis};
use crate::{Failure, Scalar};
use serde_json::{json, Value};
use ums_galaxy::keys::binding_key;
use ums_galaxy::transfer::{live_owners::children::Publications, selections::proof, Names};

/// Reparse only a generated builder with the same cursor semantics as the
/// source. UMSX_Fade journals the write before calling the native setter.
/// The script shipped to the map must still call the journal wrapper.
fn projection_view(body: &str) -> std::borrow::Cow<'_, str> {
    use ums_galaxy::{calls::Syntax, source::ScalarText, Kind};
    if !body.contains("UMSX_Fade") {
        return body.into();
    }
    let Ok(syntax) = Syntax::parse(body) else {
        return body.into();
    };
    let view = ScalarText::new(body);
    let mut out = String::new();
    let mut start = 0;
    for w in syntax.items.windows(16) {
        if w[0].text != ";" || w[1].text != "UMSX_Fade" {
            continue;
        }
        let matches = |pos: usize, names: &[&str]| {
            w[pos..pos + names.len()]
                .iter()
                .map(|t| t.text)
                .eq(names.iter().copied())
        };
        if !matches(
            2,
            &[
                "(",
                "DialogControlLastCreated",
                "(",
                ")",
                ",",
                "PlayerGroupAll",
                "(",
                ")",
                ",",
            ],
        ) || w[11].kind != Kind::Number
            || w[11].text.parse::<f64>() != Ok(0.0)
            || w[12].text != ","
            || w[13].kind != Kind::Number
            || !w[13]
                .text
                .parse::<f64>()
                .is_ok_and(|v| (0.0..=100.0).contains(&v))
            || !matches(14, &[")", ";"])
        {
            continue;
        }
        out.push_str(view.slice(start, w[1].start));
        out.push_str("DialogControlFadeTransparency");
        start = w[1].end;
    }
    if start == 0 {
        return body.into();
    }
    out.push_str(view.slice(start, body.chars().count()));
    out.into()
}

pub enum Objects {
    BoardFamilies(Vec<String>),
    PrivateBoards,
    OwnedObjectives,
    ObjectiveMembers(Vec<String>),
    PrivateCountdown(bool),
    RegionBatches,
    MovedRegions,
    PanelStamps,
    TableSchema,
}

pub enum Clocks {
    Imported(Vec<String>),
    Ages(Vec<(String, Vec<String>)>),
}

fn table_schema(mut data: Value) -> Result<Value, Failure> {
    let Some(rows) = data.as_array_mut().filter(|v| v.len() == 2) else {
        return Err(invalid("Invalid table schema"));
    };
    for group in rows {
        // Keys are unique within each group. Sorting by the raw key preserves
        // Unicode order, unlike sorting JSON literals with escape sequences.
        let group = group
            .as_array_mut()
            .ok_or_else(|| invalid("Invalid table rows"))?;
        group.sort_by(|a, b| a[0].as_str().cmp(&b[0].as_str()));
    }
    Ok(data)
}

impl Analysis<'_> {
    /// Reparse the actual replay fragment in the project session. A trimmed
    /// builder may have a source span larger than the statements it retains.
    pub fn projected_controls(&mut self, body: &str) -> Result<Publications, Failure> {
        let body = projection_view(body);
        let source = format!("void ProjectControls(){{\n{body}\n}}");
        let raw = self.worker.tree(self.cache, self.policy, source)?;
        let mut tree = super::decode(&raw)?;
        if !tree["errors"].as_array().is_some_and(Vec::is_empty) {
            return Ok(Publications::default());
        }
        let slots = if tree["widgets"].get("projectedSlots").is_some() {
            "projectedSlots"
        } else {
            "literalSlots"
        };
        let mut rows = |key: &str| {
            let Some(v) = tree["widgets"].get_mut(key) else {
                return Ok(vec![]);
            };
            serde_json::from_value(v.take()).map_err(|e| invalid(&format!("Replay {key}: {e}")))
        };
        Ok(Publications {
            registrations: rows("registrations")?,
            cells: rows(slots)?,
        })
    }
    pub fn objects(&mut self, source: String, kind: Objects) -> Result<Value, Failure> {
        use Objects::*;
        let mut args = vec![Scalar::Null];
        let method = match &kind {
            BoardFamilies(excluded) => {
                if !["BoardCreate", "BoardDestroy", "BoardLastCreated"]
                    .iter()
                    .all(|n| source.contains(n))
                {
                    return Ok(json!([]));
                }
                let Some(arities) = self.frontend.boards(excluded) else {
                    return Ok(json!([]));
                };
                args.push(Scalar::Text(arities.into()));
                "umsBoardFamilies"
            }
            PrivateBoards => {
                if !source.contains("BoardCreate") {
                    return Ok(json!([]));
                }
                "umsPrivateBoards"
            }
            OwnedObjectives => {
                if !source.contains("ObjectiveCreate") {
                    return Ok(json!([]));
                }
                "umsOwnedObjectives"
            }
            ObjectiveMembers(external) => {
                if !source.contains("ObjectiveCreate") || !source.contains("ObjectiveLastCreated") {
                    return Ok(json!([]));
                }
                let mut external = external.clone();
                external.sort();
                args.push(Scalar::Text(literal(&json!(external))));
                "umsObjectiveMembers"
            }
            PrivateCountdown(retire) => {
                if !source.contains("TimerWindowCreate") {
                    return Ok(json!([]));
                }
                args.push(Scalar::Boolean(*retire));
                "umsPrivateCountdown"
            }
            RegionBatches => "umsRegionBatches",
            MovedRegions => "umsMovedRegions",
            PanelStamps => {
                if !source.contains("\"UMS47.Sequence.\"") {
                    return Ok(Value::Null);
                }
                "umsPanelStamps"
            }
            TableSchema => {
                if !source.contains("DataTableSet") {
                    return Ok(json!([[], []]));
                }
                "umsTableDeclarations"
            }
        };
        args[0] = Scalar::Text(input(source));
        let result = self.result(method, &args)?;
        match kind {
            TableSchema => table_schema(result),
            PanelStamps if result.is_null() => Err(invalid("Invalid panel worker syntax")),
            BoardFamilies(excluded) => {
                let ids = result
                    .as_array()
                    .ok_or_else(|| invalid("Expected board family list"))?;
                if ids.iter().any(|entry| {
                    entry.as_str().is_none_or(|name| {
                        excluded
                            .iter()
                            .any(|n| n == name.split('[').next().unwrap())
                    })
                }) {
                    return Ok(json!([]));
                }
                Ok(result)
            }
            _ => Ok(result),
        }
    }

    pub fn selected_pages(
        &mut self,
        source: String,
        rows: &proof::Fields,
        windows: &Names,
        excluded: Vec<String>,
        reserved: &Names,
        report: &[String],
    ) -> Result<Vec<proof::PageEdit>, Failure> {
        let Some(pages) = proof::Pages::new(rows, windows, reserved) else {
            return Ok(vec![]);
        };
        let (links, uses): (proof::Links, proof::Uses) = serde_json::from_value(self.origins(
            source,
            pages.dimensions(rows),
            excluded,
            true,
            true,
        )?)
        .map_err(|e| Failure::Query(e.to_string()))?;
        Ok(pages.edits(rows, windows, report, links, uses))
    }

    pub fn origins(
        &mut self,
        source: String,
        dimensions: Vec<(String, usize)>,
        mut external: Vec<String>,
        dialog: bool,
        audit: bool,
    ) -> Result<Value, Failure> {
        let mut origins = json!({});
        let mut pages = json!({});
        if !dimensions.is_empty() {
            external.sort();
            let links = self.result(
                "umsControlOrigins",
                &[
                    Scalar::Text(input(source)),
                    Scalar::Text(literal(&json!(dimensions))),
                    Scalar::Text(literal(&json!(external))),
                    Scalar::Boolean(dialog),
                    Scalar::Boolean(audit),
                ],
            )?;
            for link in links
                .as_array()
                .ok_or_else(|| invalid("Expected control origins"))?
            {
                let name = link[0]
                    .as_str()
                    .ok_or_else(|| invalid("Missing control name"))?;
                if link.get(1).is_none() || (audit && link.get(2).is_none()) {
                    return Err(invalid("Incomplete control origin"));
                }
                origins[name] = link[1].clone();
                if audit && !link[2].is_null() {
                    pages[name] = link[2].clone();
                }
            }
        }
        Ok(json!([origins, pages]))
    }

    pub fn clocks(
        &mut self,
        library: String,
        source: String,
        kind: Clocks,
    ) -> Result<Value, Failure> {
        let (method, mut names) = match kind {
            Clocks::Ages(fields) => {
                let names: Vec<_> = fields
                    .into_iter()
                    .filter_map(|(name, uses)| {
                        let mut starts = 0;
                        for op in uses {
                            match op.as_str() {
                                "TimerStart" => starts += 1,
                                "TimerGetElapsed" => (),
                                _ => return None,
                            }
                        }
                        (starts == 1).then_some(name)
                    })
                    .collect();
                if names.is_empty() {
                    return Ok(json!([]));
                }
                ("umsClockAges", names)
            }
            Clocks::Imported(names) => {
                if names.is_empty() {
                    return Ok(json!({}));
                }
                ("umsImportedClocks", names)
            }
        };
        names.sort();
        self.result(
            method,
            &[
                Scalar::Text(input(library)),
                Scalar::Text(input(source)),
                Scalar::Text(literal(&json!(names))),
            ],
        )
    }

    pub fn popup(
        &mut self,
        declarations: &str,
        actions: &str,
        image: bool,
    ) -> Result<Value, Failure> {
        let (constructor, change, method) = if image {
            (
                "libNtve_gf_CreateDialogItemImage",
                "DialogControlDestroy(",
                "umsImagePlan",
            )
        } else {
            ("DialogCreate(", "DialogSetTransparency(", "umsDialogGroup")
        };
        if !actions.contains(constructor) || !actions.contains(change) {
            return Ok(Value::Null);
        }
        let body = format!("bool Probe(){{\n{declarations}\n{actions}\n}}");
        self.result(method, &[Scalar::Text(input(body))])
    }

    pub fn parent(&mut self, source: String, parent: &str) -> Result<Value, Failure> {
        if !source.contains("UMSL47_DialogLastCreated(") {
            return Ok(Value::Null);
        }
        let key = binding_key(parent, "Dialog");
        let recipe = self.result(
            "umsImageParent",
            &[
                Scalar::Text(input(source)),
                Scalar::Text(parent.into()),
                Scalar::Text(key.clone()),
            ],
        )?;
        if recipe.is_null() {
            return Ok(Value::Null);
        }
        let claim = recipe[1]
            .as_bool()
            .ok_or_else(|| invalid("Invalid image parent claim"))?;
        Ok(json!([recipe[0], claim.then_some(key)]))
    }
}

// Guard the exact expressions seen by Recovery. The same constructor policy
// is used for individual factories and for bounded startup families.
impl Analysis<'_> {
    /// Recovery resolves shadowed native names. A failed parse cannot prove
    /// that an imported XML handle survives destruction of all controls.
    pub fn destroys_all_controls(&mut self, source: &str) -> Result<bool, Failure> {
        if !source.contains("DialogControlDestroyAll") {
            return Ok(false);
        }
        let state = self.result(
            "umsDialogRetirements",
            &[Scalar::Text(input(source.to_owned()))],
        )?;
        Ok(state["allControls"].as_bool().unwrap_or(true))
    }

    pub fn guarded_dialog(
        &mut self,
        body: String,
        identity: &str,
        release_pair: bool,
    ) -> Result<String, Failure> {
        use ums_galaxy::inventory::widget_sites::fragment::CREATORS;
        let mut names = Vec::new();
        for &name in CREATORS {
            names.push(name.to_owned());
            if ums_galaxy::observers::targets().any(|target| target == name) {
                names.push(format!("UMSX_{name}"));
            }
        }
        names.sort_unstable();
        self.request(
            "umsGuardDialogRecipe",
            &[
                Scalar::Text(input(body)),
                Scalar::Text(identity.to_owned()),
                Scalar::Text(literal(&json!(names))),
                Scalar::Boolean(release_pair),
            ],
        )?
        .ok_or_else(|| invalid(&format!("Recovery rejected dialog projection {identity}")))
    }
}
