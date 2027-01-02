//! One window, two independent producers. Rebuild only the controls
//! actually drawn before a wait, in their observed publication order.
//! Named children keep their existing Raw48 journal and event bindings.
use super::super::variants::call_end;
use super::*;
use crate::keys::binding_key;
mod source;
mod worker;

const TAG: &str = "WindowSequence111";
const VERDICT:&str="Interleaved stock controls. Both wait positions, child order and local references checked. Fade timing approximate.";
const OBSERVE: &str = galaxy!("SequencePublish111");
const SURFACE: &str = galaxy!("SequenceSurface111");
pub type Candidates = BTreeMap<String, BTreeMap<String, usize>>;
#[derive(Clone, Debug)]
pub struct Sequence {
    pub owner: String,
    prefix: String,
    width: usize,
    tip: String,
    locals: Vec<String>,
    flashes: usize,
    trigger: String,
    limit: usize,
    main: usize,
    side: usize,
}

fn reserved(s: &str) -> bool {
    s.starts_with("UMSW111_") || s.starts_with("UMSF111_") || s == "umsResume111"
}
fn extent(w: Words) -> Option<usize> {
    let i = single(positions(w, &["]", "uwStep", ";"]))?;
    if i < 3 || w[i - 3..i - 1] != ["int", "["] {
        return None;
    }
    w[i - 1].parse::<usize>().ok().filter(|n| *n > 1)
}
impl Sequence {
    fn key(&self) -> String {
        binding_key(&self.owner, "Dialog")
    }
    pub fn note(&self) -> String {
        format!(
            "{TAG}\tDialog\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.owner,
            self.prefix,
            self.width,
            self.tip,
            self.locals.join(","),
            self.flashes,
            self.trigger,
            self.limit,
            self.main,
            self.side
        )
    }
    pub fn verdict(&self) -> String {
        format!("Supported\tDialog\t{}\t{VERDICT}", self.owner)
    }
    fn parse(line: &str) -> Option<Self> {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [_, "Dialog", owner, prefix, width, tip, locals, flashes, trigger, limit, main, side] =
            fields.as_slice()
        else {
            return None;
        };
        let s = Self {
            owner: owner.to_string(),
            prefix: prefix.to_string(),
            tip: tip.to_string(),
            locals: locals.split(',').map(str::to_owned).collect(),
            width: width.parse().ok()?,
            flashes: flashes.parse().ok()?,
            trigger: trigger.to_string(),
            limit: limit.parse().ok()?,
            main: main.parse().ok()?,
            side: side.parse().ok()?,
        };
        if !(2..=25).contains(&s.width)
            || !(1..=16).contains(&s.locals.len())
            || !(1..=24).contains(&s.flashes)
            || s.limit < 2
            || ![&s.owner, &s.prefix, &s.tip, &s.trigger]
                .into_iter()
                .chain(&s.locals)
                .all(|s| identifier(s))
        {
            return None;
        }
        Some(s)
    }
    pub fn call(&self, phase: u8) -> String {
        let Self {
            owner,
            prefix,
            tip,
            limit,
            main,
            side,
            flashes,
            ..
        } = self;
        let key = self.key();
        let k = binding_key(&format!("{prefix}[i0]"), "Control");
        let last = binding_key(tip, "Control");
        if phase == 3 {
            // The UI builder may reproduce all prefix cells or none.
            // Keep the previous generation until the new suffix is ready.
            let mut save = String::new();
            let mut reset = String::new();
            let mut undo = String::new();
            let mut bind = String::new();
            let mut register = String::new();
            for i in 1..self.width {
                save += &format!(
                    r#" DataTableSetInt(true,"UMS.previous111.{key}.{i}",{prefix}[{i}]);"#
                );
                reset += &format!(" {prefix}[{i}]=c_invalidDialogControlId;");
                undo += &format!(
                    r#" {prefix}[{i}]=DataTableGetInt(true,"UMS.previous111.{key}.{i}");"#
                );
                bind += &format!(" {prefix}[{i}]=UMSF111_Image(k,{owner},{prefix}[{i}]);");
                register += &format!(r#" UMS_RegisterControl("{k}_{i}",{prefix}[{i}]);"#);
            }
            return format!(
                r#"{save} {owner}=c_invalidDialogId;{reset} k="{key}"; if (UMS_LoadBool(k+"Live") && {owner}<=0) {{ UMSX_UI{key}(); }}
    {bind}
    if (DataTableGetString(true,"UMS.VerifyError")!="" || !UMSF111_Mount(k,{owner},{main},{side})) {{
        if ({owner}>0) {{ UMSW111_Clear({owner}); UMSX_DialogDestroy({owner}); }}
        {owner}=UMSW111_Window(k);{undo} UMS_RegisterDialog(k,{owner}); return;
    }}
    UMSF111_Commit(k,{owner}); {tip}=UMSW111_Cell({owner},"T",1);
    UMS_RegisterControl("{last}",{tip});{register}"#
            );
        }
        let exit = if phase == 0 {
            "return;"
        } else {
            "return false;"
        };
        let mut code = if phase == 0 {
            format!(r#"UMS_SaveBool(k+"Live",{owner}>0); "#)
        } else {
            String::new()
        };
        code += &format!(
            r#"if (!UMSF111_Check(k,{owner},{main},{side},{limit},{flashes},{},{tip},"{last}",{phase})) {{ {exit} }}"#,
            self.locals.len()
        );
        for i in 0..self.width {
            let live = if i == 0 {
                "false".to_owned()
            } else if phase == 0 {
                format!("{owner}>0")
            } else {
                r#"UMS_LoadBool(k+"Live")"#.into()
            };
            code += &format!(
                r#" if (!UMSF111_Named("{k}_{i}",{owner},{prefix}[{i}],{live},{phase})) {{ {exit} }}"#
            );
        }
        code
    }
}

pub fn install(
    frames: &mut String,
    source: &str,
    candidates: &Candidates,
) -> Result<(Vec<Sequence>, String), String> {
    let empty = || Ok((Vec::new(), String::new()));
    if candidates.is_empty() || !frames.contains("UMSL47_HideDialog(") {
        return empty();
    }
    let words = tokens(source.trim_start_matches('\u{feff}'))?;
    if words
        .iter()
        .any(|s| reserved(s) || matches!(*s, "DialogDestroyAll" | "DialogControlDestroyAll"))
    {
        return empty();
    }
    let raw = Program::parse(&words)?;
    let plans = candidates
        .iter()
        .filter_map(|(id, fields)| source::plan(&raw, id, fields))
        .collect::<Vec<_>>();
    if plans.is_empty() {
        return empty();
    }
    let syntax = Syntax::parse(frames)?;
    let words = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let Some(n) = extent(&words) else {
        return empty();
    };
    let p = Program::parse(&words)?;
    let mut ids = BTreeSet::new();
    let mut edits = vec![];
    let mut result = vec![];
    for mut seq in plans {
        let Some(changes) = seq.worker(&p, false) else {
            continue;
        };
        if ids.contains(&seq.main) || ids.contains(&seq.side) {
            continue;
        }
        ids.extend([seq.main, seq.side]);
        edits.extend(changes);
        result.push(seq);
    }
    if result.is_empty() {
        return empty();
    }
    *frames = extend_workers(frames, &syntax, edits, OBSERVE, true, true)?;
    Ok((result, SURFACE.replace("@extent", &n.to_string())))
}

pub(super) fn verify(w: Words, rows: &[String]) -> Result<(), String> {
    let entries = rows
        .iter()
        .filter(|l| l.split('\t').next() == Some(TAG))
        .collect::<Vec<_>>();
    let count = |w: Words| w.iter().filter(|s| reserved(s)).count();
    let approvals = rows
        .iter()
        .filter(|l| l.starts_with("Supported\tDialog\t") && l.split('\t').nth(3) == Some(VERDICT))
        .count();
    if approvals != entries.len() {
        return Err("Missing sequence proof".into());
    }
    if entries.is_empty() {
        return if count(w) == 0 {
            Ok(())
        } else {
            Err("Unexpected sequence handler".into())
        };
    }
    let p = Program::parse(w)?;
    let n = extent(w).ok_or("Missing wait array extent")?;
    let surface = SURFACE.replace("@extent", &n.to_string());
    let mut expected = 0;
    for text in [OBSERVE, &surface] {
        check::once(w, text)?;
        expected += count(&tokens(text)?);
    }
    let mut ids = BTreeSet::new();
    for line in entries {
        let mut seq = Sequence::parse(line).ok_or("Malformed sequence receipt")?;
        let changes = seq
            .worker(&p, true)
            .ok_or_else(|| format!("Changed window producers {}", seq.owner))?;
        if seq.note() != *line
            || !rows.contains(&seq.verdict())
            || !ids.insert(seq.main)
            || !ids.insert(seq.side)
        {
            return Err("Conflicting sequence workers".into());
        }
        for (_, _, s) in changes {
            expected += count(&tokens(&s)?);
        }
        for phase in 0..4 {
            let code = format!(r#"k="{}"; {}"#, seq.key(), seq.call(phase));
            check::once(w, &code)?;
            expected += count(&tokens(&code)?);
        }
        for f in [seq.tip, format!("{}[i0]", seq.prefix)] {
            if !rows.contains(&format!(
                "LiveControl48\tControl\t{f}\t{}\tc_triggerControlTypeImage",
                seq.owner
            )) || !rows
                .iter()
                .any(|r| r.starts_with(&format!("Supported\tControl\t{f}\tBuilder stock control.")))
            {
                return Err(format!("Missing named sequence image {f}"));
            }
        }
    }
    if expected != count(w) {
        return Err("Unexpected window sequence operation".into());
    }
    Ok(())
}
