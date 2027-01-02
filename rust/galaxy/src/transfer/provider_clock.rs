//! Bind a periodic private frame to its actual provider label, timer,
//! dispatch interval and independent callback. No provider code is run
//! during restoration. UI stacking remains a separate window verdict.
use super::handles::{ident, once, Tree};
use crate::{
    frames::registrations::patch,
    keys::binding_key,
    packed::{tokens, Words},
};
use std::{collections::BTreeMap, ops::Range};

const TAG: &str = "ProviderTick116\ttrigger\t";
pub mod group;
pub mod sheets;
const CAPTURE: &str = "UMSW_Fields(i,k,true);";
const VALIDATE: &str =
    r#"if (!UMSW_ValidJoin(i,n,owner,step,UMS_LoadInt(k+"child"))) {return false;}"#;
const LOAD: &str = "UMSW_Fields(i,k,false);";
const SITES: [(&str, &str); 3] = [
    ("UMSW_Save", CAPTURE),
    ("UMSW_Validate", VALIDATE),
    ("UMSW_Load", LOAD),
];

struct Tick {
    path: String,
    owner: u32,
    timer: String,
    period: String,
    label: String,
    target: String,
    callback: String,
}

fn function(tree: &Tree, name: &str) -> Option<Range<usize>> {
    let w = tree.w;
    let mut found = w.windows(3).enumerate().filter(|(i, a)| {
        matches!(a[0], "bool" | "void")
            && a[1] == name
            && a[2] == "("
            && w.get(tree.pairs[i + 2] + 1) == Some(&"{")
    });
    let (at, _) = found.next()?;
    let open = tree.pairs[at + 2] + 1;
    found.next().is_none().then_some(open + 1..tree.pairs[open])
}
fn supported<'a>(rows: &'a [String], kind: &str, path: &str) -> Option<&'a str> {
    let prefix = format!("Supported\t{kind}\t{path}\t");
    let mut matches = rows.iter().filter_map(|s| s.strip_prefix(&prefix));
    let reason = matches.next()?;
    matches.next().is_none().then_some(reason)
}

