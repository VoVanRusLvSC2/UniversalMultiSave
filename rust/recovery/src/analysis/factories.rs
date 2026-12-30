//! Actor cleanup parameters are safe to remove from global storage only
//! after every producer and the one delayed consumer have been rewritten.
use super::{input, Analysis, Failure, Scalar};
use std::collections::BTreeSet;
use ums_galaxy::{
    frames::{models::Timed, registrations::patch},
    positions::Positions,
    source::ScalarText,
    vision::anchors::include_end,
};

const CREATE: &str = "libNtve_gf_CreateModelAtPoint";
const TEMPLATE: &str = include_str!("../../../../src/ums_scenario/galaxy/WaitVisualFactory.galaxy");
type Cleanup = (String, Vec<usize>, usize);
pub type Replacement = (usize, String, Vec<String>);
pub type Factories = (Timed, Option<Replacement>);

fn rewrite(
    source: &str,
    anchor: usize,
    positions: &Positions,
    rows: Vec<Cleanup>,
) -> Result<(String, Vec<String>), Failure> {
    let view = ScalarText::new(source);
    let len = source.chars().count();
    let mut edits = vec![];
    let mut replace = |offset, token: &str, text: String| {
        let start = positions.scalar(offset);
        let end = start.saturating_add(token.chars().count());
        if end > len || token.is_empty() || view.slice(start, end) != token {
            return Err(Failure::InvalidPlan(
                "Invalid cleanup constructor range".into(),
            ));
        }
        edits.push((start, end, text));
        Ok(())
    };
    let mut retired = vec![];
    for (name, origins, read) in rows {
        if origins.is_empty() {
            continue;
        }
        for offset in origins {
            replace(offset, CREATE, "UMSW47_ModelAtPoint".into())?;
        }
        replace(read, &name, format!("UMSW47_CleanupOwner({name})"))?;
        retired.push(name);
    }
    if !retired.is_empty() {
        let at = source[..anchor].chars().count();
        edits.push((at, at, format!("\n{}\n", TEMPLATE.replace("\r\n", "\n"))));
    }
    let source = patch(source, edits).map_err(Failure::InvalidPlan)?;
    Ok((source, retired))
}

impl Analysis<'_> {
    pub fn visual_factories(
        &mut self,
        main: &str,
        delays: &BTreeSet<String>,
        files: &[String],
    ) -> Result<Factories, Failure> {
        let mut timed = Timed::new();
        // Timing queries need the whole program. Escape checks below must
        // exclude the provider itself, even for script-only maps.
        let sources = || std::iter::once(main).chain(files.iter().map(String::as_str));
        if !delays.is_empty()
            && sources().any(|s| s.contains("libNtve_gf_CreateModelWithPointFacing"))
        {
            let original = sources().collect::<Vec<_>>().join("\n");
            let args = [
                Scalar::Text(input(original)),
                Scalar::Text(serde_json::json!(delays).to_string()),
            ];
            let data = self.request("umsTimedModels", &args)?;
            let rows: Vec<(String, Vec<String>, usize)> =
                serde_json::from_str(data.as_deref().unwrap_or("[]"))
                    .map_err(|e| Failure::Query(e.to_string()))?;
            for (name, types, index) in rows {
                if types.get(index).map(String::as_str) != Some("fixed")
                    || timed.insert(name, (types, index)).is_some()
                {
                    return Err(Failure::InvalidPlan("Ambiguous timed model factory".into()));
                }
            }
        }
        let mut providers = files.iter().enumerate().filter(|(_, s)| {
            s.contains(CREATE) && s.contains("\"Destroy Immediate\"") && s.contains("TriggerCreate")
        });
        let Some((file, source)) = providers.next() else {
            return Ok((timed, None));
        };
        if providers.next().is_some()
            || files.iter().map(String::as_str).chain([main]).any(|s| {
                [
                    "UMSW47_CleanupOwner",
                    "UMSW47_ModelAtPoint",
                    "uw47LastModel",
                    "uw47LastPlacement",
                ]
                .iter()
                .any(|key| s.contains(key))
            })
        {
            return Ok((timed, None));
        }
        let Some(anchor) = include_end(source, false) else {
            return Ok((timed, None));
        };
        let script = input(source.clone());
        let positions = Positions::new(&script);
        let data = self.request("umsDelayedCleanup", &[Scalar::Text(script)])?;
        let mut rows: Vec<Cleanup> = serde_json::from_str(data.as_deref().unwrap_or("[]"))
            .map_err(|e| Failure::Query(e.to_string()))?;
        rows.retain(|(name, _, _)| {
            !main.contains(name)
                && !files
                    .iter()
                    .enumerate()
                    .any(|(i, s)| i != file && s.contains(name))
        });
        if rows.is_empty() {
            return Ok((timed, None));
        }
        let (updated, retired) = rewrite(source, anchor, &positions, rows)?;
        Ok((
            timed,
            (!retired.is_empty()).then_some((file, updated, retired)),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_and_read_must_both_match_before_retiring_storage() {
        let source = "// 🚀\ninclude \"TriggerLibs/NativeLib\"\nlibNtve_gf_CreateModelAtPoint(asset,p); actor local = pending;";
        let positions = Positions::new(source);
        let offset = |name: &str| source[..source.find(name).unwrap()].encode_utf16().count();
        let create = offset(CREATE);
        let read = offset("pending");
        let anchor = include_end(source, false).unwrap();
        for (start, end) in [(create + 1, read), (create, read + 1), (create, usize::MAX)] {
            assert!(rewrite(
                source,
                anchor,
                &positions,
                vec![("pending".into(), vec![start], end)]
            )
            .is_err());
        }
        let (updated, retired) = rewrite(
            source,
            anchor,
            &positions,
            vec![("pending".into(), vec![create], read)],
        )
        .unwrap();
        assert_eq!(retired, ["pending"]);
        assert!(updated.ends_with(
            "UMSW47_ModelAtPoint(asset,p); actor local = UMSW47_CleanupOwner(pending);"
        ));
    }
}
