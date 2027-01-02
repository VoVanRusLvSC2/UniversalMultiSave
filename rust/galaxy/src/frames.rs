//! Emit resumable Galaxy execution frames from a typed worker inventory.
//! Order is observable both in UMS12 signatures and the generated script.
use crate::schema::Worker;
use std::collections::{BTreeSet, HashMap};

use crate::templates::sections;
pub mod accounting;
pub mod action_section;
pub mod allocation;
pub mod audio;
pub mod barriers;
pub mod bind;
pub mod callback;
pub mod caption;
pub mod cinema;
pub mod continuation;
pub mod control_slots;
pub mod cursor;
pub mod dialog_cursor;
pub mod dynamic;
pub mod editor;
pub mod entry;
pub mod global_mode;
pub mod gui;
pub mod handlers;
pub mod handoff;
pub mod models;
pub mod overlay;
pub mod panel_children;
pub mod panels;
pub mod parking;
pub mod planning;
pub mod players;
pub mod popup;
pub mod preface;
pub mod publish;
pub mod recursive;
pub mod registrations;
pub mod residual;
pub mod resume;
pub mod scroll;
mod slots;
pub mod timers;
pub mod visual;
pub mod window;

pub type Windows = HashMap<String, Vec<(u32, String, String)>>;
pub type Controls = HashMap<String, BTreeSet<u32>>;

#[derive(Default)]
pub struct Bindings {
    pub windows: Windows,
    pub factories: BTreeSet<u32>,
    pub controls: Controls,
}

/// Group left-to-right to keep very wide conditions below the parser's
/// recursion limit without reordering short-circuit evaluation.
pub fn any_of(values: impl IntoIterator<Item = String>) -> String {
    let mut groups: Vec<_> = values.into_iter().collect();
    while groups.len() > 12 {
        groups = groups
            .chunks(12)
            .map(|part| format!("({})", part.join(" || ")))
            .collect();
    }
    groups.join(" || ")
}

struct Family<'a> {
    kind: &'a str,
    width: u32,
    owners: Vec<(u32, u32)>,
}
impl Family<'_> {
    fn condition(&self, index: u32, variable: &str) -> String {
        any_of(
            self.owners
                .iter()
                .filter(|(_, count)| *count >= index)
                .map(|(owner, _)| format!("{variable}=={owner}")),
        )
    }
}

/// A family shares the same typed columns across all parked invocations.
/// The number of columns is the maximum live width of one worker, never
/// the sum of widths across a whole map.
struct Layout<'a> {
    families: Vec<Family<'a>>,
    indices: HashMap<&'a str, usize>,
}

impl<'a> Layout<'a> {
    fn new(workers: &'a [Worker]) -> Self {
        let mut layout = Self {
            families: Vec::new(),
            indices: HashMap::new(),
        };
        for (owner, _, _, _, widths) in workers {
            for (kind, width) in widths {
                let idx = *layout.indices.entry(kind).or_insert_with(|| {
                    layout.families.push(Family {
                        kind,
                        width: 0,
                        owners: vec![],
                    });
                    layout.families.len() - 1
                });
                let family = &mut layout.families[idx];
                family.width = family.width.max(*width);
                family.owners.push((*owner, *width));
            }
        }
        layout
    }
    fn get(&self, kind: &str) -> Option<&Family<'a>> {
        self.indices.get(kind).map(|idx| &self.families[*idx])
    }
}

mod clock;
mod io;
mod worker;
use crate::schema::signatures;
use std::sync::LazyLock;
use worker::Routes;

pub const CAPACITY: u32 = 512;
pub const MAX_OWNERS: u32 = 1024;
const SLOTS: u32 = CAPACITY + 1;
pub const SCROLL_CHECKS: &str = "        /* UMSF50: pending scroll checks */";
type Values = HashMap<&'static str, String>;
static HOOKS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FrameHooks")));

/// Derived AST data is supplied by the UI and dependency planners. No
/// callback into the host is necessary while composing or checking frames.
#[derive(Default)]
pub struct Input {
    pub workers: Vec<Worker>,
    pub bindings: Bindings,
    pub window_factories: String,
    pub io: String,
    pub safety: String,
    pub install: Vec<String>,
    pub refresh: Vec<(u32, String)>,
    pub skipped: u32,
    pub unsafe_handles: BTreeSet<String>,
    pub observed: bool,
    pub independent: bool,
    pub global_cinema: bool,
    pub doodads: Vec<u32>,
    pub regions: String,
    pub doodad_module: String,
    pub parents: Vec<u32>,
    pub staging: String,
    pub stage_checks: Vec<String>,
    pub scroll: bool,
    pub screen: String,
    pub overlay: String,
    pub overlay_slots: Vec<(u32, String)>,
}