impl Tick {
    fn inspect(tree: &Tree, rows: &[String], path: &str, owner: u32) -> Option<Self> {
        if !ident(path) || owner == 0 {
            return None;
        }
        let w = tree.w;
        let worker = format!("UMSW_Run{owner}");
        let body = &w[function(tree, &worker)?];
        let entry = format!("UMSW_LibraryEntry{owner}");
        once(w,&format!("bool {entry}(bool testConds,bool runActions){{if(!runActions){{return true;}} return {worker}();}}")).ok()?;
        let pos = body
            .iter()
            .position(|&s| s == "UMSX_libNtve_gf_SetDialogItemText")?;
        let ["(", root, ".", field, ",", "TextTimeFormat", "(", "StringToText", "(", pattern, ")", ",", "FixedToInt", "(", "UMSX_TimerGetElapsed", "(", timer, ")", ")", ")", ",", "PlayerGroupAll", "(", ")", ")", ";", counter, "=", ..] =
            body.get(pos + 1..)?
        else {
            return None;
        };
        let m = body.iter().position(|&s| s == "ModI")?;
        let ["(", current, ",", period, ")", "==", "0", ")", "&&", "(", "TriggerIsEnabled", "(", target, ")", ..] =
            body.get(m + 1..)?
        else {
            return None;
        };
        let p = body.iter().position(|&s| s == "UMSW_Park")?;
        let ["uwDelay", "=", delay, ";", "uwSlot", "="] = body.get(p.checked_sub(6)?..p)? else {
            return None;
        };
        if current != counter
            || !pattern.starts_with('"')
            || !delay.parse::<f64>().is_ok_and(|v| v > 0.0 && v.is_finite())
            || ![root, field, timer, counter, period, target]
                .iter()
                .all(|v| ident(v))
            || [timer, period, target].iter().any(|&&v| {
                v == *counter
                    || matches!(
                        v,
                        "i" | "k"
                            | "step"
                            | "owner"
                            | "n"
                            | "current"
                            | "previous"
                            | "destination"
                            | "lastId"
                            | "left"
                            | "save"
                    )
            })
        {
            return None;
        }
        let label = format!("{root}.{field}");
        let callback = supported(rows, "trigger", target)?
            .strip_prefix("Single startup binding ")?
            .split_once(", no subscriptions.")?
            .0;
        if !ident(callback)
            || !supported(rows, "timer", timer)?.starts_with("Single startup timer.")
            || supported(rows, "int", period)? != "Native field transfer"
        {
            return None;
        }
        // All executable statements must match, including the branch that
        // skips dispatch when a saved sleep completes. Only source operands
        // and the frame number vary.
        let expected = format!(
            r#"int uwSlot; int uwParent; int uwPc; fixed uwDelay; int {counter};
        if (UMS_IsLoading() || UMSX_Held()) {{return true;}}
        uwSlot=UMSW_Claim({owner}); uwParent=UMSW_Parent(uwMap[{owner}],uwSlot);
        if (uwSlot>0) {{
            uwPc=uwStep[uwSlot]; uwDelay=uwDeadline[uwSlot];
            uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;
            {counter}=uwDataint1[uwSlot];
            if (!UMSW_Sleep(uwSlot,uwDelay)) {{ return true; }}
        }} else {{ uwPc=0; }}
        if (uwPc==0 || (uwPc>=1 && uwPc<=1)) {{
            while ((uwPc>=1 && uwPc<=1) || (uwPc==0 && (true))) {{
                if (uwPc==0) {{
                    UMSX_libNtve_gf_SetDialogItemText({label},TextTimeFormat(StringToText({pattern}),FixedToInt(UMSX_TimerGetElapsed({timer}))),PlayerGroupAll());
                    {counter}=({counter}+1);
                }}
                if (uwPc==0 || false) {{
                    if (false || (uwPc==0 && ((ModI({counter},{period})==0) && (TriggerIsEnabled({target})==true)))) {{
                        if (uwPc==0) {{TriggerExecute({target},true,false);}}
                    }}
                }}
                if (uwPc==1) {{uwPc=0;}}
                else if (uwPc==0) {{
                    uwDelay={delay}; uwSlot=UMSW_Park({owner},1,uwDelay,uwMap[{owner}]);
                    if (uwSlot>0) {{uwParentId[uwSlot]=uwParent;}}
                    if (uwSlot>0) {{uwDataint1[uwSlot]={counter};}}
                    if (!UMSW_Sleep(uwSlot,uwDelay)) {{return true;}}
                }}
            }}
        }}
        if (uwPc==0) {{return true;}} return true;"#
        );
        if body != tokens(&expected).ok()? {
            return None;
        }
        let columns = &w[function(tree, "UMSW_Fields")?];
        once(columns,r#"k=key+"int1"; if(save){UMS_SaveInt(k,uwDataint1[i]);}else{uwDataint1[i]=UMS_LoadInt(k);}"#).ok()?;
        let check = format!(
            r#"if(uwOwner[i]=={owner} && (({target}==null || TriggerGetFunction({target})!="{callback}")"#
        );
        let at = once(columns, &check).ok()?.start;
        let open = at + 1;
        let guard = tree.pairs[function(tree, "UMSW_Fields")?.start + open]
            - function(tree, "UMSW_Fields")?.start;
        let header = columns.get(at..guard)?;
        once(header,&format!(r#"uwMap[{owner}]==null || uwTrigger[i]!=uwMap[{owner}] || TriggerGetFunction(uwMap[{owner}])!="{entry}""#)).ok()?;
        once(header, &format!("{path}==uwMap[{owner}]")).ok()?;
        Some(Self {
            path: path.into(),
            owner,
            timer: (*timer).into(),
            period: (*period).into(),
            label,
            target: (*target).into(),
            callback: callback.into(),
        })
    }
    fn receipt(&self) -> String {
        let Self {
            path,
            owner,
            timer,
            period,
            label,
            target,
            callback,
        } = self;
        format!("{TAG}{path}\t{owner}\t{timer}\t{period}\t{label}\t{target}\t{callback}")
    }
    fn verdict(&self) -> String {
        format!("Supported\ttrigger\t{}\tPrivate clock frame {}. Resume site, tick counter, live caption, timer and guarded callback {} checked. Layer order audited separately.",self.path,self.owner,self.target)
    }
    fn guards(&self) -> [String; 3] {
        let Self {
            owner,
            timer,
            period,
            label,
            target,
            callback,
            ..
        } = self;
        let text = binding_key(label, "Control");
        let time = binding_key(timer, "timer");
        let interval = binding_key(period, "int");
        let live = format!(
            r#"uwStep[i]!=1 || uwReal[i] || uwDataint1[i]<1 || {period}<=0 || {timer}==null || !UMSP56{text}Valid() || {target}==null || TriggerGetFunction({target})!="{callback}""#
        );
        [
            format!(
                r#"if(uwOwner[i]=={owner} && ({live})){{ DataTableSetString(true,"UMS.Block","Missing clock input 116 "+k); }}"#
            ),
            format!(
                r#"if(owner=={owner} && (step!=1 || UMS_LoadBool(k+"rt") || UMS_LoadInt(k+"int1")<1 ||
                libA55E0401_gf_GuiGet("I"+k+"int1")!=IntToString(UMS_LoadInt(k+"int1")) ||
                UMS_LoadInt("{interval}")<=0 || UMS_LoadInt("{time}")!=1 || UMS_LoadInt("{text}caption56")<=0)){{
                DataTableSetString(true,"UMS.Block","Invalid clock frame 116 "+k); return false;
            }}"#
            ),
            format!(
                r#"if(uwOwner[i]=={owner} && ({live} || uwDataint1[i]!=UMS_LoadInt(k+"int1") || {period}!=UMS_LoadInt("{interval}"))){{
                DataTableSetString(true,"UMS.VerifyError","Clock frame mismatch 116 "+k); uwOwner[i]=0;
            }}"#
            ),
        ]
    }
}

