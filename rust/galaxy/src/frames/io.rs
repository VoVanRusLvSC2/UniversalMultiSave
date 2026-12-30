//! Allocate any child/UI handoffs before relaunching pending continuations.
//! Destructors run before the generation advances, in original slot order.
use super::{any_of, Input, Layout};

fn once(io: &mut String, anchor: &str, content: &str, error: &str) -> Result<(), String> {
    if io.matches(anchor).count() != 1 {
        return Err(error.to_owned());
    }
    *io = io.replacen(anchor, content, 1);
    Ok(())
}

pub(super) fn render(input: &Input, layout: &Layout<'_>, handoff: bool) -> Result<String, String> {
    let mut io = input.io.clone();
    let mut release = Vec::new();
    if input
        .workers
        .iter()
        .any(|w| w.2.contains("UMSW_CaptionFinish("))
    {
        release.push(super::caption::PARTS["release"].into());
    }
    if handoff {
        if !input.staging.is_empty() {
            let load = "                UMSW_Fields(i,k,false);";
            once(
                &mut io,
                load,
                &format!("{load}\n{}", galaxy!("StageHandoffLoad")),
                "Missing or repeated frame restoration site for staged UI",
            )?;
        }
        release.push("    UMSW_DiscardUnbound();".to_owned());
    }
    if !input.parents.is_empty() {
        let condition = any_of(input.parents.iter().map(|n| format!("uwOwner[i]=={n}")));
        let launch = "        if (uwPending[i]) { TriggerExecute(uwTrigger[i],false,false); }";
        let first = launch.replace("uwPending[i]", &format!("uwPending[i] && ({condition})"));
        let rest = launch.replace("uwPending[i]", &format!("uwPending[i] && !({condition})"));
        once(
            &mut io,
            launch,
            &format!(
                "{first}\n        i+=1;\n    }}\n    i=1;\n    while (i<=@capacity) {{\n{rest}"
            ),
            "Expected one pending worker launch site",
        )?;
    }
    if let Some(f) = layout.get("actor") {
        for j in 1..=f.width {
            release.push(
                galaxy!("WaitActors")
                    .replace("@actorOwners", &f.condition(j, "uwOwner[i]"))
                    .replace("@actorIndex", &j.to_string()),
            );
        }
    }
    if let Some(f) = layout.get("popup") {
        for j in (1..=f.width).rev() {
            release.push(
                galaxy!("WaitPopups")
                    .replace("@owners", &f.condition(j, "uwOwner[i]"))
                    .replace("@index", &j.to_string()),
            );
        }
    }
    if let Some(f) = layout.get("motion") {
        release.push(galaxy!("WaitMotionDrop48").replace("@owners", &f.condition(0, "uwOwner[i]")));
    }
    if let Some(f) = layout.get("image") {
        let mut owners = f.condition(0, "uwOwner[i]");
        let tracked = any_of(
            input
                .workers
                .iter()
                .filter(|w| {
                    w.4.iter().any(|(key, _)| key == "image")
                        && w.2.contains("UMSL47_DialogControlLastCreated(")
                })
                .map(|w| format!("uwOwner[i]=={}", w.0)),
        );
        if !tracked.is_empty() {
            owners = format!("({owners}) && (!({tracked}) || UMSL47_ImageLive(uwDataimage1[i]))");
        }
        release.push(galaxy!("WaitImages").replace("@imageOwners", &owners));
    }
    if !release.is_empty() {
        let epoch = "    uwEpoch+=1;";
        release.push(epoch.into());
        once(
            &mut io,
            epoch,
            &release.join("\n"),
            "Expected one frame generation boundary",
        )?;
    }
    Ok(io)
}
