//! Resolve the creator of each implicit register while the original entry
//! statements and their AST offsets are still available.
use super::{Analysis, Failure, Names, Scalar, Source};
use crate::{
    analysis::triggers::Startup,
    parse::{decode, input},
    query::Session,
};
use ums_galaxy::{
    frames::preface::{Parent, Screen},
    markers::edits,
};

pub type ScreenPlan = (String, String, String);
pub type ScreenEdit = (String, bool, Option<ScreenPlan>);

fn malformed() -> Failure {
    Failure::Query("Malformed Recovery preamble".into())
}

impl Analysis<'_> {
    pub fn delayed_marker(
        &mut self,
        actions: &str,
        markers: &Names,
        timed: &Names,
    ) -> Result<(String, bool), Failure> {
        if markers.is_empty()
            || !actions.contains("PingSetPosition")
            || !actions.contains("PingLastCreated")
            || actions.contains("uwMarkerResume")
        {
            return Ok((actions.into(), false));
        }
        let prefix = "void MarkerBody(){\n";
        let text = input(format!("{prefix}{actions}\n}}"));
        let mut names: Vec<_> = markers.iter().collect();
        names.sort();
        let data = serde_json::to_string(&names).map_err(|_| malformed())?;
        let raw = self.request(
            "umsDelayedMarker",
            &[Scalar::Text(text.clone()), Scalar::Text(data)],
        )?;
        if let Some(raw) = raw.filter(|s| !s.is_empty()) {
            let (name, a, b, c, d, e): (String, usize, usize, usize, usize, usize) =
                serde_json::from_str(&raw).map_err(|_| malformed())?;
            if let Some(updated) = edits::resume(
                actions,
                &text,
                prefix.len(),
                &name,
                [a, b, c, d, e],
                timed.contains(&name),
            ) {
                return Ok((updated, true));
            }
        }
        Ok((actions.into(), false))
    }

    pub fn parked_parent(
        &self,
        actions: &str,
        source: &str,
        worker: u32,
    ) -> Result<(String, String), Failure> {
        if source.is_empty()
            || ["uwHost50", "UMSW50_Parent", "DialogDestroyAll("]
                .iter()
                .any(|s| source.contains(s))
            || !["Wait(", "DialogLastCreated(", "PlayerGroupNextPlayer("]
                .iter()
                .all(|s| actions.contains(s))
        {
            return Ok((actions.into(), String::new()));
        }
        const ALLOWED: &str = "DialogCreate Wait DialogLastCreated DialogControlLastCreated
            DialogSetImageVisible DialogSetFullscreen PlayerGroupActive PlayerGroupNextPlayer
            PlayerGroupAll PlayerGroupSingle DialogControlSetVisible DialogControlSetEnabled
            DialogControlSetSize DialogControlSetPosition libNtve_gf_CreateDialogItemImage
            libNtve_gf_CreateDialogItemButton libNtve_gf_CreateDialogItemLabel
            libNtve_gf_CreateDialogItemCheckBox DialogControlCreate StringExternal
            StringToText Color ColorWithAlpha";
        let prefix = "void Body(){\n";
        let text = input(format!("{prefix}{actions}\n}}"));
        let api = ALLOWED
            .split_whitespace()
            .filter_map(|s| Some((s, self.frontend.arity(s)?)))
            .collect::<Vec<_>>();
        let mut parser = Session::new(
            self.frontend
                .bundle("parked_parent")
                .map_err(Failure::Query)?,
            true,
        );
        let args = [
            Scalar::Text(text.clone()),
            Scalar::Text(input(source.into())),
            Scalar::Text(serde_json::to_string(&api).map_err(|_| malformed())?),
        ];
        let raw = super::super::optional(parser.query(
            self.cache,
            self.policy,
            "umsParkedParent",
            &args,
        )?)?;
        let Some(raw) = raw.filter(|s| !s.is_empty()) else {
            return Ok((actions.into(), String::new()));
        };
        let mut row = decode(&raw)?;
        let parent = Parent {
            owner: row["owner"].as_str().ok_or_else(malformed)?.into(),
            size: serde_json::from_value(row["size"].take()).map_err(|_| malformed())?,
            spans: serde_json::from_value(row["spans"].take()).map_err(|_| malformed())?,
            pause: serde_json::from_value(row["pause"].take()).map_err(|_| malformed())?,
        };
        parent
            .pin(actions, &text, prefix.len(), worker)
            .map_err(Failure::InvalidPlan)
    }

    pub fn screen_button(
        &mut self,
        actions: &str,
        source: &Source,
        independent: bool,
    ) -> Result<ScreenEdit, Failure> {
        const DISPLAY: &str = "libNtve_gf_DisplayScreenButton";
        const BORDER: &str = "libNtve_gf_SetScreenButtonBorderImage";
        let code = &source.code;
        let unchanged = || Ok((actions.into(), false, None));
        if !actions.contains(DISPLAY)
            || !actions.contains("DialogControlLastCreated")
            || code.contains("uwScreenResume")
        {
            return unchanged();
        }
        let prefix = "void Body(){\n";
        let text = input(format!("{prefix}{actions}\n}}"));
        let raw = self.request("umsScreenWait", &[Scalar::Text(text.clone())])?;
        let Some(raw) = raw.filter(|s| !s.is_empty()) else {
            return unchanged();
        };
        let mut r = decode(&raw)?;
        let constants: Vec<String> =
            serde_json::from_value(r[2].take()).map_err(|_| malformed())?;
        let pos = |n: usize| {
            r[n].as_u64()
                .and_then(|v| usize::try_from(v).ok())
                .ok_or_else(malformed)
        };
        let arg = |n: usize| r[n].as_str().ok_or_else(malformed);
        let (slot, cb) = (arg(0)?, arg(1)?);
        let plan = Screen {
            slot,
            create: arg(6)?,
            initial: arg(7)?,
            fade: arg(8)?,
            original: arg(9)?,
            offsets: [pos(3)?, pos(4)?, pos(5)?, pos(10)?, pos(11)?],
        };
        let facts = source.facts(self)?;
        let scope = &facts.scope;
        let calls = |name: &str| facts.calls.get(name).copied().unwrap_or_default();
        if scope.invalid
            || !facts.callbacks.contains(cb)
            || constants
                .iter()
                .any(|n| !scope.constants.contains(n) || scope.globals.contains_key(n))
            || [
                DISPLAY,
                "StringExternal",
                "DialogControlLastCreated",
                "PlayerGroupAll",
                "DialogControlFadeTransparency",
                "libNtve_gf_ScreenButton",
                BORDER,
                "libNtve_gf_ScreenButtonDialog",
                "libNtve_gf_HideScreenButton",
            ]
            .iter()
            .any(|s| scope.functions.contains(*s))
            || calls(DISPLAY) != 1
            || calls("DialogDestroyAll") > 0
        {
            return unchanged();
        }
        let publish = independent
            && calls(BORDER) <= 1
            && calls(BORDER) + 1 == constants.len()
            && ![
                "uwScreenPublished50",
                "UMSW_Screen50",
                "libNtve_gv_screenButton",
            ]
            .iter()
            .any(|s| code.contains(s))
            && ![
                "libNtve_gf_ScreenButtonDialog",
                "DialogControlDestroyAll",
                "libNtve_gf_HideScreenButton",
                "libNtve_gf_FlashScreenButton",
                "libNtve_gf_StopFlashingScreenButton",
            ]
            .iter()
            .any(|n| calls(n) > 0)
            && self.worker.analyze(
                self.cache,
                self.policy,
                "umsScreenAccess",
                &[Scalar::Text(input(code.clone())), Scalar::Text(slot.into())],
            )? == Scalar::Boolean(true)
            && self.startup(
                code.clone(),
                Startup {
                    screens: vec![cb.into()],
                    ..Default::default()
                },
            )?["triggers"]
                .get(cb)
                .is_some();
        let Some(result) = plan.bind(actions, &text, prefix.len(), publish) else {
            return unchanged();
        };
        Ok((
            result,
            true,
            publish.then(|| (slot.into(), cb.into(), plan.create.into())),
        ))
    }

    pub fn wait_overlay(
        &mut self,
        actions: &str,
        decl: &str,
        owner: u32,
        code: &str,
        initial: &str,
    ) -> Result<(String, String, Option<String>), Failure> {
        let ordinary = || Ok((actions.into(), decl.into(), None));
        if !["DialogLastCreated", "CreateDialogItemImage", "Wait("]
            .iter()
            .all(|s| actions.contains(s))
            || ![
                "int UMSL47_RegisterDialog(",
                "bool UMSL47_ImageLive(",
                "void UMSL47_DialogDestroy(",
            ]
            .iter()
            .all(|s| code.contains(s))
            || actions.contains("uwOverlay48")
            || actions.contains("UMSW48_NewOverlay")
        {
            return ordinary();
        }
        let raw = self.request(
            "umsWaitOverlay",
            &[
                Scalar::Text(format!("bool Test(){{\n{decl}\n")),
                Scalar::Text(actions.into()),
                Scalar::Text(initial.into()),
            ],
        )?;
        let Some(raw) = raw.filter(|s| !s.is_empty()) else {
            return ordinary();
        };
        // Preserve the original declaration order for UMS12 schema fingerprints.
        let row = decode(&raw)?;
        let edited = row[0].as_str().ok_or_else(malformed)?.replacen(
            "UMSW48_NewOverlay(@owner)",
            &format!("UMSW48_NewOverlay({owner})"),
            1,
        );
        Ok((edited, format!("{decl}\n    int uwOverlay48;\n"), Some(raw)))
    }
}
