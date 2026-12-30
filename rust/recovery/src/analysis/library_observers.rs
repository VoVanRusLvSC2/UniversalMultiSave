//! Use one project parser for all included scripts in a pass. Functions
//! declared by the map shadow native observer names even in GUI snippets.
use super::{Analysis, Failure, Session};
use std::collections::HashSet;
use ums_galaxy::{
    effects::{Effects, Function},
    frames::registrations::patch,
    observers,
    source::ScalarText,
};

pub type Sources = Vec<(String, String)>;
pub type LibraryChanges = (String, Vec<(usize, String)>);

impl Analysis<'_> {
    /// Reuse the frontend and cache policy without replacing the worker VM.
    pub fn in_project<T>(
        &self,
        run: impl FnOnce(&mut Analysis<'_>) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let mut session = self.project_session()?;
        run(&mut Analysis {
            frontend: self.frontend,
            worker: &mut session,
            cache: self.cache,
            policy: self.policy,
        })
    }

    /// Syntax queries need the project bundle even when a caller holds
    /// the semantic analysis worker. Reuse its cache and offset policy.
    pub fn project_tree(&self, source: &str) -> Result<serde_json::Value, Failure> {
        let raw = self
            .project_session()?
            .tree(self.cache, self.policy, source.into())?;
        crate::parse::decode(&raw)
    }

    pub(super) fn project_session(&self) -> Result<Session, Failure> {
        Ok(Session::new(
            self.frontend.bundle("project").map_err(Failure::Query)?,
            false,
        ))
    }

    fn functions_for(
        &self,
        project: &mut Session,
        effects: &Effects,
        source: &str,
    ) -> Result<Vec<Function>, Failure> {
        if !source.contains('{') {
            return Ok(vec![]);
        }
        let tree = project.syntax(self.cache, self.policy, source)?;
        effects
            .functions(source, tree)
            .map_err(Failure::InvalidPlan)
    }

    /// Includes dependency-specific waits supplied by the active project.
    pub fn initializer_suspends(&self, effects: &Effects, source: &str) -> Result<bool, Failure> {
        Ok(self
            .suspending_sources(effects, [source])?
            .contains("InitMap"))
    }

    pub fn suspending_sources<'s>(
        &self,
        effects: &Effects,
        sources: impl IntoIterator<Item = &'s str>,
    ) -> Result<HashSet<String>, Failure> {
        let mut project = self.project_session()?;
        let mut definitions = vec![];
        for source in sources {
            definitions.extend(
                self.functions_for(&mut project, effects, source)?
                    .into_iter()
                    .map(|f| {
                        (
                            f.name,
                            f.calls.into_iter().map(|(name, _)| name).collect(),
                            !f.waits.is_empty(),
                        )
                    }),
            );
        }
        Ok(ums_galaxy::effects::suspending(&definitions))
    }

    pub fn observer_report(&self, effects: &Effects, source: &str) -> Result<String, Failure> {
        let mut project = self.project_session()?;
        let bodies = self
            .functions_for(&mut project, effects, source)?
            .into_iter()
            .map(|f| (f.name, f.calls))
            .collect::<Vec<_>>();
        Ok(observers::report(&bodies))
    }

    pub fn observer_audit(
        &self,
        effects: &Effects,
        sources: Sources,
        generated: &[(String, String)],
        libraries: &HashSet<String>,
    ) -> Result<String, Failure> {
        let mut project = self.project_session()?;
        let mut input = vec![];
        let mut output = vec![];
        for (path, source) in sources {
            for f in self.functions_for(&mut project, effects, &source)? {
                input.push((path.clone(), f.name, f.calls, f.waits));
            }
        }
        let mut internal = String::new();
        for (path, source) in generated {
            if observers::has_targets(source) {
                let functions = self.functions_for(&mut project, effects, source)?;
                let reset = "UMSF49_RestoreTransparent";
                let unique = path == "MapScript.galaxy"
                    && !input.iter().any(|(_, name, _, _)| name == reset)
                    && functions.iter().filter(|f| f.name == reset).count() == 1;
                for mut f in functions {
                    // The reset deliberately bypasses fade tracking. Intercepting
                    // this one call would erase the saved transition. Require the
                    // entire generated AST span, never a helper name alone.
                    if unique && f.name == reset {
                        let text = ScalarText::new(source);
                        let span = text.slice(f.start, f.body.1 + 1);
                        if canonical_reset(span) {
                            f.calls.retain(|(name,line)|{
                                if name!="DialogControlFadeTransparency"{return true;}
                                internal.push_str(&format!("InternalRestore\t{path}:{line}\t{reset} -> {name}\tVerified inherited opacity reset\n"));
                                false
                            });
                        }
                    }
                    output.push((path.clone(), f.name, f.calls));
                }
            }
        }
        Ok(observers::audit(&input, &output, libraries) + &internal)
    }

    pub fn route_libraries(
        &mut self,
        effects: &Effects,
        source: &str,
        ids: Vec<String>,
        custom: Vec<String>,
        snippets: Vec<String>,
    ) -> Result<LibraryChanges, Failure> {
        let mut project = self.project_session()?;
        let prefixes = ids
            .into_iter()
            .filter(|id| !id.is_empty() && id != observers::API)
            .map(|id| format!("lib{id}_"))
            .collect::<Vec<_>>();
        let mut owned = HashSet::from(["InitGlobals".to_owned()]);
        for script in custom {
            match self.functions_for(&mut project, effects, &script) {
                Ok(rows) => owned.extend(rows.into_iter().map(|f| f.name)),
                // Incomplete Custom Script fragments are audited after assembly.
                Err(Failure::InvalidPlan(_)) => continue,
                Err(err) => return Err(err),
            }
        }
        let functions = self.functions_for(&mut project, effects, source)?;
        let mut wanted: HashSet<_> = observers::targets().map(String::from).collect();
        for f in &functions {
            wanted.remove(&f.name);
        }
        let mut decorate = |text: &str| -> Result<Option<String>, Failure> {
            let sites = self.observer_sites(text, &wanted)?;
            if sites.is_empty() {
                return Ok(None);
            }
            observers::route(text, &sites)
                .map(Some)
                .map_err(Failure::InvalidPlan)
        };
        let mut changed = vec![];
        for (index, text) in snippets.iter().enumerate() {
            if let Some(after) = decorate(text)? {
                changed.push((index, after));
            }
        }
        let view = ScalarText::new(source);
        let mut edits = vec![];
        let own_prefix = format!("lib{}_", observers::API);
        for f in functions {
            if f.name.starts_with("UMSX_") || f.name.starts_with(&own_prefix) {
                continue;
            }
            if owned.contains(&f.name) || prefixes.iter().any(|p| f.name.starts_with(p)) {
                let (start, end) = f.body;
                if let Some(text) = decorate(view.slice(start, end))? {
                    edits.push((start, end, text));
                }
            }
        }
        Ok((patch(source, edits).map_err(Failure::InvalidPlan)?, changed))
    }
}

fn canonical_reset(span: &str) -> bool {
    let expected = ums_galaxy::presentation::transparent_reset();
    let Some(start) = expected.find("void UMSF49_RestoreTransparent(") else {
        return false;
    };
    span.replace("\r\n", "\n") == expected[start..].replace("\r\n", "\n")
}

#[test]
fn only_the_generated_opacity_reset_keeps_its_raw_call() {
    let source = ums_galaxy::presentation::transparent_reset();
    let span = &source[source.find("void UMSF49_RestoreTransparent(").unwrap()..];
    assert!(canonical_reset(span));
    assert!(!canonical_reset(&span.replace("100.0", "42.0")));
    assert!(!canonical_reset(
        &span.replace("seat+=1;", "TimerStart(t,1.0,false,0); seat+=1;")
    ));
}
