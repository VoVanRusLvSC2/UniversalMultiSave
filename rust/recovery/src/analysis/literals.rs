//! A literal is meaningful only in the translation unit that declared it.
//! Resolve function ordinals here, before unrelated includes are joined.
use super::{decode, invalid, Analysis, Failure};
use crate::projection::{name, rows};

impl Analysis<'_> {
    pub fn identity_literals(
        &self,
        sources: &[String],
    ) -> Result<Vec<(String, String, String)>, Failure> {
        let mut result = Vec::new();
        let mut parser = self.project_session()?;
        for source in sources {
            if !source.contains("BankLoad") && !source.contains("DoodadFromId") {
                continue;
            }
            let raw = parser.tree(self.cache, self.policy, source.clone())?;
            let tree = decode(&raw)?;
            if !rows(&tree, "errors")?.is_empty() {
                continue;
            }
            let functions = rows(&tree, "functions")?;
            for row in rows(&tree, "identityLiterals")? {
                let owner = row[0]
                    .as_i64()
                    .ok_or_else(|| invalid("Invalid literal owner"))?;
                let caller = if owner == -1 {
                    String::new()
                } else {
                    let function = usize::try_from(owner)
                        .ok()
                        .and_then(|i| functions.get(i))
                        .ok_or_else(|| invalid("Unknown literal owner"))?;
                    name(&function[2])?
                };
                result.push((caller, name(&row[1])?, name(&row[2])?));
            }
        }
        Ok(result)
    }
}