fn sites(tree: &Tree) -> Option<Vec<usize>> {
    SITES
        .iter()
        .map(|(name, fragment)| {
            let r = function(tree, name)?;
            let at = once(tree.w, fragment).ok()?;
            (r.start <= at.start && at.end <= r.end).then_some(at.end)
        })
        .collect()
}

fn guards(ticks: &[Tick]) -> [String; 3] {
    let mut result = [String::new(), String::new(), String::new()];
    for tick in ticks {
        for (code, part) in result.iter_mut().zip(tick.guards()) {
            code.push('\n');
            code.push_str(&part);
        }
    }
    result
}

pub fn install(
    script: &mut String,
    rows: &mut Vec<String>,
    captions: &BTreeMap<String, String>,
) -> Result<(), String> {
    if captions.is_empty() || !script.contains("UMSX_TimerGetElapsed") {
        return Ok(());
    }
    let items = crate::tokens(script)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let w = items.iter().map(|t| t.text).collect::<Vec<_>>();
    let tree = Tree::new(&w, false)?;
    let Some(offsets) = sites(&tree) else {
        return Ok(());
    };
    let mut ticks = vec![];
    let mut positions = vec![];
    for (i, row) in rows.iter().enumerate() {
        let Some((path, detail)) = row
            .strip_prefix("Partial\ttrigger\t")
            .and_then(|s| s.split_once('\t'))
        else {
            continue;
        };
        let Some(id) = detail
            .strip_prefix("Private frame ")
            .and_then(|s| s.split_once(" captures the wait and locals."))
            .and_then(|(n, _)| n.parse().ok())
        else {
            continue;
        };
        let Some(tick) = Tick::inspect(&tree, rows, path, id) else {
            continue;
        };
        let symbol = format!("UMSP56{}", binding_key(&tick.label, "Control"));
        if captions.get(&tick.label) != Some(&symbol) {
            continue;
        }
        ticks.push(tick);
        positions.push(i);
    }
    if ticks.is_empty() {
        return Ok(());
    }
    let edits = offsets
        .into_iter()
        .zip(guards(&ticks))
        .map(|(end, code)| {
            let at = items[end - 1].end;
            (at, at, code)
        })
        .collect();
    *script = patch(script, edits)?;
    for (i, tick) in positions.into_iter().zip(ticks) {
        rows[i] = tick.verdict();
        rows.push(tick.receipt());
    }
    Ok(())
}

