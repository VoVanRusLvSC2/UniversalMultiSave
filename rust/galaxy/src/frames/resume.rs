//! Build the two entry paths around a typed continuation. Fresh invocations
//! evaluate the original event. Resumed invocations restore the frame first.
use super::{
    allocation::{Counts, Stores},
    continuation::{
        emit::{render, Worker},
        Row,
    },
    sections,
};
use crate::calls::Syntax;
use std::{collections::HashMap, sync::LazyLock};

static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FrameWorker")));
pub const MAX_WORKER_BYTES: usize = 256 * 1024;

pub type DialogGroup = (Vec<String>, String, Vec<String>, Vec<String>);
pub type Image = (Vec<String>, String, bool);
pub type Profiles = Vec<(usize, (String, String))>;
pub type Events = Vec<(String, String, String)>;

#[derive(Default)]
pub struct Replay {
    pub parent: String,
    pub screen: bool,
    pub marker: bool,
    pub profile: bool,
    pub skip: bool,
    pub flags: Vec<String>,
    pub reset: Vec<String>,
    pub group: Option<DialogGroup>,
    pub actors: Vec<String>,
    pub models: Vec<String>,
    pub motion: Option<Vec<String>>,
    pub panel: Vec<String>,
    pub image: Option<Image>,
}

#[derive(Default)]
pub struct Input {
    pub worker: Worker,
    pub rows: Vec<Row>,
    pub counts: Counts,
    pub movies: Vec<(usize, String)>,
    pub profiles: Profiles,
    pub declarations: Vec<String>,
    pub initial: Vec<String>,
    pub events: Events,
    pub actions: String,
    pub bookmark: bool,
    pub replay: Replay,
}

fn push(lines: &mut Vec<String>, stmts: &[String]) {
    lines.extend(stmts.iter().map(|s| format!("        {s}")))
}

fn ui(out: &mut Vec<String>, replay: &Replay, worker: &Worker) -> Result<(), String> {
    for name in &replay.flags {
        out.push(PARTS["flag"].replace("$flag", name))
    }
    if !replay.parent.is_empty() {
        out.push(PARTS["parent"].replace("$owner", &worker.owner.to_string()))
    }
    if replay.skip {
        out.push(format!("        {}", galaxy!("SkipResume").trim()))
    }
    push(out, &replay.reset);
    if let Some((recipe, blend, fade, dialogs)) = &replay.group {
        push(out, recipe);
        out.push(PARTS["blend"].replace("$blend", blend));
        out.push(PARTS["fade"].replace("$fade", &fade.join(" ")));
        for path in dialogs {
            let (_, slot) = worker
                .fields
                .iter()
                .rev()
                .find(|f| &f.0 == path)
                .ok_or_else(|| format!("missing dialog frame slot {path}"))?;
            out.push(PARTS["write"].replace("$slot", slot).replace("$name", path))
        }
    }
    push(out, &replay.actors);
    out.extend(replay.models.iter().cloned());
    if let Some(lines) = &replay.motion {
        push(out, lines);
        out.push(PARTS["motion"].into())
    }
    push(out, &replay.panel);
    if let Some((lines, id, _)) = &replay.image {
        push(out, lines);
        out.push(PARTS["image"].replace("$id", id));
    }
    Ok(())
}

#[derive(Default)]
struct Sites {
    count: usize,
    clocks: bool,
    ai: bool,
    block: bool,
    end_film: bool,
    movies: Vec<usize>,
    joins: Vec<usize>,
    barriers: Vec<usize>,
}

impl Sites {
    fn gather(rows: &[Row]) -> Self {
        let mut s = Self::default();
        for (pc, tag, args) in rows {
            if args.is_empty() {
                continue;
            }
            s.count += 1;
            match tag.as_str() {
                "film" => {
                    s.movies.push(*pc);
                    s.end_film |= args[0].starts_with("UMSW_EndFilm(")
                }
                "barrier" => s.barriers.push(*pc),
                "join" => s.joins.push(*pc),
                "ai" => s.ai = true,
                "audio" => s.clocks = true,
                _ => {}
            }
            s.block |= matches!(tag.as_str(), "film" | "barrier" | "audio" | "dialogue");
        }
        s
    }
    fn resume(&self, out: &mut Vec<String>, input: &Input) {
        let condition = |indices: &[usize]| {
            indices
                .iter()
                .map(|i| format!("uwPc=={i}"))
                .collect::<Vec<_>>()
                .join(" || ")
        };
        if self.ai {
            out.push(PARTS["ai"].into())
        }
        let mut keyword = "if";
        for (key, indices) in [
            ("barrier", &self.barriers),
            ("join", &self.joins),
            ("film", &self.movies),
        ] {
            if indices.is_empty() {
                continue;
            }
            out.push(
                PARTS[key]
                    .replace("$elseIf", keyword)
                    .replace("$condition", &condition(indices)),
            );
            keyword = "else if";
        }
        if !self.movies.is_empty() {
            for (step, identifier) in &input.movies {
                out.push(
                    PARTS["rebind"]
                        .replace("$pc", &step.to_string())
                        .replace("$var", identifier),
                );
            }
            out.push(PARTS["filmEnd"].into());
        }
        out.push(PARTS["sleep"].replace("$elseIf", keyword));
        for (pc, (key, player)) in &input.profiles {
            out.push(
                PARTS["bank"]
                    .replace("$pc", &pc.to_string())
                    .replace("$player", player)
                    .replace("$bank", key),
            );
        }
    }
}

