//! Project visual waits through the same cached Recovery worker as ordinary
//! events. Only the original statements may be pinned or used for replay.
use super::{input, Analysis, Failure, Scalar};
use ums_galaxy::frames::visual::{
    self,
    sequence::{Edits, Sequence},
};

type Pair = (String, String);

fn script(actions: &str) -> Scalar {
    Scalar::Text(input(format!("bool Test(){{\n{actions}\n}}")))
}

impl Analysis<'_> {
    pub fn scrolling(&self, actions: &str, decl: &str) -> Result<Pair, Failure> {
        if ![
            "Wait",
            "DialogControlSetPosition",
            "DialogControlLastCreated",
        ]
        .iter()
        .all(|s| actions.contains(s))
        {
            return Ok((actions.into(), decl.into()));
        }
        visual::scroll(actions, decl, self.scroll_targets(actions)?).map_err(Failure::InvalidPlan)
    }

    pub fn portraits(&mut self, actions: &str, decl: &str) -> Result<Pair, Failure> {
        if !actions.contains("PortraitWaitForLoad") || !actions.contains("DialogControlLastCreated")
        {
            return Ok((actions.into(), decl.into()));
        }
        if actions.contains("uwPortrait47") || decl.contains("uwPortrait47") {
            return Err(Failure::InvalidPlan("reserved portrait frame name".into()));
        }
        // This query returns the edited source, so keep authored trivia intact.
        let wrapper = format!("bool Test(){{\n{actions}\n}}");
        let Some(raw) = self.request("umsPortraitBindings", &[Scalar::Text(wrapper)])? else {
            return Ok((actions.into(), decl.into()));
        };
        let (source, names): (String, Vec<String>) =
            serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))?;
        visual::portrait(&source, &names, decl).map_err(Failure::InvalidPlan)
    }

    pub fn transient_panel(
        &mut self,
        actions: &str,
        body: &str,
    ) -> Result<(String, Vec<String>), Failure> {
        if body.contains("uwPanel47")
            || ![
                "UMSL47_DialogLastCreated()",
                "DialogControlLastCreated()",
                "libNtve_gf_CreateDialogItemImage",
            ]
            .iter()
            .all(|s| actions.contains(s))
        {
            return Ok((actions.into(), vec![]));
        }
        let Some(raw) = self.request("umsTransientPanel", &[script(actions)])? else {
            return Ok((actions.into(), vec![]));
        };
        let plan = serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))?;
        visual::transient(actions, plan).map_err(Failure::InvalidPlan)
    }

    pub fn panel(
        &mut self,
        actions: &str,
        groups: &[String],
        tree: &[Option<String>],
        data: &[Pair],
        body: &str,
    ) -> Result<Option<(Sequence, Edits)>, Failure> {
        if !visual::sequence_candidate(actions) {
            return Ok(None);
        }
        let group = serde_json::to_string(groups).map_err(|e| Failure::Query(e.to_string()))?;
        let row = self.result("umsPanelSequence", &[script(actions), Scalar::Text(group)])?;
        if row.is_null() {
            return Ok(None);
        }
        let sequence = Sequence::parse(row).map_err(Failure::InvalidPlan)?;
        sequence
            .bind(tree, data, body)
            .map(Some)
            .map_err(Failure::InvalidPlan)
    }
}
