//! Plan the map, includes and editor fragments together. Only executable
//! sources register dynamic sites. XML mirrors do not count as extra events.
use super::{Analysis, Failure};
use ums_galaxy::{
    frames::{
        dynamic::{self, Observer},
        registrations::Names,
    },
    source::ScalarText,
};

pub type Updates = Vec<(usize, String)>;
pub type Plan = (String, String, Updates, Updates, Vec<String>);

impl Analysis<'_> {
    pub fn dynamic_plan(
        &mut self,
        code: &str,
        files: &[(String, String)],
        snippets: &[String],
        unstable: Names,
    ) -> Result<Option<Plan>, Failure> {
        let start = dynamic::scope(code).map_err(Failure::InvalidPlan)?;
        let (prefix, body) = code.split_at(ScalarText::new(code).slice(0, start).len());
        let sources = std::iter::once(("MapScript.galaxy", body)).chain(
            files
                .iter()
                .map(|(path, text)| (path.as_str(), text.as_str())),
        );
        let mut observer = Observer {
            unstable,
            shadowed: Names::new(),
        };
        let mut candidates = vec![];
        // A definition in a later include can shadow the native in an earlier file.
        for (i, (path, text)) in sources.enumerate() {
            let (calls, definitions) = self.trigger_sites(text)?;
            observer.shadowed.extend(definitions);
            if !calls.is_empty() {
                candidates.push((i, path, text, calls))
            }
        }
        let mut changes = vec![];
        let mut report = vec![];
        let mut export = None;
        for (i, path, text, calls) in candidates {
            let (replacement, lines) = observer
                .rewrite(text, calls, Names::new())
                .map_err(Failure::InvalidPlan)?;
            let offset = if i == 0 {
                prefix.matches('\n').count()
            } else {
                0
            };
            for line in lines {
                report.push(format!(
                    "Blocked\t0\tDynamic callback while active at {path}:{}",
                    line + offset
                ));
            }
            if i == 0 {
                export = Some(replacement)
            } else if replacement != text {
                changes.push((i - 1, replacement))
            }
        }
        if report.is_empty() {
            return Ok(None);
        }
        let source = format!("{prefix}{}", export.as_deref().unwrap_or(body));
        let (updated, definition) = dynamic::install(&source).map_err(Failure::InvalidPlan)?;
        let mut xml = vec![];
        for (i, text) in snippets.iter().enumerate() {
            let (calls, local) = self.trigger_sites(text)?;
            if calls.is_empty() {
                continue;
            }
            let (replacement, _) = observer
                .rewrite(text, calls, local.into_iter().collect())
                .map_err(Failure::InvalidPlan)?;
            if replacement != *text {
                xml.push((i, replacement))
            }
        }
        Ok(Some((updated, definition, changes, xml, report)))
    }
}
