use super::*;

// Use one traversal for linking and packed validation. A marker must still
// occur directly after the constructor or setter it observes.
struct Edits {
    packed: bool,
    changes: Vec<WorkerEdit>,
}
impl Edits {
    fn marker(&mut self, w: Words, at: usize, text: String) -> Option<usize> {
        let mut next = at;
        if self.packed {
            let code = tokens(&text).ok()?;
            if !w.get(at..)?.starts_with(&code) {
                return None;
            }
            next += code.len();
        }
        self.changes
            .push((at, at, format!("\n        {text}\n        ")));
        Some(next)
    }
    fn value(&mut self, w: Words, at: usize, old: &str, text: String) -> Option<()> {
        let expected = tokens(if self.packed { &text } else { old }).ok()?;
        let end = at + expected.len();
        if w.get(at..end)? != expected || w.get(end) != Some(&";") {
            return None;
        }
        self.changes.push((at, end, text));
        Some(())
    }
    // Spill the player subscript in place of every transient handle.
    // The helper's result temporary is assigned only after the yield.
    fn transfer(
        &mut self,
        p: &Program<'_>,
        range: std::ops::Range<usize>,
        local: &str,
        axis: &str,
        panel: &Portrait,
        role: char,
    ) -> Option<()> {
        let w = p.w;
        let begin = range.start;
        let body = w.get(range)?;
        let at = single(positions(body, &[local, "="]).filter(|&j| {
            let Some(&rhs) = body.get(j + 2) else {
                return false;
            };
            rhs.starts_with("uwDataint")
                || self.packed && (rhs.starts_with("UMSW98_Window") || rhs == "UMSW98_Cell")
        }))? + begin
            + 2;
        let end = at + w[at..].iter().position(|&s| s == ";")?;
        let cell = w[single((at..end).filter(|&j| {
            w[j].strip_prefix("uwDataint")
                .is_some_and(|id| id.parse::<usize>().is_ok())
        }))?];
        let addr = format!("{cell}[uwSlot]");
        let store = single(positions(body, &[cell, "[", "uwSlot", "]", "="]))? + begin + 5;
        if store < end {
            return None;
        }
        self.value(w, store, local, if role == 'R' { "0" } else { axis }.into())?;
        let root = format!("UMSW98_Window{}({addr})", panel.key());
        let reload = match role {
            'P' => format!("UMSW98_Cell({root},{})", panel.site()),
            'R' => addr.clone(),
            _ => root,
        };
        self.value(w, at, &addr, reload)
    }
}

fn one(w: Words, from: usize, to: usize, pat: Words) -> Option<usize> {
    single(positions(w.get(from..to)?, pat)).map(|j| from + j)
}

