//! Match each child to the same worker allocation, park and publication.
//! In particular an equivalent constructor from a different PC is not proof.
use super::{
    calls::{endpoints, has, lex, locate},
    workers::{count, rows_of as collect, Bodies},
};
use crate::{
    keys::binding_key,
    transfer::{
        staged::{native, IMAGE, LABEL},
        Routes,
    },
};
use std::collections::{HashMap, HashSet};

type Check<T> = Result<T, String>;
pub type Factory = (String, String, String);
pub type Parents = HashSet<Factory>;
#[derive(Default)]
struct Positions {
    prior: Routes,
    placed: Routes,
    defaults: Routes,
}
type Record<'a> = [&'a str; 7];
impl Positions {
    fn parse(rows: &[String], plans: &[Record]) -> Check<Self> {
        let mut positions = Self::default();
        for (tag, table) in [
            ("PriorPosition49", &mut positions.prior),
            ("StagedPosition49", &mut positions.placed),
        ] {
            for [kind, child, x, y, z] in collect(rows, tag)? {
                if kind != "Control" || table.insert(child.into(), format!("{x},{y},{z}")).is_some()
                {
                    return Err(format!("Invalid {tag} for {child}"));
                }
            }
        }
        for [kind, child, parent] in collect(rows, "StagedDefault49")? {
            if kind != "Control"
                || positions
                    .defaults
                    .insert(child.into(), parent.into())
                    .is_some()
            {
                return Err(format!("Invalid staged default for {child}"));
            }
        }
        let images: HashMap<_, _> = plans
            .iter()
            .filter(|r| r[6] == IMAGE)
            .map(|r| (r[1], r[2]))
            .collect();
        if positions
            .prior
            .keys()
            .any(|k| !positions.defaults.contains_key(k))
            || positions
                .defaults
                .iter()
                .any(|(child, owner)| images.get(child.as_str()) != Some(&owner.as_str()))
            || positions
                .placed
                .keys()
                .any(|k| !images.contains_key(k.as_str()) || positions.defaults.contains_key(k))
            || positions.defaults.len() + positions.placed.len() != images.len()
        {
            return Err("Missing or duplicate staged coordinates".into());
        }
        Ok(positions)
    }

    fn publication(&self, path: &str) -> String {
        let position = |target: &str, coords: &str| {
            format!("UMSX_DialogControlSetPosition({target},PlayerGroupAll(),{coords});")
        };
        let (resumed, direct) = if let Some(coords) = self.prior.get(path) {
            (position(path, coords), position(path, coords))
        } else if let Some(coords) = self.placed.get(path) {
            (
                position("uwHandoffNew", coords),
                position("DialogControlLastCreated()", coords),
            )
        } else {
            (String::new(), String::new())
        };
        format!("if(uwHandoffResume){{{resumed}{path}=uwHandoffNew;uwHandoffResume=false;}}else{{{direct}{path}=DialogControlLastCreated();}}")
    }
}

