//! Match each active-seat receipt to its packed storage, alias owner and
//! transfer phases. Unoccupied slots still need per-key generation checks.
use super::{invalid, io, phases::stream};
use std::collections::{HashMap, HashSet};
use ums_galaxy::{
    keys::binding_key,
    presentation::{rewrite, Pass},
};

const STAGES: [&str; 6] = [
    "UMS_AutoRefresh",
    "UMS_AutoSave",
    "UMS_AutoCheckFields",
    "UMS_AutoPrepareFields",
    "UMSX_Prepare",
    "UMS_AutoRestore",
];
type Words<'a> = &'a [&'a str];

fn active(word: &str) -> bool {
    matches!(word, "UMSF51_CheckActiveWindow" | "UMSF51_ActiveChild")
        || word.starts_with("UMSF51_Lead")
        || word.starts_with("UMSF51_Kind")
}

fn functions<'a>(words: Words<'a>) -> io::Result<HashMap<&'a str, Words<'a>>> {
    let mut result = HashMap::new();
    for (i, header) in words.windows(3).enumerate() {
        let name = header[1];
        if header[2] != "("
            || !matches!(header[0], "int" | "bool" | "void")
            || !(active(name)
                || STAGES.contains(&name)
                || matches!(
                    name,
                    "UMSF49_SharedEdit"
                        | "UMSF49_SeatRecord"
                        | "UMSF49_VerifyWindow"
                        | "UMSF49_FixedSurface"
                        | "UMSF49_FixedCell"
                        | "UMSF50_Existing"
                        | "UMSF50_ExistingWindow"
                ))
        {
            continue;
        }
        let mut depth = 0usize;
        for (j, token) in words.iter().enumerate().skip(i + 3) {
            match *token {
                ";" if depth == 0 => break,
                "{" => depth += 1,
                "}" if depth == 1 => {
                    if result.insert(name, &words[i..=j]).is_some() {
                        return Err(invalid(format!("Duplicate active UI function {name}")));
                    }
                    break;
                }
                "}" => {
                    depth = depth
                        .checked_sub(1)
                        .ok_or_else(|| invalid("Invalid active UI function"))?
                }
                _ => {}
            }
        }
    }
    Ok(result)
}

fn helpers() -> io::Result<String> {
    let source = [
        include_str!("../../../../src/ums_scenario/galaxy/ExistingWidget50.galaxy"),
        include_str!("../../../../src/ums_scenario/galaxy/WindowGraph49.galaxy"),
        include_str!("../../../../src/ums_scenario/galaxy/FixedWindow49.galaxy"),
        include_str!("../../../../src/ums_scenario/galaxy/FixedCell49.galaxy"),
        include_str!("../../../../src/ums_scenario/galaxy/GraphControl49.galaxy"),
        include_str!("../../../../src/ums_scenario/galaxy/ActiveChild51.galaxy"),
    ]
    .join("\n");
    rewrite(&source, Pass::Table).map_err(invalid)
}

fn lead_function(lead: &str, window: &str, button: &str, seats: usize) -> String {
    format!("int {lead}() {{
        int seat=0; int first=-1;
        while(seat<{seats}) {{
            if({window}[seat]==c_invalidDialogId) {{
                if({button}[seat]!=c_invalidDialogControlId) {{return -1;}}
            }} else {{
                if({window}[seat]<=0 || {button}[seat]<=0) {{return -1;}}
                if(first<0) {{first=seat;}}
                if({window}[seat]!={window}[first] || {button}[seat]!={button}[first]) {{return -1;}}
            }}
            seat+=1;
        }}
        return first;
    }}
    int {lead}Owner() {{
        int first={lead}();
        if(first<0) {{return 0;}}
        return {window}[first];
    }}")
}

// The group width applies to the two aliases only. Each sparse child has
// its own declaration, which can extend well past the highest occupied slot.
fn widths<'a>(
    script: &'a str,
    fields: &HashSet<&str>,
) -> io::Result<HashMap<&'a str, Option<usize>>> {
    use ums_galaxy::{
        declarations::{declarations, Detail},
        integer::fold,
    };
    let mut constants = HashMap::new();
    let mut sizes = HashMap::new();
    for var in declarations(script).map_err(invalid)? {
        let eval = |expr: &[&str]| fold(expr, |key| constants.get(key).copied());
        match var.detail {
            Detail::Constant(expr) => {
                if let Some(value) = eval(&expr) {
                    constants.insert(var.name, value);
                }
            }
            Detail::Variable {
                kind: "int",
                dimensions,
            } if fields.contains(var.name) => {
                let bad = || invalid(format!("Invalid active UI declaration for {}", var.name));
                let size = match dimensions.as_slice() {
                    [] => None,
                    [axis] => Some(eval(axis).filter(|n| *n > 0).ok_or_else(bad)? as usize),
                    _ => return Err(bad()),
                };
                if sizes.insert(var.name, size).is_some() {
                    return Err(bad());
                }
            }
            _ => {}
        }
    }
    Ok(sizes)
}