fn registered(source: &str) -> Result<String, String> {
    let syntax = Syntax::parse(source)?;
    let mut output = String::new();
    let mut remaining = source.chars();
    let mut prev = 0;
    for site in syntax
        .calls("DialogControlLastCreated")
        .filter(|c| c.name == "DialogControlLastCreated")
    {
        output.extend(remaining.by_ref().take(site.start - prev));
        output.push_str("UMSL47_");
        prev = site.start
    }
    output.push_str(remaining.as_str());
    Ok(output)
}

pub fn compile(input: Input) -> Result<String, String> {
    let worker = &input.worker;
    let ui_plan = &input.replay;
    let owner = worker.owner.to_string();
    let sites = Sites::gather(&input.rows);
    let stores = Stores::new(worker.owner, &input.counts, sites.count);
    let syntax = Syntax::parse(&input.actions)?;
    let epoch = syntax.calls("TriggerExecute").any(|c| {
        c.name == "TriggerExecute"
            && syntax.items[c.after - 2].text == "true"
            && syntax.items[c.after - 3].text == ","
    });
    let real = sites.clocks || syntax.items.iter().any(|t| t.text == "c_timeReal");
    let mut out = stores.helpers.clone();
    out.push(
        PARTS["header"]
            .replace("$name", &worker.trigger)
            .replace("$owner", &owner),
    );
    for (enabled, key) in [
        (!ui_plan.parent.is_empty(), "host"),
        (ui_plan.screen, "screen"),
        (ui_plan.marker, "marker"),
        (!worker.handoffs.is_empty(), "handoff"),
        (ui_plan.profile, "profile"),
        (sites.end_film, "movie"),
        (sites.block, "generation"),
        (epoch, "epoch"),
    ] {
        if enabled {
            out.push(PARTS[key].into())
        }
    }
    out.extend(input.declarations.iter().map(|s| format!("    {s}")));
    out.push(PARTS["claim"].replace("$owner", &owner));
    for (enabled, flag) in [
        (ui_plan.screen, "uwScreenResume"),
        (ui_plan.marker, "uwMarkerResume"),
        (ui_plan.profile, "uwProfileResume"),
    ] {
        if enabled {
            out.push(PARTS["flag"].replace("$flag", flag))
        }
    }
    out.push(PARTS["step"].into());
    out.push(PARTS[if real { "clock" } else { "mission" }].into());
    for (name, slot) in &worker.fields {
        out.push(PARTS["read"].replace("$name", name).replace("$slot", slot))
    }
    ui(&mut out, ui_plan, worker)?;
    sites.resume(&mut out, &input);
    out.push(PARTS["fresh"].into());
    push(&mut out, &input.initial);
    if input.bookmark {
        let index = worker.owner.checked_sub(1).ok_or("missing film owner")?;
        out.push(PARTS["bookmark"].replace("$index", &index.to_string()))
    }
    for (_, var, expr) in &input.events {
        out.push(PARTS["event"].replace("$name", var).replace("$expr", expr));
    }
    out.push(PARTS["endFresh"].into());
    out.extend(render(&input.rows, worker, &stores, "    ".into(), false)?);
    out.push(PARTS["footer"].into());
    let mut source = ui_plan.parent.clone() + &out.join("\n");
    if matches!(ui_plan.image, Some((_, _, true))) {
        source = registered(&source)?
    }
    if source.len() > MAX_WORKER_BYTES {
        source = source
            .split('\n')
            .map(|s| {
                if s.len() - s.trim_start().len() > 8 {
                    s.trim_start()
                } else {
                    s
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_event_and_resumed_field_are_exclusive() {
        let src = compile(Input {
            worker: Worker {
                owner: 1,
                trigger: "gt_Test".into(),
                fields: vec![("p".into(), "uwDataplayer1".into())],
                ..Default::default()
            },
            rows: vec![(1, "real".into(), vec!["5".into()])],
            actions: "Wait(5,c_timeReal);".into(),
            events: vec![("int".into(), "p".into(), "EventPlayer()".into())],
            ..Default::default()
        })
        .unwrap();
        let (resume, entry) = src.split_once("    else {").unwrap();
        assert!(!resume.contains("EventPlayer()"));
        assert!(resume.contains("p=uwDataplayer1[uwSlot];"));
        assert_eq!(entry.matches("EventPlayer()").count(), 1);
    }
    #[test]
    fn registered_images_only_rewrite_calls() {
        assert_eq!(
            registered("Say(\"😀DialogControlLastCreated()\"); x=DialogControlLastCreated();")
                .unwrap(),
            "Say(\"😀DialogControlLastCreated()\"); x=UMSL47_DialogControlLastCreated();"
        );
    }
}