/// Expand only marker names present in the original template. Captions and
/// other map-authored text substituted at this stage can contain literal @s.
fn expand(template: &str, values: &Values) -> Result<String, String> {
    let mut result = String::with_capacity(template.len());
    let mut tail = template;
    while let Some((head, rest)) = tail.split_once('@') {
        result.push_str(head);
        let len = rest.find(|ch| !crate::word(ch)).unwrap_or(rest.len());
        let (key, next) = rest.split_at(len);
        if key.is_empty() {
            result.push('@');
        } else {
            result.push_str(
                values
                    .get(key)
                    .ok_or_else(|| format!("Unknown frame template variable @{key}"))?,
            );
        }
        tail = next;
    }
    result.push_str(tail);
    Ok(result)
}

pub fn scroll(runtime: &str, report: &str, review: &str) -> Result<String, String> {
    let count = runtime.matches(SCROLL_CHECKS).count();
    if count == 0 {
        return Ok(runtime.to_owned());
    }
    if count != 1 {
        return Err("Ambiguous scrolling frame validation site".into());
    }
    let children: BTreeSet<_> = review
        .lines()
        .filter_map(|row| {
            row.strip_prefix("ChildPresence48\tControl\t")?
                .split('\t')
                .next()
        })
        .collect();
    let mut checks = vec![];
    for row in report
        .lines()
        .filter_map(|r| r.strip_prefix("ScrollSlot50\t"))
    {
        let data: Vec<_> = row.split('\t').collect();
        let [id, cell, field, steps] = data.as_slice() else {
            return Err("Invalid scrolling frame report".into());
        };
        if children.contains(field) {
            let live = any_of(steps.split(',').map(|pc| format!("step=={pc}")));
            checks.push(
                HOOKS["scrollSlot"]
                    .replace("$id", id)
                    .replace("$key", &crate::keys::binding_key(field, "Control"))
                    .replace("$suffix", cell.strip_prefix("uwData").unwrap_or(cell))
                    .replace("$live", &live),
            );
        }
    }
    Ok(runtime.replace(SCROLL_CHECKS, &checks.join("\n")))
}