fn selector(name: &str, slots: &str, width: Option<usize>) -> io::Result<String> {
    let mut cases = String::new();
    let mut last = None;
    let mut kind = None;
    for cell in slots.split(',') {
        let (index, ty) = cell
            .split_once('=')
            .ok_or_else(|| invalid("Invalid active slot"))?;
        let i = index
            .parse::<usize>()
            .map_err(|_| invalid("Invalid active index"))?;
        if i >= width.unwrap_or(1)
            || last.is_some_and(|p| p >= i)
            || kind.is_some_and(|k| k != ty)
            || !matches!(
                (width, ty),
                (None, "c_triggerControlTypeEditBox")
                    | (
                        Some(_),
                        "c_triggerControlTypeImage" | "c_triggerControlTypeCheckBox"
                    )
            )
        {
            return Err(invalid(format!("Invalid active slot {cell} for {name}")));
        }
        last = Some(i);
        kind = Some(ty);
        cases += &format!("if(index=={i}){{return {ty};}}");
    }
    Ok(format!("int {name}(int index){{{cases} return -1;}}"))
}

#[derive(Default)]
struct Plan {
    helpers: String,
    preflight: Vec<String>,
    parents: Vec<String>,
    stages: [Vec<String>; 6],
}

impl Plan {
    fn field(
        &mut self,
        field: &str,
        kind: &str,
        lead: &str,
        slots: &str,
        width: Option<usize>,
        track: bool,
    ) -> io::Result<()> {
        let key = binding_key(field, kind);
        let control = kind == "Control";
        let once = |op: String| {
            if slots.is_empty() {
                format!("if(i0=={lead}()){{{op}}}")
            } else {
                op
            }
        };
        let block = |op: String| match width {
            Some(n) => {
                format!(r#"i0=0;while(i0<{n}){{k="{key}"+"_"+IntToString(i0); {op} i0+=1;}}"#)
            }
            None => format!(r#"k="{key}"; {op}"#),
        };
        let slot = if slots.is_empty() {
            "c_triggerControlTypeButton".to_owned()
        } else {
            let name = format!("UMSF51_Kind{key}");
            self.helpers += &selector(&name, slots, width)?;
            format!("{name}({})", if width.is_some() { "i0" } else { "0" })
        };
        let track = if track && control {
            format!("UMSW_Track(k,{field});")
        } else {
            String::new()
        };
        let mut refresh = once(
            include_str!("../../../../src/ums_scenario/galaxy/RefreshUI.galaxy")
                .replace("@field", field)
                .replace("@kind", kind)
                .replace("@track", &track),
        );
        let existing = |phase, fail: &str| {
            format!("if(!UMSF50_Existing(k,{field},{control},{phase})){{{fail}}}")
        };
        let mut prepare = existing(2, "return;");
        if control {
            prepare += &once(format!("if({field}>0){{UMSX_Control(k,{field},false);}}"));
            self.stages[3].push(block(prepare));
        } else {
            refresh += &format!("UMSF50_ExistingWindow(k,{field},false);");
            self.preflight
                .push(block(format!("UMSF50_ExistingWindow(k,{field},true);")));
            self.parents.push(block(prepare));
            self.stages[5].push(block(once(format!(
                "if(!UMSF51_CheckActiveWindow(k,{field})){{return;}}"
            ))));
        }
        self.stages[0].push(block(refresh));
        for (phase, stage) in [(0, 1), (1, 2), (2, 4)] {
            let error = if phase == 2 {
                "UMS.VerifyError"
            } else {
                "UMS.Block"
            };
            let fail = if phase == 0 {
                "return;"
            } else {
                "return false;"
            };
            let mut gate = format!(
                r#"if({lead}()<0){{DataTableSetString(true,"{error}","Invalid active aliases "+k);{fail}}}"#
            );
            gate += &existing(phase, fail);
            if control {
                gate += &once(format!(
                    "if(!UMSF51_ActiveChild(k,{field},{lead}Owner(),{slot},{phase})){{{fail}}}"
                ));
                match phase {
                    0 => gate += &once(format!("if({field}>0){{UMSX_StockPosition47({field});UMSX_Control(k,{field},true);}}")),
                    2 => gate += &once(format!("UMSX_CheckStock47(k,{field});")),
                    _ => {}
                }
            } else if phase == 0 {
                gate += &once(format!(r#"UMS_SaveBool(k+"Live",{field}>0);"#));
            } else {
                gate += &once(format!(
                    "if(!UMSF49_FixedCell(k,{field},true,{})){{{fail}}}",
                    phase == 1
                ));
            }
            self.stages[stage].push(block(gate));
        }
        Ok(())
    }
}

pub(super) fn verify(script: &str, words: Words, rows: &[String]) -> io::Result<()> {
    let mut claims = Vec::new();
    let mut approved = HashSet::new();
    for row in rows {
        let cols = row.split('\t').collect::<Vec<_>>();
        match cols.as_slice() {
            ["ActiveGroup51", kind, path, window, button, seats, slots] => {
                claims.push((*kind, *path, *window, *button, *seats, *slots));
            }
            ["ActiveGroup51", ..] => return Err(invalid("Malformed active UI receipt")),
            ["Supported", kind, path, reason]
                if reason.starts_with("Startup active-player group.") =>
            {
                if !approved.insert((*kind, *path)) {
                    return Err(invalid("Duplicate active UI verdict"));
                }
            }
            _ => {}
        }
    }
    let count = |words: Words| words.iter().filter(|s| active(s)).count();
    let actual = count(words);
    if claims.is_empty() && approved.is_empty() && actual == 0 {
        return Ok(());
    }
    if claims.is_empty() || claims.len() != approved.len() {
        return Err(invalid("Unpaired active UI receipts"));
    }
    let mut plan = Plan {
        helpers: helpers()?,
        ..Plan::default()
    };
    let track = words.windows(2).any(|p| p == ["void", "UMSW_Track"]);
    let mut groups = HashMap::new();
    let names: HashSet<_> = claims
        .iter()
        .map(|(_, path, ..)| path.strip_suffix("[i0]").unwrap_or(path))
        .collect();
    let mut sizes = widths(script, &names)?;
    for (kind, path, window, button, n, slots) in claims {
        let bad = || invalid(format!("Invalid active UI evidence for {path}"));
        let seats = n.parse::<usize>().map_err(|_| bad())?;
        let base = path.strip_suffix("[i0]").unwrap_or(path);
        let size = sizes.remove(base).ok_or_else(bad)?;
        let alias = base == window || base == button;
        if !(17..=32).contains(&seats)
            || window == button
            || !approved.remove(&(kind, path))
            || size.is_some() != (path != base)
            || kind != if base == window { "Dialog" } else { "Control" }
            || alias != slots.is_empty()
            || alias && size != Some(seats)
        {
            return Err(bad());
        }
        if kind == "Control" {
            let stock = format!("StockPosition\tControl\t{path}");
            if rows.iter().filter(|s| **s == stock).count() != 1 {
                return Err(bad());
            }
        }
        let group = groups.entry((window, button, seats)).or_insert([false; 3]);
        group[if base == window {
            0
        } else if base == button {
            1
        } else {
            2
        }] = true;
        let lead = format!(
            "UMSF51_Lead{}",
            binding_key(&format!("{window}[i0]"), "Dialog")
        );
        if base == window {
            plan.helpers += &lead_function(&lead, window, button, seats);
        }
        plan.field(path, kind, &lead, slots, size, track)?;
    }
    if groups.values().any(|g| *g != [true; 3]) {
        return Err(invalid("Incomplete active UI group"));
    }
    let packed = functions(words)?;
    let helpers = stream(&plan.helpers)?;
    let mut expected = count(&helpers);
    for (name, body) in functions(&helpers)? {
        if packed.get(name) != Some(&body) {
            return Err(invalid(format!(
                "Missing or changed active UI helper {name}"
            )));
        }
    }

    // Preflight primes all windows before testing any child. Preparation
    // also runs parents first. Other phases preserve capture/report order.
    plan.stages[2].splice(..0, plan.preflight);
    plan.stages[3].splice(..0, plan.parents);
    for (stage, blocks) in STAGES.into_iter().zip(plan.stages) {
        let body = packed
            .get(stage)
            .ok_or_else(|| invalid(format!("Missing {stage}")))?;
        let body = body
            .iter()
            .map(
                |&s| match s.strip_prefix("umsLocal_").map(|v| v.trim_end_matches('_')) {
                    Some("k") => "k",
                    Some("i0") => "i0",
                    _ => s,
                },
            )
            .collect::<Vec<_>>();
        let mut tail = &body[..];
        let mut depth = 0;
        let mut ready = stage != "UMSX_Prepare";
        let mut checks = stage != "UMS_AutoCheckFields";
        for block in blocks {
            let part = stream(&block)?;
            let pos = tail
                .windows(part.len())
                .position(|w| w == part)
                .ok_or_else(|| {
                    invalid(format!(
                        "Missing or reordered active UI transfer in {stage}: {}",
                        block.chars().take(64).collect::<String>()
                    ))
                })?;
            for (i, &word) in tail[..pos].iter().enumerate() {
                if word == "{" {
                    depth += 1;
                    if depth == 2 && tail[..i].ends_with(&["if", "(", "runActions", ")"]) {
                        checks = true;
                    }
                } else if word == "}" {
                    depth -= 1;
                    if depth < 2 && stage == "UMS_AutoCheckFields" {
                        checks = false;
                    }
                } else if word == "UMSX_EndLayout" && depth == 1 {
                    ready = true;
                }
            }
            if !checks
                || !ready
                || depth != if stage == "UMS_AutoCheckFields" { 2 } else { 1 }
                || tail[..pos].iter().any(|s| names.contains(s))
            {
                return Err(invalid(format!(
                    "Unexpected active UI operation in {stage}"
                )));
            }
            tail = &tail[pos + part.len()..];
            expected += count(&part);
        }
        if tail.iter().any(|s| names.contains(s)) {
            return Err(invalid(format!(
                "Unexpected active UI operation in {stage}"
            )));
        }
    }
    if actual != expected {
        return Err(invalid("Unreported active UI helper or call"));
    }
    Ok(())
}

#[test]
fn active_aliases_require_the_same_owner_and_order_in_every_phase() {
    let lead = format!("UMSF51_Lead{}", binding_key("windows[i0]", "Dialog"));
    let mut plan = Plan {
        helpers: helpers().unwrap() + &lead_function(&lead, "windows", "buttons", 17),
        ..Plan::default()
    };
    let mut rows = Vec::new();
    for (kind, path, slots, width) in [
        ("Control", "buttons[i0]", "", Some(17)),
        ("Dialog", "windows[i0]", "", Some(17)),
        (
            "Control",
            "images[i0]",
            "1=c_triggerControlTypeImage,4=c_triggerControlTypeImage",
            Some(7),
        ),
        ("Control", "input", "0=c_triggerControlTypeEditBox", None),
    ] {
        plan.field(path, kind, &lead, slots, width, true).unwrap();
        rows.push(format!(
            "ActiveGroup51\t{kind}\t{path}\twindows\tbuttons\t17\t{slots}"
        ));
        rows.push(format!(
            "Supported\t{kind}\t{path}\tStartup active-player group. Test"
        ));
        if kind == "Control" {
            rows.push(format!("StockPosition\tControl\t{path}"));
        }
    }
    let mut script = String::from("const int N=16;int[N+1] windows;int[17] buttons;int[7] images;int input;void UMSW_Track(string key,int id){}");
    script += &plan.helpers;
    plan.stages[2].splice(..0, plan.preflight);
    plan.stages[3].splice(..0, plan.parents);
    for (name, blocks) in STAGES.into_iter().zip(plan.stages) {
        let body = blocks.join("\n");
        script+=&match name {
            "UMS_AutoCheckFields"=>format!("bool {name}(bool testConds,bool runActions){{if(runActions){{{body}}}return true;}}"),
            "UMSX_Prepare"=>format!("bool {name}(bool testConds,bool runActions){{UMSX_EndLayout();{body}return true;}}"),
            _=>format!("void {name}(){{string k;int i0;{body}}}"),
        };
    }
    let check = |s: &str, r: &[String]| verify(s, &stream(s).unwrap(), r);
    check(&script, &rows).unwrap();
    check(&script.replace("i0", "umsLocal_i0_"), &rows).unwrap();
    let key = binding_key("windows[i0]", "Dialog");
    for (from, to) in [
        (key.as_str(), "bad_key"),
        ("first=seat", "first=0"),
        ("<17", "<18"),
        ("int[7] images", "int[6] images"),
        ("index==4", "index==5"),
        ("i0==UMSF51_Lead", "i0!=UMSF51_Lead"),
        ("UMSF49_VerifyWindow(key,id)", "true"),
        ("UMSF49_FixedCell(key,id,true,false)", "true"),
        ("UMSF49_SharedEdit(key,id,phase==1)", "true"),
        ("UMSF51_CheckActiveWindow(k,windows[i0])", "true"),
        ("UMSX_CheckStock47(k,input);", ""),
        ("UMSW_Track(k,input);", ""),
        ("UMSF50_Existing(k,buttons[i0],true,0)", "true"),
        (
            "UMSX_Control(k,input,true);",
            "UMSX_Control(k,input,false);",
        ),
        ("if(runActions)", "if(false)"),
    ] {
        assert!(
            check(&script.replacen(from, to, 1), &rows).is_err(),
            "{from}"
        );
    }
    assert!(check(&script, &[]).is_err());
    assert!(check(&script, &rows[..rows.len() - 1]).is_err());
    rows.swap(0, 3);
    assert!(check(&script, &rows).is_err());
}