pub fn verify(words: Words, rows: &[String]) -> Result<(), String> {
    group::verify(words, rows)?;
    sheets::verify(words, rows)?;
    let claims = rows
        .iter()
        .filter(|s| s.starts_with(TAG))
        .collect::<Vec<_>>();
    let markers = words
        .iter()
        .filter(|&&s| {
            matches!(
                s,
                r#""Missing clock input 116 ""#
                    | r#""Invalid clock frame 116 ""#
                    | r#""Clock frame mismatch 116 ""#
            )
        })
        .count();
    let verdicts = rows
        .iter()
        .filter(|r| r.starts_with("Supported\ttrigger\t") && r.contains("\tPrivate clock frame "))
        .count();
    if markers != claims.len() * 3 || verdicts != claims.len() {
        return Err("Unreported clock frame".into());
    }
    if claims.is_empty() {
        return Ok(());
    }
    let tree = Tree::new(words, true)?;
    let mut ticks = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for row in claims {
        let mut cols = row[TAG.len()..].split('\t');
        let path = cols.next().ok_or("Missing clock handle")?;
        let owner = cols
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or("Missing clock owner")?;
        let tick = Tick::inspect(&tree, rows, path, owner)
            .ok_or_else(|| format!("Clock worker changed {path}"))?;
        if !seen.insert(owner) || tick.receipt() != *row || !rows.contains(&tick.verdict()) {
            return Err(format!("Conflicting clock claim {path}"));
        }
        let symbol = format!("UMSP56{}", binding_key(&tick.label, "Control"));
        let valid =
            function(&tree, &format!("{symbol}Valid")).ok_or("Missing provider label guard")?;
        once(&words[valid], &format!("{}!=id", tick.label))?;
        for phase in 0..4 {
            once(words, &format!("{symbol}Window({phase})"))?;
        }
        let period = binding_key(&tick.period, "int");
        let timer = binding_key(&tick.timer, "timer");
        once(
            words,
            &format!(r#"k="{period}";UMS_SaveInt(k,{});"#, tick.period),
        )?;
        once(
            words,
            &format!(r#"k="{period}";{}=UMS_LoadInt(k);"#, tick.period),
        )?;
        once(
            words,
            &format!(r#"k="{timer}";UMSX_Timer(k,{},true);"#, tick.timer),
        )?;
        once(words, &format!("UMSX_Timer(k,{},false);", tick.timer))?;
        ticks.push(tick);
    }
    let offsets = sites(&tree).ok_or("Missing clock transfer sites")?;
    for (start, code) in offsets.into_iter().zip(guards(&ticks)) {
        let expected = tokens(&code)?;
        if words.get(start..start + expected.len()) != Some(expected.as_slice()) {
            return Err("Clock phase guard changed".into());
        }
    }
    let install = once(words, "UMSW_Install();")?;
    for slot in [
        r#"UMSX_Bind(16,TriggerCreate("UMS_AutoCapture"));"#,
        r#"UMSX_Bind(19,TriggerCreate("UMS_AutoApply"));"#,
    ] {
        if once(words, slot)?.end > install.start {
            return Err("Clock frame precedes its field transfers".into());
        }
    }
    Ok(())
}