fn options(
    input: &Input,
    layout: &Layout<'_>,
    routes: &Routes,
    compatible: &[String],
    checks: Vec<String>,
    cursor: &str,
) -> Values {
    let contains = |s: &str| input.workers.iter().any(|w| w.2.contains(s));
    let countdown = contains("UMSD_Start(");
    let clocks = clock::Clocks {
        ai: contains("uwAI[uwSlot]"),
        real: contains("uwReal[uwSlot]"),
        independent: input.independent,
        countdown,
        timers: layout.get("timer").is_some(),
    };
    let mut values = Values::new();
    clocks.render(&mut values);
    let mut reject = Vec::new();
    if countdown {
        reject.push(HOOKS["overflow"].into());
    }
    reject.extend(
        input
            .unsafe_handles
            .iter()
            .map(|name| HOOKS["unsafe"].replace("$name", name)),
    );
    reject.extend(routes.reject.iter().cloned());
    if input.observed {
        reject.push(HOOKS["observed"].into());
    }
    let refresh = input
        .refresh
        .iter()
        .map(|(owner, handle)| format!("    uwMap[{owner}]={handle};"))
        .collect::<Vec<_>>()
        .join("\n");
    let mismatch = compatible
        .iter()
        .map(|value| format!("UMS_LoadString(\"UW18Schema\")!=\"{value}\""))
        .collect::<Vec<_>>()
        .join(" && ");
    values.extend([
        (
            "unsafe",
            if countdown && reject.len() == 1 {
                format!("{}\n", reject[0])
            } else {
                reject.join("\n")
            },
        ),
        ("refresh", refresh),
        ("capacity", CAPACITY.to_string()),
        ("slots", SLOTS.to_string()),
        ("owners", MAX_OWNERS.to_string()),
        ("ownerSlots", (MAX_OWNERS + 1).to_string()),
        ("schema", compatible[0].clone()),
        ("schemaMismatch", mismatch),
        (
            "report",
            HOOKS["report"]
                .replace("$capacity", &CAPACITY.to_string())
                .replace("$skipped", &input.skipped.to_string()),
        ),
        ("windowFactories", input.window_factories.clone()),
        ("handoffFactories", input.staging.clone()),
        ("screenFactory", input.screen.clone()),
        ("overlayFactories", input.overlay.clone()),
    ]);
    for name in ["checkFilm", "restoreFilm"] {
        values.insert(
            name,
            if contains("UMS_FilmHandle(") {
                HOOKS[name].into()
            } else {
                String::new()
            },
        );
    }
    let joins = !routes.joins.is_empty();
    for key in [
        "joinNumber",
        "joinClear",
        "joinPrepare",
        "joinReset",
        "joinSave",
        "joinLoad",
        "joinCheck",
    ] {
        values.insert(
            key,
            if joins {
                HOOKS[key].into()
            } else {
                String::new()
            },
        );
    }
    let mut validation = vec![];
    if input.global_cinema {
        values
            .get_mut("joinNumber")
            .unwrap()
            .push_str(" UMS_SaveInt(\"UWGlobalCinema\",1+BoolToInt(uwGlobalCinema));");
        values
            .get_mut("joinPrepare")
            .unwrap()
            .push_str(" if (!UMSW_CheckCinema()) { return false; }");
        values
            .get_mut("joinClear")
            .unwrap()
            .push_str(" UMSW_RestoreCinema();");
    }
    if !cursor.is_empty() {
        let test = cursor
            .replace("uwOwner[i]", "owner")
            .replace("uwStep[i]", "step");
        validation.push(slots::PARTS["cursorCheck"].replace("$condition", &test));
    }
    if joins {
        validation.push(HOOKS["joinValidate"].into());
    }
    if countdown {
        values.insert(
            "bindingCode",
            galaxy!("CountdownLink").replace("@links", &routes.aliases.join("\n")),
        );
        values
            .get_mut("joinNumber")
            .unwrap()
            .push_str(" UMSD_IO(true);");
        values
            .get_mut("joinClear")
            .unwrap()
            .push_str(" UMSD_IO(false);");
    }
    validation.extend(checks);
    if !input.overlay_slots.is_empty() {
        for (key, part) in [
            ("clockStart", "overlayStart"),
            ("joinNumber", "overlaySave"),
            ("joinClear", "overlayLoad"),
            ("joinPrepare", "overlayCheck"),
        ] {
            values.get_mut(key).unwrap().push_str(HOOKS[part]);
        }
        for (owner, slot) in &input.overlay_slots {
            validation.push(
                HOOKS["overlayRef"]
                    .replace("$owner", &owner.to_string())
                    .replace("$slot", slot),
            );
        }
    }
    if !validation.is_empty() {
        validation.push(String::new());
    }
    values.insert("joinValidate", validation.join("\n"));
    values
}