pub(super) fn inspect(
    p: &Program<'_>,
    panel: &mut Portrait,
    packed: bool,
) -> Option<Vec<WorkerEdit>> {
    let w = p.w;
    let mut edits = Edits {
        packed,
        changes: vec![],
    };
    let stem = tokens(panel.window.strip_suffix("[i0]")?).ok()?;
    let at = single(positions(w, &stem).filter(|&i| {
        w.get(i + 6..)
            .is_some_and(|s| s.starts_with(&["=", "DialogLastCreated", "(", ")", ";"]))
    }))?;
    let (path, axis) = source::record(w, at)?;
    if at < 2
        || path != panel.window
        || w[at - 2..at] != [")", ";"]
        || bare(w[p.pairs[at - 2].checked_sub(1)?]) != "DialogCreate"
    {
        return None;
    }
    let scope = shapes::enter(p, at)?;
    let worker = w[scope + 1];
    let id = worker.strip_prefix("UMSW_Run")?;
    if id.parse::<usize>().is_err() || packed && panel.worker != worker {
        return None;
    }
    panel.worker = worker.into();
    let b = p.pairs[scope + 2] + 1;
    let end = p.pairs[b];
    one(w, b, at, &["uwSlot", "=", "UMSW_Claim", "(", id, ")", ";"])?;
    let park = one(w, b, end, &["uwSlot", "=", "UMSW_Park", "(", id, ","])?;
    let root = panel.window.replace("[i0]", &format!("[{axis}]"));
    let mut i = edits.marker(w, at + 11, format!("UMSW98_Open({root});"))?;
    let site = panel.site();
    for kind in panel.recipe.chars().take(site) {
        let (actual, stop) = source::artwork(p, i, "DialogLastCreated")?;
        if actual != kind {
            return None;
        }
        i = edits.marker(
            w,
            stop + 1,
            format!("UMSW98_Add({root},DialogControlLastCreated(),\"{kind}\");"),
        )?;
        if bare(w[i]) == "libNtve_gf_SetDialogItemStyle" {
            i = call_end(p, i)? + 1;
        }
    }
    let player = *w.get(i)?;
    let owner = *w.get(i + 4)?;
    if !player.starts_with("uwFrame")
        || !owner.starts_with("uwFrame")
        || w[i + 1..i + 4] != ["=", axis, ";"]
        || w[i + 5] != "="
        || w.get(i + 6..i + 12)? != &w[at..at + 6]
        || *w.get(i + 12)? != ";"
    {
        return None;
    }
    let create = one(
        w,
        i + 12,
        park,
        &[owner, ",", "c_triggerControlTypePortrait", ")", ";"],
    )?
    .checked_sub(2)?;
    if bare(w[create]) != "DialogControlCreate" {
        return None;
    }
    i = source::setup(p, create + 7)?;
    let child = *w.get(i)?;
    let dialog = *w.get(i + 6)?;
    if child.strip_prefix("uwPortrait47C")? != dialog.strip_prefix("uwPortrait47D")?
        || !w[i + 1..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"])
        || !w[i + 7..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"])
    {
        return None;
    }
    let mark = edits.marker(w, i + 12, format!("UMSW98_Barrier({dialog},{child});"))?;
    let wait = [
        "PortraitWaitForLoad",
        "(",
        "PortraitGetTriggerControl",
        "(",
        child,
        ")",
        ")",
        ";",
    ];
    one(w, mark, park, &wait)?;
    let resume = one(w, park, end, &wait)?;
    let team = one(
        w,
        resume,
        end,
        &[
            "PortraitSetTeamColor",
            "(",
            "PortraitGetTriggerControl",
            "(",
            child,
            ")",
            ",",
        ],
    )?;
    let actor = ["(", "ActorFromDialogControl", "(", child, ")", ","];
    let calls = positions(&w[resume..team], &actor)
        .map(|j| j + resume)
        .collect::<Vec<_>>();
    if calls.len() != 2 {
        return None;
    }
    for (branch, j) in calls.into_iter().enumerate() {
        if !matches!(w[j - 1], "ActorSend" | "UMSV47_ActorSend")
            || w[j + 6] != panel.scale[branch]
            || w[j + 7..j + 9] != [")", ";"]
        {
            return None;
        }
        edits.marker(w, j + 9, format!("UMSW98_Scale({dialog},{});", branch + 1))?;
    }
    let tint = format!("libNtve_gf_ConvertPlayerColorToColor(PlayerGetColorIndex({player},false))");
    let finish = call_end(p, team)?;
    if w[team + 7..finish - 1] != tokens(&tint).ok()? {
        return None;
    }
    i = edits.marker(w, finish + 1, format!("UMSW98_Ready({dialog},{tint});"))?;
    if bare(w[i]) != "libNtve_gf_SetDialogItemRenderType" || w[i + 2] != child {
        return None;
    }
    i = call_end(p, i)? + 1;
    let result = w[i];
    if !result.starts_with("uwEval")
        || w[i + 1..i + 4] != ["=", child, ";"]
        || source::record(w, i + 4)? != (panel.face.clone(), axis)
        || w[i + 10..i + 13] != ["=", result, ";"]
    {
        return None;
    }
    i += 13;
    if bare(w[i]) != "DialogControlSetVisible"
        || source::record(w, i + 2)? != (panel.face.clone(), axis)
    {
        return None;
    }
    i = call_end(p, i)? + 1;
    for kind in panel.recipe.chars().skip(site + 1) {
        let (actual, stop) = source::artwork(p, i, dialog)?;
        if actual != kind {
            return None;
        }
        i = edits.marker(
            w,
            stop + 1,
            format!("UMSW98_Add({dialog},DialogControlLastCreated(),\"{kind}\");"),
        )?;
    }
    if source::record(w, i)? != (panel.label.clone(), axis)
        || !w[i + 6..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"])
    {
        return None;
    }
    edits.marker(w, i + 11, format!("UMSW98_Close({dialog});"))?;
    for (local, role) in [(owner, 'D'), (child, 'P'), (dialog, 'D'), (result, 'R')] {
        edits.transfer(p, b..end, local, axis, panel, role)?;
    }
    Some(edits.changes)
}
