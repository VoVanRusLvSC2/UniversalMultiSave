//! Emit the guarded branch tree iteratively. A subtree's program counters
//! form a contiguous interval, even when UI rewrites insert extra statements.
use super::Row;
use crate::{
    calls::Syntax,
    frames::{
        allocation::{Active, Stores},
        cursor, sections,
    },
    liveness::{locals::Pair, Live},
};
use std::{collections::HashMap, sync::LazyLock};

static PARTS: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| sections(galaxy!("FrameContinuation")));

pub type Handoffs = HashMap<usize, (bool, Option<String>)>;
#[derive(Default)]
pub struct Worker {
    pub owner: u32,
    pub trigger: String,
    pub fields: Vec<Pair>,
    pub active: Active,
    pub live: Live,
    pub handoffs: Handoffs,
    pub claims: Vec<(usize, String)>,
}

struct Writer<'a> {
    worker: &'a Worker,
    stores: &'a Stores,
    out: Vec<String>,
    indent: String,
    positions: Vec<usize>,
}
impl Writer<'_> {
    fn line(&mut self, line: &str) {
        self.out.push(format!("{}{line}", self.indent))
    }
    fn block(&mut self, src: &str) {
        for line in src.lines() {
            self.line(line)
        }
    }
    fn range(&self, start: usize, end: usize) -> String {
        let first = self.positions[start] + 1;
        let last = self.positions[end];
        if first > last {
            return "false".into();
        }
        PARTS["range"]
            .replace("$first", &first.to_string())
            .replace("$last", &last.to_string())
    }
    fn save(&mut self, pc: usize) -> Result<(), String> {
        let fields = if self.worker.active.is_empty() {
            &self.worker.fields
        } else {
            self.worker
                .active
                .get(&pc)
                .ok_or("missing suspension storage")?
        };
        let values = fields
            .iter()
            .map(|(name, slot)| {
                let kind = slot.trim_end_matches(|c: char| c.is_ascii_digit());
                let root = name.split('[').next().unwrap();
                let dead = matches!(kind, "uwDataunit" | "uwDataactor")
                    && self
                        .worker
                        .live
                        .get(&pc)
                        .is_some_and(|s| !s.contains(name) && !s.contains(root));
                (
                    slot.clone(),
                    if dead {
                        "null".to_owned()
                    } else {
                        name.clone()
                    },
                )
            })
            .collect();
        for write in self.stores.writes(values)? {
            self.line(&format!("        {write}"))
        }
        Ok(())
    }
    fn park(&mut self, pc: usize, tag: &str, args: &[String], in_loop: bool) -> Result<(), String> {
        let worker = self.worker;
        let number = pc.to_string();
        let owner = worker.owner.to_string();
        let handoff = worker.handoffs.get(&pc);
        let value = args.first().ok_or("missing suspension argument")?;
        let movie = if tag == "film" {
            value
                .strip_prefix("UMSW_EndFilm(")
                .and_then(|s| s.strip_suffix(");"))
        } else {
            None
        };
        if let Some((_, ctor)) = handoff {
            let resume = galaxy!("ResumeHandoff")
                .replace("@pc", &number)
                .replace("@owner", &owner);
            let block = match ctor {
                Some(ctor) => resume.replace("@create", ctor),
                None => resume.replace("@create;", PARTS["staged"]),
            };
            self.block(&block)
        } else if tag == "barrier" {
            self.block(
                &PARTS["barrier"]
                    .replace("$pc", &number)
                    .replace("$replay", args.get(1).ok_or("missing barrier replay")?),
            )
        } else {
            self.line(&PARTS["resume"].replace("$pc", &number))
        }
        self.line(PARTS["begin"]);
        match tag {
            "audio" => {
                let offset = args.get(1).ok_or("missing audio offset")?;
                let start = args.get(2).map(|s| format!("-{s}")).unwrap_or_default();
                self.block(
                    &PARTS["audio"]
                        .replace("$start", &start)
                        .replace("$offset", offset)
                        .replace("$link", value),
                );
            }
            "game" | "ai" | "real" => self.line(&PARTS["delay"].replace("$duration", value)),
            "dialogue" | "film" | "barrier" | "join" => {
                self.line(&PARTS["delay"].replace("$duration", "0.0"))
            }
            _ => return Err(format!("unknown suspension {tag}")),
        }
        if let Some(expr) = movie {
            self.line(&PARTS["movie"].replace("$id", expr))
        }
        self.block(
            &PARTS["park"]
                .replace("$owner", &owner)
                .replace("$pc", &number)
                .replace("$trigger", &worker.trigger),
        );
        for (i, (step, address)) in worker.claims.iter().enumerate() {
            if pc >= *step {
                self.line(
                    &PARTS["child"]
                        .replace("$n", &i.to_string())
                        .replace("$address", address),
                )
            }
        }
        if let Some((child, _)) = handoff {
            self.block(&PARTS["handoff"].replace("$child", &child.to_string()))
        }
        if in_loop {
            self.line(&PARTS["loop"].replace("$pc", &number))
        }
        match tag {
            "ai" => self.line(PARTS["ai"]),
            "audio" | "real" => self.line(PARTS["real"]),
            _ => {}
        }
        if matches!(tag, "game" | "real") && args.get(1).is_some_and(|s| s == "caption") {
            self.line(crate::frames::caption::PARTS["pin"]);
        }
        self.save(pc)?;
        if tag == "film" {
            self.line(&PARTS["film"].replace(
                "$film",
                if movie.is_some() {
                    PARTS["filmSlot"]
                } else {
                    "16"
                },
            ))
        }
        self.line(PARTS["parkEnd"]);
        match tag {
            "audio" => self.block(
                &PARTS["block"].replace("$call", &PARTS["sound"].replace("$offset", &args[1])),
            ),
            "barrier" | "dialogue" | "film" => self.block(&PARTS["block"].replace(
                "$call",
                if movie.is_some() {
                    PARTS["movieWait"]
                } else {
                    value
                },
            )),
            "join" => self.line(&PARTS["join"].replace("$args", value)),
            _ => {
                self.line(PARTS["sleep"]);
                if handoff.is_some() {
                    self.line(PARTS["clear"])
                }
            }
        }
        self.line(PARTS["close"]);
        Ok(())
    }
}

