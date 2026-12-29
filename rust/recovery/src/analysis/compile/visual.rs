//! Resolve last-created handles before assembling the frame. The edit order
//! is observable. A model can own an actor and a panel can consume an image
//! register that would otherwise be captured a second time.
use super::{Analysis, Failure, Scalar};
use crate::parse::input;
use serde_json::Value;
use std::collections::HashSet;
use ums_galaxy::{
    frames::{
        entry,
        models::{self, borrowed::Borrowed},
        resume::Events,
    },
    liveness::locals::Pair,
};

type Names = HashSet<String>;

fn probe(prefix: &str, body: &str) -> Scalar {
    Scalar::Text(input(format!("{prefix}{body}\n}}")))
}
fn unwrap_body(text: &str, prefix: &str) -> Result<String, Failure> {
    text.strip_prefix(prefix)
        .and_then(|code| code.strip_suffix("\n}"))
        .map(String::from)
        .ok_or_else(|| Failure::Query("Invalid Recovery worker wrapper".into()))
}

#[derive(Default)]
pub(super) struct Motion {
    pub pose: Vec<String>,
    pub inputs: Vec<Pair>,
    pub replay: Vec<String>,
}

impl Analysis<'_> {
    pub fn frame_models(
        &mut self,
        actions: &str,
        decl: &str,
        timed: &models::Timed,
    ) -> Result<(String, models::Plan), Failure> {
        let mut candidates = None;
        let mut offsets = None;
        let attachments = actions.contains("AttachModelOffset");
        if decl.contains("actor")
            && !actions.contains("uwModel47")
            && !decl.contains("uwModel47")
            && (attachments || actions.contains("libNtve_gf_ActorLastCreated"))
        {
            let args = [probe("bool Test(){\n", actions)];
            candidates = self.request("umsModels", &args)?.filter(|s| !s.is_empty());
            if candidates.is_some() && attachments && actions.contains("ActorFromActor") {
                offsets = self
                    .request("umsOffsetBindings", &args)?
                    .filter(|s| !s.is_empty());
            }
        }
        models::lower(
            actions,
            decl,
            candidates.as_deref().unwrap_or("[]"),
            offsets.as_deref().unwrap_or("[]"),
            timed,
        )
        .map_err(Failure::InvalidPlan)
    }

    pub fn frame_actors(&mut self, actions: &str, decl: &str) -> Result<Borrowed, Failure> {
        if !actions.contains("libNtve_gf_MainActorofUnit") || !decl.contains("actor") {
            return Ok(Borrowed {
                source: actions.into(),
                ..Default::default()
            });
        }
        let prefix = format!("bool Probe(){{\n{decl}\n");
        let raw = self.request("umsBorrowedActors", &[probe(&prefix, actions)])?;
        models::borrowed::lower(
            actions,
            decl,
            raw.as_deref().filter(|s| !s.is_empty()).unwrap_or("[]"),
            prefix.matches('\n').count() + 1,
        )
        .map_err(Failure::InvalidPlan)
    }

    pub fn frame_unit(
        &mut self,
        actions: &str,
        decl: &str,
        code: &str,
        shadow: &Names,
    ) -> Result<Pair, Failure> {
        const PREFIX: &str = "bool Probe(){\n";
        if actions.contains("UnitLastCreated")
            && ![actions, decl, code]
                .iter()
                .any(|s| s.contains("uwLastUnit47"))
            && !shadow.contains("Wait")
            && !shadow.contains("UnitLastCreated")
        {
            let natives = self
                .frontend
                .native_names()
                .filter(|name| !shadow.contains(*name))
                .collect::<Vec<_>>();
            let raw = self.request(
                "umsLastUnit",
                &[
                    probe(PREFIX, actions),
                    Scalar::Text(
                        serde_json::to_string(&natives)
                            .map_err(|e| Failure::Query(e.to_string()))?,
                    ),
                ],
            )?;
            if let Some(raw) = raw.filter(|s| !s.is_empty()) {
                return Ok((
                    unwrap_body(&raw, PREFIX)?,
                    format!("{decl}\nunit uwLastUnit47;\n"),
                ));
            }
        }
        Ok((actions.into(), decl.into()))
    }

    pub(super) fn frame_skip(
        &mut self,
        actions: &str,
        context: [&str; 3],
    ) -> Result<(String, Events), Failure> {
        if !actions.contains("TriggerSkippableBegin") {
            return Ok((actions.into(), vec![]));
        }
        if actions.contains("uwSkip47") || context.iter().any(|s| s.contains("uwSkip47")) {
            return Err(Failure::InvalidPlan(
                "skip scope local name collision".into(),
            ));
        }
        const PREFIX: &str = "bool SkipBody(){\n";
        let result = self
            .request(
                "umsSkipScope",
                &[
                    probe(PREFIX, actions),
                    Scalar::Text(entry::SKIP_ENTER.trim().into()),
                    Scalar::Text(entry::SKIP_LEAVE.trim().into()),
                ],
            )?
            .filter(|s| !s.is_empty())
            .ok_or_else(|| Failure::InvalidPlan("unresolved trigger skip scope".into()))?;
        Ok((
            unwrap_body(&result, PREFIX)?,
            [
                ("bool", "Active", "false"),
                ("playergroup", "Group", "null"),
                ("int", "Count", "0"),
                ("trigger", "Callback", "null"),
                ("bool", "Test", "false"),
                ("bool", "Wait", "false"),
            ]
            .into_iter()
            .map(|(ty, name, init)| (ty.into(), format!("uwSkip47{name}"), init.into()))
            .collect(),
        ))
    }

    pub(super) fn frame_motion(
        &mut self,
        actions: &mut String,
        decl: &str,
        code: &str,
    ) -> Result<Option<Motion>, Failure> {
        if ![
            "DialogCreate(",
            "CreateDialogItem",
            "UMSL47_DialogDestroy(DialogLastCreated())",
            "Wait(",
        ]
        .iter()
        .all(|s| actions.contains(s))
            || actions.contains("uwMotion48")
            || decl.contains("uwMotion48")
            || !code.contains("int UMSL47_DialogCreate(")
        {
            return Ok(None);
        }
        let text = format!("bool Test(){{\n{decl}\n{actions}\n}}");
        let Some(raw) = self
            .request("umsMotionPanel", &[Scalar::Text(text)])?
            .filter(|s| !s.is_empty())
        else {
            return Ok(None);
        };
        let decode = |e: serde_json::Error| Failure::Query(e.to_string());
        let mut row: Value = serde_json::from_str(&raw).map_err(decode)?;
        let lines: Vec<String> = serde_json::from_value(row["code"].take()).map_err(decode)?;
        *actions = lines.join("\n");
        Ok(Some(Motion {
            pose: serde_json::from_value(row["pose"].take()).map_err(decode)?,
            inputs: serde_json::from_value(row["inputs"].take()).map_err(decode)?,
            replay: serde_json::from_value(row["replay"].take()).map_err(decode)?,
        }))
    }
}