fn inheritance(words: &[&str], rows: &[String], plans: &[Record]) -> Check<()> {
    let resets = collect::<3>(rows, "StagedInheritance49")?;
    let retired = collect::<4>(rows, "RetiredCaption86")?;
    let clocks = collect::<4>(rows, "ClockCaption87")?;
    let total = resets.len() + retired.len() + clocks.len();
    if words.iter().filter(|w| **w == "UMSF49_ResetLabel").count()
        != total + usize::from(total != 0)
    {
        return Err("Unmatched staged inheritance bindings".into());
    }
    if total == 0 {
        return Ok(());
    }
    if count(words, galaxy!("StagedInheritance49"))? != 1 {
        return Err("Missing or altered staged inheritance recovery".into());
    }
    let mut seen = HashSet::new();
    if !retired.is_empty() || !clocks.is_empty() {
        let ends = endpoints(words)?;
        let index = Bodies::new(words, &ends);
        for (clock, [kind, child, parent, worker]) in retired
            .into_iter()
            .map(|r| (false, r))
            .chain(clocks.into_iter().map(|r| (true, r)))
        {
            let k = binding_key(child, "Control");
            let reset = format!(r#"k="{k}";{child}=UMSF49_ResetLabel(k,{child},{parent});"#);
            let clear = format!("{child}=c_invalidDialogControlId;{parent}=c_invalidDialogId;");
            let history = format!("FamilyHistory50\tDialog\t{parent}\t{child}\t");
            let proof = format!(
                "BuilderControl49\tControl\t{child}\t{parent}\tc_triggerControlTypeLabel\tChild\t"
            );
            let body = index.get(worker)?;
            let valid = if clock {
                let id = binding_key(parent, "Dialog");
                let owner =
                    format!(r#"{parent}=UMSF50_Publish("{id}",{parent},DialogLastCreated());"#);
                let claim = format!("{child}=DialogControlLastCreated();");
                let family = index.get(&format!("UMSX_UI{id}"))?;
                let single = index.get(&format!("UMSX_Child{k}"))?;
                let from = locate(body, &owner)?.ok_or("Missing caption window")?;
                let to = locate(body, &claim)?.ok_or("Missing caption binding")?;
                let creation = body.get(from..to).ok_or("Caption precedes its window")?;
                count(body, &owner)? == 1
                    && count(body, &claim)? == 1
                    && count(creation, "TextTimeFormat(StringToText(")? == 1
                    && !creation.iter().any(|op| {
                        matches!(
                            *op,
                            "Wait" | "UMSW_Sleep" | "uwHandoffResume" | "TriggerExecute"
                        )
                    })
                    && [family, single].into_iter().all(|factory| {
                        let Some(end) = locate(factory, &claim).ok().flatten() else {
                            return false;
                        };
                        !factory.contains(&"TextTimeFormat")
                            && count(factory, &claim) == Ok(1)
                            && count(&factory[..end], r#"StringToText("")"#) == Ok(1)
                    })
            } else {
                worker.starts_with("UMSW_Run") && count(body, &clear)? == 1
            };
            if kind != "Control"
                || !seen.insert(child)
                || !valid
                || count(words, &reset)? != 1
                || rows.iter().filter(|r| r.starts_with(&history)).count() != 1
                || rows.iter().filter(|r| r.starts_with(&proof)).count() != 1
            {
                return Err(format!("Invalid retired caption {child}"));
            }
        }
    }
    for [kind, child, parent] in resets {
        let k = binding_key(child, "Control");
        let call = format!(r#"k="{k}";{child}=UMSF49_ResetLabel(k,{child},{parent});"#);
        if kind!="Control" || !seen.insert(child) || count(words,&call)?!=1
            || !plans.iter().any(|r|r[1]==child && r[2]==parent && r[6]==LABEL)
            || !rows.contains(&format!("DialogLifetime\tDialog\t{parent}\tPrivate constructor, 1 children, explicit absence")){
            return Err(format!("Invalid inherited label recovery {child}"))
        }
    }
    Ok(())
}

fn arguments<'a>(chunk: &'a [&'a str]) -> Option<(&'a [&'a str], &'a [&'a str])> {
    let end = chunk.iter().position(|w| *w == ";")?;
    if end < 2 || chunk[end - 1] != ")" {
        return None;
    }
    Some((&chunk[..end - 1], &chunk[end + 1..]))
}
fn restored(args: &[&str], stores: &[&str], original: &[&str]) -> bool {
    let mut slots = HashMap::new();
    for w in stores.windows(7) {
        if w[0].starts_with("uwData")
            && w[1..5] == ["[", "uwSlot", "]", "="]
            && w[6] == ";"
            && slots.insert(w[0], w[5]).is_some()
        {
            return false;
        }
    }
    let mut expanded = Vec::new();
    let mut pos = 0;
    while pos < args.len() {
        if let Some(&v) = slots.get(args[pos]) {
            if args[pos + 1..].starts_with(&["[", "i", "]"]) {
                expanded.push(v);
                pos += 4;
                continue;
            }
        }
        expanded.push(args[pos]);
        pos += 1;
    }
    expanded == original
}
fn ordered(mut words: &[&str], checks: &[String]) -> Check<bool> {
    for check in checks {
        let Some(at) = locate(words, check)? else {
            return Ok(false);
        };
        words = &words[at + lex(check)?.len()..];
    }
    Ok(true)
}
fn verify_one(index: &Bodies, plan: Record, pos: &Positions) -> Check<()> {
    let [_, path, parent, trigger, owner, step, maker] = plan;
    let worker = index.get(&format!("UMSW_Run{owner}"))?;
    let stage = index.get(&format!("UMSW_StageUI{owner}"))?;
    let guard = format!("if(step=={step}){{");
    if count(stage, &guard)? != 1 {
        return Err(format!("Missing or duplicate replay step for {path}"));
    }
    let Some(offset) = locate(stage, &guard)? else {
        return Err(format!("Missing replay step for {path}"));
    };
    let open = offset + lex(&guard)?.len() - 1;
    let end = endpoints(&stage[1..])?[open - 1] + 1;
    let replay = &stage[open + 1..end];
    let create = format!("UMSX_{maker}({parent},");
    let start = format!("uwHandoffChild[i]=true;uwHandoff[i]={create}");
    let Some(at) = locate(replay, &start)? else {
        return Err(format!("Missing staged constructor for {path}"));
    };
    let Some((saved, after)) = arguments(&replay[at + lex(&start)?.len()..]) else {
        return Err(format!("Missing staged arguments for {path}"));
    };
    if count(replay, &create)? != 1
        || !has(after, "return uwHandoff[i]>0;")?
        || (maker == IMAGE && saved != ["c_triggerControlTypeImage"])
    {
        return Err(format!("Wrong replay constructor for {path}"));
    }
    let park = format!("uwSlot=UMSW_Park({owner},{step},uwDelay,{trigger});");
    let checks = [
        format!("if(uwPc=={step}){{uwHandoffNew=uwHandoff[uwSlot];uwHandoff[uwSlot]=0;"),
        "uwHandoffResume=true;".to_owned(),
        park.clone(),
        "uwHandoff[uwSlot]=uwHandoffNew;uwHandoffChild[uwSlot]=true;".into(),
        pos.publication(path),
    ];
    let prefix = format!("uwHandoffNew={create}");
    let needle = lex(&prefix)?;
    let mut valid = 0;
    for (i, w) in worker.windows(needle.len()).enumerate() {
        if w != needle {
            continue;
        }
        let tail = &worker[i + needle.len()..];
        let end = tail
            .windows(3)
            .position(|w| w[..2] == ["uwHandoffNew", "="] && w[2].starts_with("UMSX_"))
            .unwrap_or(tail.len());
        let Some((original, after)) = arguments(&tail[..end]) else {
            continue;
        };
        let after = after.strip_prefix(&["}"]).unwrap_or(after);
        if !after.starts_with(&["if", "(", "uwPc", "==", step, ")"]) || !ordered(after, &checks)? {
            continue;
        }
        let stored = &after[locate(after, &park)?.ok_or("Missing staged park")?..];
        let stop = stored
            .iter()
            .position(|w| matches!(*w, "UMSW_Sleep" | "uwHandoffResume"))
            .unwrap_or(stored.len());
        if restored(saved, &stored[..stop], original) {
            valid += 1;
        }
    }
    if valid != 1 {
        return Err(format!("Unverified handoff for {path}"));
    }
    Ok(())
}

pub fn verify(words: &[&str], rows: &[String], built: &Parents) -> Check<()> {
    let declared: HashSet<_> = rows
        .iter()
        .filter_map(|row| {
            row.strip_prefix("Supported\tControl\t")
                .filter(|s| s.contains(" Staged worker verified."))?
                .split('\t')
                .next()
        })
        .collect();
    let plans = collect::<7>(rows, "StagedChild49")?;
    if declared.len() != plans.len() || declared != plans.iter().map(|r| r[1]).collect() {
        return Err("Missing or duplicate staged child evidence".into());
    }
    let positions = Positions::parse(rows, &plans)?;
    inheritance(words, rows, &plans)?;
    if plans.is_empty() {
        return Ok(());
    }
    let boolean: HashSet<_> = words
        .windows(3)
        .filter_map(|w| (w[0] == "bool" && w[2] == "(").then_some(w[1]))
        .collect();
    let ends = endpoints(words)?;
    let index = Bodies::new(words, &ends);
    let mut seen = HashSet::new();
    for plan in plans {
        let [role, path, parent, _, owner, step, maker] = plan;
        if !boolean.contains(format!("UMSW_Run{owner}").as_str())
            || !boolean.contains(format!("UMSW_StageUI{owner}").as_str())
            || role != "Control"
            || !built.contains(&(path.into(), parent.into(), native(maker)?.into()))
            || !seen.insert((owner, step))
            || owner.parse::<usize>().is_err()
            || step.parse::<usize>().is_err()
        {
            return Err(format!("Invalid staged control {path}"));
        }
        verify_one(&index, plan, &positions)?;
    }
    Ok(())
}

#[test]
fn clock_caption_requires_original_and_both_recovery_bodies() {
    let key = binding_key("p.title", "Control");
    let id = binding_key("p.window", "Dialog");
    let code = format!(
        r#"{}
        void Show(int seconds){{
            p.window=UMSF50_Publish("{id}",p.window,DialogLastCreated());
            Label(TextTimeFormat(StringToText("<sec2/>"),seconds));p.title=DialogControlLastCreated();
        }}
        void UMSX_UI{id}(){{Label(StringToText(""));p.title=DialogControlLastCreated();}}
        void UMSX_Child{key}(){{Label(StringToText(""));p.title=DialogControlLastCreated();}}
        void Load(){{k="{key}";p.title=UMSF49_ResetLabel(k,p.title,p.window);}}"#,
        galaxy!("StagedInheritance49")
    );
    let rows = [
        "ClockCaption87\tControl\tp.title\tp.window\tShow",
        "FamilyHistory50\tDialog\tp.window\tp.title\tfingerprint",
        "BuilderControl49\tControl\tp.title\tp.window\tc_triggerControlTypeLabel\tChild\tlibNtve_gf_SetDialogItemText",
    ].map(str::to_owned);
    let check = |script: &str| inheritance(&lex(script).unwrap(), &rows, &[]);
    check(&code).unwrap();
    for (before, after) in [
        ("TextTimeFormat", "Other"),
        ("p.window=UMSF50", "q.window=UMSF50"),
        (
            "p.title=DialogControlLastCreated",
            "q.title=DialogControlLastCreated",
        ),
        (
            r#"StringToText("")"#,
            "TextTimeFormat(StringToText(\"x\"),seconds)",
        ),
        ("UMSX_Child", "UMSX_Other"),
        ("UMSX_UI", "UMSX_Other"),
        ("k,p.title,p.window", "k,p.title,q.window"),
    ] {
        let changed = code.replacen(before, after, 1);
        assert_ne!(code, changed);
        assert!(check(&changed).is_err());
    }
}

#[test]
fn retired_caption_checks_the_worker_and_the_parent_in_both_directions() {
    let key = binding_key("p.title", "Control");
    let code = format!(
        r#"{}
        bool UMSW_Run3(){{UMSL47_HideDialog(p.window);p.title=c_invalidDialogControlId;p.window=c_invalidDialogId;return true;}}
        void Load(){{k="{key}";p.title=UMSF49_ResetLabel(k,p.title,p.window);}}"#,
        galaxy!("StagedInheritance49")
    );
    let rows=[
        "RetiredCaption86\tControl\tp.title\tp.window\tUMSW_Run3",
        "FamilyHistory50\tDialog\tp.window\tp.title\tfingerprint",
        "BuilderControl49\tControl\tp.title\tp.window\tc_triggerControlTypeLabel\tChild\tlibNtve_gf_SetDialogItemText",
    ].map(str::to_owned);
    let check = |script: &str, report: &[String]| inheritance(&lex(script).unwrap(), report, &[]);
    check(&code, &rows).unwrap();
    for (before, after) in [
        ("p.title=c_invalidDialogControlId;", ""),
        ("p.window=c_invalidDialogId;", "q.window=c_invalidDialogId;"),
        (";p.window=", ";Wait(1,c_timeGame);p.window="),
        ("UMSW_Run3", "UMSW_Run9"),
        ("k,p.title,p.window", "k,p.title,q.window"),
        ("DialogControlDestroy(id);", ""),
    ] {
        let changed = code.replace(before, after);
        assert_ne!(code, changed);
        assert!(check(&changed, &rows).is_err());
    }
    for i in 0..rows.len() {
        let mut partial = rows.to_vec();
        partial.remove(i);
        assert!(check(&code, &partial).is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spill_requires_a_unique_value() {
        let args = lex("uwDataint1[i],42").unwrap();
        let original = lex("width,42").unwrap();
        for (src, ok) in [
            ("uwDataint1[uwSlot]=width;", true),
            ("uwDataint1[uwSlot]=height;", false),
            ("uwDataint1[uwSlot]=width;uwDataint1[uwSlot]=width;", false),
            ("uwDataint1[other]=width;", false),
        ] {
            assert_eq!(restored(&args, &lex(src).unwrap(), &original), ok)
        }
    }
}
