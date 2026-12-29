//! Only closed visual operands may be replayed. Recovery validates the
//! expression tree; this pass restricts callees and associates effects
//! with a deterministic property key. A literal is never executable code.
use crate::{calls::Syntax, keys::fingerprint, Kind};
use std::collections::BTreeSet;

const CONSTRUCTORS: &[&str] = &[
    "RegionEntireMap",
    "RegionFromId",
    "ActorFromDoodad",
    "DoodadFromId",
    "PlayerGroupAll",
    "PlayerGroupSingle",
    "Color",
    "ColorWithAlpha",
    "StringExternal",
    "StringToText",
    "ActorScopeFromActor",
    "ActorScopeFromUnit",
    "UnitFromId",
];
const MESSAGES: &[&str] = &[
    "SetScale",
    "SetTintColor",
    "SetOpacity",
    "SetPosition",
    "SetRotation",
    "SetFacing",
    "SetTimeScale",
    "SetModel",
    "SetVisibility",
    "ModelSwap",
    "AnimPlay",
    "AnimSetTimeScale",
    "AnimSetTime",
    "SetHeight",
    "SetOpacityTime",
];

/// The second check must use the same Recovery worker as the map.
pub fn token(
    name: &str,
    args: &[&str],
    closed: &mut impl FnMut(&str) -> Result<bool, String>,
) -> Result<Option<String>, String> {
    let body = args.join(",");
    let tree = Syntax::parse(&body)?;
    let mut doodad = false;
    for (i, t) in tree.items.iter().enumerate() {
        if t.kind != Kind::Name {
            continue;
        }
        if tree.items.get(i + 1).is_some_and(|next| next.text == "(") {
            if !CONSTRUCTORS.contains(&t.text) {
                return Ok(None);
            }
            doodad |= t.text == "ActorFromDoodad";
        } else if !matches!(t.text, "true" | "false" | "null")
            && !t.text.starts_with("c_")
            && !t.text.starts_with("libNtve_c_")
        {
            return Ok(None);
        }
    }
    let first = |n: usize| args[..n.min(args.len())].join(",");
    let key = match name {
        "TerrainShowRegion" if args.len() == 2 => format!("terrain:{}", args[0]),
        "RegionPlayableMapSet" if args.len() == 1 => "playable".into(),
        "PlayerSetBounds" | "CameraSetBounds" if args.len() >= 2 => format!("{name}:{}", args[0]),
        "libNtve_gf_ShowHideDoodadsInRegion" if !args.is_empty() => {
            format!("visibility:{}", args[1..].join(","))
        }
        "libNtve_gf_PlayAnimationOnDoodadsInRegion"
        | "libNtve_gf_ClearAnimationOnDoodadsInRegion" => format!("anim:{}", first(3)),
        "libNtve_gf_SetAnimationTime"
        | "libNtve_gf_SetAnimationTimeScale"
        | "libNtve_gf_SetAnimationDuration"
        | "libNtve_gf_SetAnimationCompletion"
            if doodad =>
        {
            format!("{name}:{}", first(2))
        }
        "libNtve_gf_PlayAnimation" | "libNtve_gf_ClearAnimation" if doodad => {
            format!("anim:{}", first(2))
        }
        "ActorSend" | "libVCMI_gf_SendActorMessageToDoodadsInRegion" => {
            let index = usize::from(name == "ActorSend");
            if index == 1 && !doodad {
                return Ok(None);
            }
            let Some(literal) = args.get(index).and_then(|s| s.strip_prefix('"')) else {
                return Ok(None);
            };
            let verb = literal.split(|ch| !crate::word(ch)).next().unwrap();
            if !MESSAGES.contains(&verb) {
                return Ok(None);
            }
            let target = args
                .iter()
                .enumerate()
                .filter_map(|(i, arg)| (i != index).then_some(*arg))
                .collect::<Vec<_>>()
                .join(",");
            format!("{verb}:{target}")
        }
        "GameSetLighting" | "EnvironmentShow" | "FogSetDensity" | "UISetWorldVisible"
        | "UISetCursorVisible" | "CinematicFade" | "CutsceneFade" | "UISetUIVisible" => {
            let audience = args
                .iter()
                .find(|arg| arg.contains("PlayerGroup"))
                .copied()
                .unwrap_or("");
            format!("{name}:{audience}")
        }
        _ => return Ok(None),
    };
    Ok(closed(&body)?.then_some(key))
}

#[derive(Default)]
pub struct Journal {
    pub recipes: Vec<(String, String)>,
    pub actors: Vec<(String, String)>,
    pub counts: Vec<String>,
}

impl Journal {
    pub fn record(&mut self, call: String, key: &str) -> String {
        let token = fingerprint(&call);
        self.recipes.push((token.clone(), call));
        super::journal::snippet("observe", &[("prop", &fingerprint(key)), ("key", &token)])
    }

    pub fn placed(
        &mut self,
        name: &str,
        args: &[&str],
        doodads: &BTreeSet<i32>,
        pad: &str,
        closed: &mut impl FnMut(&str) -> Result<bool, String>,
    ) -> Result<Option<String>, String> {
        if args.is_empty() || doodads.is_empty() {
            return Ok(None);
        }
        let tree = Syntax::parse(args[0])?;
        let [get, open, handle, close] = tree.items.as_slice() else {
            return Ok(None);
        };
        if get.text != "ActorFromDoodad"
            || open.text != "("
            || handle.kind != Kind::Name
            || close.text != ")"
        {
            return Ok(None);
        }
        let mut output = String::new();
        let checkpoint = self.recipes.len();
        for id in doodads {
            let placed = format!("DoodadFromId({id})");
            let actor = format!("ActorFromDoodad({placed})");
            let mut values = args.to_vec();
            values[0] = &actor;
            let Some(key) = token(name, &values, closed)? else {
                self.recipes.truncate(checkpoint);
                return Ok(None);
            };
            let call = format!("{name}({});", values.join(", "));
            let lookup = handle.text;
            let record = self.record(call, &key);
            let check = super::journal::snippet(
                "placed",
                &[("lookup", lookup), ("placed", &placed), ("mark", &record)],
            );
            output.push_str(&format!("{pad}{check}\n"));
        }
        Ok(Some(output))
    }
}