fn guard(label: &str, range: &str) -> Result<String, String> {
    if label == "else" {
        return Ok("else {".into());
    }
    let (head, rest) = label.split_once('(').ok_or("missing condition")?;
    let condition = rest.strip_suffix(')').ok_or("unclosed condition")?;
    if head.trim() == "for" {
        let parts = condition.split(';').map(str::trim).collect::<Vec<_>>();
        let ["", test, update] = parts.as_slice() else {
            return Err("unlowered loop initializer".into());
        };
        return Ok(PARTS["for"]
            .replace("$range", range)
            .replace("$update", update)
            .replace("$test", if test.is_empty() { "true" } else { test }));
    }
    Ok(PARTS["condition"]
        .replace("$range", range)
        .replace("$head", head)
        .replace("$test", condition))
}

// A plain TriggerExecute may have been injected by a post-lowering pass.
fn check_epoch(line: &str) -> bool {
    if !line.starts_with("TriggerExecute(") {
        return false;
    }
    Syntax::parse(line).is_ok_and(|s| {
        s.items
            .iter()
            .rev()
            .take(4)
            .map(|t| t.text)
            .eq([";", ")", "true", ","])
    })
}

enum Task {
    Sequence(usize, usize, bool),
    Branch(usize, bool),
    Close,
}
pub fn render(
    rows: &[Row],
    worker: &Worker,
    stores: &Stores,
    indent: String,
    in_loop: bool,
) -> Result<Vec<String>, String> {
    let mut positions = vec![0];
    for (i, (key, _, args)) in rows.iter().enumerate() {
        let pc = positions[i];
        if args.is_empty() {
            if *key > 0 && (*key <= i || *key > rows.len()) {
                return Err("invalid continuation range".into());
            }
            positions.push(pc)
        } else {
            if *key != pc + 1 {
                return Err("non-contiguous suspension".into());
            }
            positions.push(*key)
        }
    }
    let mut w = Writer {
        worker,
        stores,
        indent,
        positions,
        out: vec![],
    };
    let mut stack = vec![Task::Sequence(0, rows.len(), in_loop)];
    while let Some(task) = stack.pop() {
        match task {
            Task::Close => {
                w.indent.truncate(w.indent.len() - 4);
                w.line(PARTS["close"])
            }
            Task::Branch(i, mut inside) => {
                let (stop, label, _) = &rows[i];
                let range = w.range(i + 1, *stop);
                if label.starts_with("for ") && label.contains("IntLoopDone(") && range != "false" {
                    let bound = i
                        .checked_sub(1)
                        .and_then(|j| rows.get(j))
                        .filter(|r| !inside && r.0 == 0)
                        .and_then(|r| cursor::loop_end(&r.1))
                        .ok_or("unresolved or nested integer loop across suspension")?;
                    w.line(&PARTS["cursor"].replace("$end", bound));
                    inside = true;
                }
                w.line(&guard(label, &range)?);
                w.indent.push_str("    ");
                stack.push(Task::Close);
                stack.push(Task::Sequence(i + 1, *stop, inside))
            }
            Task::Sequence(mut i, end, inside) => {
                while i < end {
                    let (key, label, args) = &rows[i];
                    if *key == 0 {
                        w.line(PARTS["open"]);
                        while i < end && rows[i].0 == 0 {
                            w.line(&format!("    {}", rows[i].1));
                            if check_epoch(&rows[i].1) {
                                w.line(&format!("    {}", PARTS["epoch"]))
                            }
                            i += 1;
                        }
                        w.line(PARTS["close"]);
                    } else if !args.is_empty() {
                        w.park(*key, label, args, inside)?;
                        i += 1;
                    } else {
                        let mut chain = vec![i];
                        let mut stop = *key;
                        if label.starts_with("if ") {
                            while stop < end
                                && rows[stop].0 > 0
                                && rows[stop].2.is_empty()
                                && rows[stop].1.starts_with("else")
                            {
                                chain.push(stop);
                                stop = rows[stop].0;
                            }
                        }
                        if stop > end {
                            return Err("overlapping continuation subtrees".into());
                        }
                        w.line(&PARTS["chain"].replace("$range", &w.range(i, stop)));
                        w.indent.push_str("    ");
                        stack.push(Task::Sequence(stop, end, inside));
                        stack.push(Task::Close);
                        stack.extend(chain.into_iter().rev().map(|j| Task::Branch(j, inside)));
                        break;
                    }
                }
            }
        }
    }
    Ok(w.out)
}