/// Return the runtime separately so the Recovery verifier can inspect it
/// before the caller concatenates any map-specific worker functions.
pub fn compile(mut input: Input) -> Result<(String, Vec<String>), String> {
    if input.io.is_empty() {
        input.io = galaxy!("WaitIO").into();
    }
    if input.safety.is_empty() {
        input.safety = galaxy!("WaitSafety").into();
    }
    let mut owners = BTreeSet::new();
    for (owner, _, _, _, _) in &input.workers {
        if !(1..=MAX_OWNERS).contains(owner) || !owners.insert(*owner) {
            return Err(format!("Invalid or duplicate frame owner {owner}"));
        }
    }
    let mut runtime = galaxy!("WaitRuntime").to_owned();
    if input.independent {
        runtime = runtime.replace("GameGetMissionTime()", "UMSW_GameNow()");
        for worker in &mut input.workers {
            worker.2 = worker.2.replacen(
                "uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;",
                "uwDeadline[uwSlot]=UMSW_GameNow()+uwDelay;",
                1,
            );
        }
    }
    let mut routes = Routes::default();
    let mut lines = vec![
        runtime,
        "trigger[@ownerSlots] uwMap;".into(),
        "int[@ownerSlots] uwLimit;".into(),
    ];
    if input.global_cinema {
        lines.push(galaxy!("GlobalCinema").into());
    }
    if !input.bindings.windows.is_empty() {
        lines.push(galaxy!("WaitWindow49").into());
    }
    if !input.window_factories.is_empty() {
        lines.push(galaxy!("WindowReuse55").into());
        lines.push("@windowFactories".into());
    }
    // Alias and join edits are linkage, not part of the persisted schema.
    let mut declarations = vec![];
    let mut joins = false;
    for (_, _, body, _, _) in &input.workers {
        if body.contains("UMSW_Call") {
            let tree = crate::calls::Syntax::parse(body)?;
            if tree
                .calls("UMSW_Call")
                .any(|c| c.name == "UMSW_Call" && tree.items[c.index + 2].text == "uwSlot")
            {
                joins = true;
                break;
            }
        }
    }
    let compatible = signatures(&input.workers, joins, &input.doodads);
    for worker in &mut input.workers {
        worker::take_arguments(worker, &mut declarations);
        routes.add(worker, joins)?;
    }
    lines.extend(declarations);
    if joins {
        lines.insert(0, HOOKS["joinGlobals"].into());
        lines.push(routes.join_module());
    }
    let contains = |s: &str| input.workers.iter().any(|w| w.2.contains(s));
    if contains("UMSW_CaptionFinish(") {
        lines.push(galaxy!("WaitCaption").into());
    }
    if contains("UMSW_LineTime(") {
        let module = galaxy!("WaitTransmission");
        lines.push(if input.independent {
            module.replace("GameGetMissionTime()", "UMSW_GameNow()")
        } else {
            module.into()
        });
    }
    let mut checks = vec![];
    if input.scroll {
        lines.push(galaxy!("ScrollSlot50").into());
        checks.push(SCROLL_CHECKS.into());
    }
    for (owner, _, worker, _, _) in &input.workers {
        let name = format!("UMSW50_Parent{owner}");
        if worker.contains(&format!("int {name}() {{"))
            && worker.contains(&format!("uwHost50={name}();"))
        {
            lines.push(format!("int {name}();"));
            checks.push(HOOKS["parent"].replace("$owner", &owner.to_string()));
        }
    }
    let layout = Layout::new(&input.workers);
    let has = |kind| layout.get(kind).is_some();
    if has("bitmask") {
        lines.push(galaxy!("MaskValue").replace("@prefix", "UMSW47_"));
    }
    if has("localrect") || has("localcircle") {
        lines.push(galaxy!("WaitShapes").into());
        lines.push(galaxy!("PrivateRegion").replace("UMSF47_", "UMSW_"));
    }
    if has("region") {
        lines.push(input.regions.clone());
    }
    if has("doodad") {
        if input.doodads.is_empty() || input.doodad_module.is_empty() {
            return Err("missing placed doodad manifest".into());
        }
        lines.push(input.doodad_module.replace("UMS47_doodad", "UMSW47_doodad"));
    }
    if has("control") {
        lines.push(galaxy!("ControlIndex").into());
        lines.push(galaxy!("WaitControl48").into());
    }
    lines.extend(layout.declarations());
    if has("motion") {
        lines.push(galaxy!("WaitMotion48").into());
    }
    if has("sound") || has("waitsound") {
        lines.push(galaxy!("BankNumbers50").replace("@prefix", "UMSW50_Sound"));
        lines.push(galaxy!("SoundRecord50").replace("UMSF50_Sound", "UMSW50_Sound"));
    }
    if contains("UMSW_StopSound(") {
        lines.push(galaxy!("WaitSounds").into());
    }
    if let Some(holds) = layout.holds() {
        lines.insert(0, "void UMSW_HoldTimers(bool hold);".into());
        lines.push(holds);
    }
    let cursor = cursor::condition(&input.workers);
    if !cursor.is_empty() {
        lines.insert(0, "int[@slots] uwLoop;".into());
    }
    lines.push(layout.transfers(&input.bindings, &cursor, &mut checks)?);
    let handoff = contains("int uwHandoffNew;");
    if handoff {
        lines.insert(0, galaxy!("WaitHandoff").into());
        checks.extend(input.stage_checks.iter().cloned());
        if !input.staging.is_empty() {
            lines.push("@handoffFactories".into());
        }
        for line in &mut lines {
            if line.contains("uwSerial[i]+=1;") {
                *line = line.replace("uwSerial[i]+=1;", "uwSerial[i]+=1; uwHandoff[i]=0;");
            }
        }
    }
    if !input.overlay_slots.is_empty() {
        lines.push("@overlayFactories".into());
    }
    if !input.screen.is_empty() {
        lines.push("@screenFactory".into());
    }
    lines.push(input.safety.clone());
    lines.push(io::render(&input, &layout, handoff)?);
    lines.extend(input.install.iter().cloned());
    for (owner, name, _, count, _) in &input.workers {
        let cell = format!("uwMap[{owner}]");
        let init = if name == &cell {
            String::new()
        } else {
            format!("{cell}={name}; ")
        };
        lines.push(format!("    {init}uwLimit[{owner}]={count};"));
    }
    lines.push("}".into());
    if contains("UMSD_Start(") {
        lines.insert(0, galaxy!("Countdown").into());
    }
    let values = options(&input, &layout, &routes, &compatible, checks, &cursor);
    let runtime = expand(&lines.join("\n"), &values)?;
    Ok((runtime, routes.entries))
}

#[cfg(test)]
mod tests;
