//! Private dialog lifetime tracking for the standalone handler compiler.
//! Only rewrite a single include that owns every destructive call. The
//! worker pass still has to prove each parent constructor independently.
use super::{name, number, rows, Analysis, Failure, Value};
use ums_galaxy::inventory::widget_sites::{rewrite::Rewrite, Assignments, Sites, Syntax};

const DESTROY: [&str; 4] = [
    "DialogDestroy",
    "DialogControlDestroy",
    "DialogControlDestroyAll",
    "DialogDestroyAll",
];

fn owned(tree: &Value) -> Result<Option<(Syntax, Sites)>, Failure> {
    if !rows(tree, "errors")?.is_empty() {
        return Ok(None);
    }
    for f in rows(tree, "functions")? {
        let symbol = name(&f[2])?;
        if DESTROY.contains(&symbol.as_str())
            || matches!(symbol.as_str(), "DialogLastCreated" | "DialogCreate")
        {
            return Ok(None);
        }
    }
    let mut calls = Sites::new();
    let mut syntax = Syntax::default();
    for call in rows(tree, "calls")? {
        let Some(symbol) = call[3].as_str() else {
            return Ok(None);
        };
        if DESTROY.contains(&symbol) {
            if symbol == "DialogDestroyAll" {
                return Ok(None);
            }
            calls.insert(number(&call[0])?, symbol.into());
        } else if symbol == "DialogLastCreated" && call[4] == 0 {
            let at = number(&call[0])?;
            syntax.getters.insert(at, symbol.into());
            syntax.ends.insert(at, number(&call[1])?);
        }
    }
    if !calls.is_empty() {
        let facts = &tree["widgets"];
        if facts["opaqueRetirement"] != false {
            return Ok(None);
        }
        syntax.invalid = rows(facts, "invalidWrites")?
            .iter()
            .map(name)
            .collect::<Result<_, _>>()?;
        for site in rows(facts, "registrations")? {
            if site[1] == "Dialog" {
                syntax
                    .registrations
                    .push((name(&site[0])?, "Dialog".into(), number(&site[2])?));
            }
        }
        for item in rows(facts, "directWidgets")? {
            syntax.invalid.insert(name(&item[0])?);
        }
    }
    Ok(Some((syntax, calls)))
}

impl Analysis<'_> {
    pub fn private_dialogs(
        &mut self,
        sources: &[String],
        paths: &[String],
    ) -> Result<Option<(usize, String)>, Failure> {
        if sources.len() != paths.len() + 1 {
            return Err(Failure::InvalidPlan("Mismatched UI source list".into()));
        }
        if sources.iter().any(|s| s.contains("UMSL47_"))
            || !sources.iter().skip(1).any(|s| s.contains("DialogDestroy"))
        {
            return Ok(None);
        }
        let mut selected = None;
        for (i, s) in sources.iter().enumerate() {
            if !s.contains("Dialog") {
                continue;
            }
            let raw = self.worker.tree(self.cache, self.policy, s.clone())?;
            let Some((syntax, calls)) = owned(&crate::parse::decode(&raw)?)? else {
                return Ok(None);
            };
            if !calls.is_empty() {
                if i == 0 || selected.is_some() {
                    return Ok(None);
                }
                selected = Some((i, syntax, calls));
            }
        }
        let Some((i, syntax, calls)) = selected else {
            return Ok(None);
        };
        let mut sites = Sites::new();
        let mut fields = std::collections::HashSet::new();
        for (field, _, at) in &syntax.registrations {
            if field.contains(['[', '?', '.'])
                || syntax.invalid.contains(field)
                || sources
                    .iter()
                    .enumerate()
                    .any(|(j, s)| j != i && s.contains(field))
            {
                continue;
            }
            if let Some(getter) = syntax.getters.get(at) {
                sites.insert(*at, getter.clone());
                fields.insert(field.clone());
            }
        }
        if sites.is_empty() {
            return Ok(None);
        }
        let claims = syntax
            .stamps(&fields, &Default::default())
            .map_err(Failure::InvalidPlan)?;
        let plan = Rewrite {
            calls,
            assignments: Assignments {
                sites,
                claims,
                ..Default::default()
            },
            ..Default::default()
        };
        let (body, _) = plan
            .render(&syntax, &sources[i], &paths[i - 1])
            .map_err(Failure::InvalidPlan)?;
        Ok(Some((i, body)))
    }
}
