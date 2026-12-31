//! A delayed "hide if still mine" depends on the thread-local dialog cursor.
//! Persist its relation to the published cell. A stale cursor must stay stale
//! even after another worker has replaced that cell and the pool is compacted.
use crate::{
    calls::Syntax,
    source::ScalarText,
    templates::{render, sections},
    transfer::{pipeline::Field, registry::layout::declaration},
    Kind,
};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

static PARTS: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| sections(galaxy!("WaitDialogCursor")));

fn unique(words: &[&str], pattern: &[&str]) -> Option<usize> {
    let mut hits = words
        .windows(pattern.len())
        .enumerate()
        .filter(|(_, w)| *w == pattern);
    let at = hits.next()?.0;
    hits.next().is_none().then_some(at)
}

fn publications(tree: &Value) -> HashSet<&str> {
    let mut result = HashSet::new();
    if tree["errors"].as_array().is_none_or(|v| !v.is_empty()) {
        return result;
    }
    let sites: HashSet<_> = tree["calls"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c[3] == "DialogLastCreated" && c[4] == 0)
        .filter_map(|c| c[0].as_u64())
        .collect();
    let mut seen: HashMap<&str, HashSet<u64>> = HashMap::new();
    for key in ["assignmentAxes", "unprovenGetters"] {
        for row in tree["widgets"][key].as_array().into_iter().flatten() {
            if let (Some(path), Some(offset)) = (row[0].as_str(), row[2].as_u64()) {
                seen.entry(path).or_default().insert(offset);
            }
        }
    }
    for (path, set) in seen {
        if set.len() == 1 && set.is_subset(&sites) {
            result.insert(path);
        }
    }
    result
}

struct Site {
    guard: usize,
    after_guard: usize,
    live_bounds: String,
    hide: usize,
    park: usize,
    cell: String,
    parked: String,
    bounds: String,
}

// Match only a direct lvalue with integer spills in both directions. Never
// replay calls in an index or guess whether an expression has side effects.
fn site(w: &[&str], owner: &str, f: &Field) -> Option<Site> {
    let mut parks = w.iter().enumerate().filter(|(_, n)| **n == "UMSW_Park");
    let park = parks.next()?.0;
    if parks.next().is_some() || w.get(park + 1..park + 6)? != ["(", owner, ",", "1", ","] {
        return None;
    }
    let sleeps: Vec<_> = w
        .iter()
        .enumerate()
        .filter_map(|(i, &s)| (s == "UMSW_Sleep").then_some(i))
        .collect();
    let [resume, sleep] = sleeps.as_slice() else {
        return None;
    };
    if *resume >= park || *sleep <= park {
        return None;
    }
    let mut getters = w[*sleep..]
        .iter()
        .enumerate()
        .filter_map(|(i, &s)| (s == "DialogLastCreated").then_some(i + sleep));
    let compare = getters.next()?;
    let hide = getters.next()?;
    if getters.next().is_some()
        || w.get(compare..hide)?
            != [
                "DialogLastCreated",
                "(",
                ")",
                ")",
                ")",
                ")",
                ")",
                "{",
                "if",
                "(",
                "uwPc",
                "==",
                "0",
                ")",
                "{",
                "UMSL47_HideDialog",
                "(",
            ]
        || w.get(hide + 1..hide + 5)? != ["(", ")", ")", ";"]
    {
        return None;
    }
    let shape = Syntax::parse(&f.path).ok()?;
    let guard = compare.checked_sub(shape.items.len() + 1)?;
    if guard <= *sleep
        || w[compare - 1] != "=="
        || w.get(guard.checked_sub(11)?..guard)?
            != [
                "if", "(", "false", "||", "(", "uwPc", "==", "0", "&&", "(", "(",
            ]
    {
        return None;
    }
    let mut parked = String::new();
    let mut bounds = String::new();
    let mut live_bounds = String::new();
    let mut axes = f.axes.iter();
    for (j, t) in shape.items.iter().enumerate() {
        let local = w[guard + j];
        if j > 0 && shape.items[j - 1].text == "[" {
            let (axis, limit) = axes.next()?;
            if axis != t.text
                || limit.parse::<i32>().ok()? <= 0
                || !limit.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            let init = unique(&w[..*resume], &["int", local, ";"])?;
            let restore = unique(&w[init..*resume], &[local, "="])? + init;
            let col = w[restore + 2];
            let spill = col.strip_prefix("uwDataint")?;
            if spill.is_empty()
                || !spill.bytes().all(|b| b.is_ascii_digit())
                || w.get(restore + 3..restore + 7)? != ["[", "uwSlot", "]", ";"]
            {
                return None;
            }
            unique(
                &w[park..*sleep],
                &[col, "[", "uwSlot", "]", "=", local, ";"],
            )?;
            bounds.push_str(&render(
                PARTS["bounds"],
                &[("spill", spill), ("limit", limit)],
            ));
            live_bounds.push_str(&render(
                PARTS["liveBounds"],
                &[("col", col), ("limit", limit)],
            ));
            parked.push_str(&format!("{col}[i]"));
        } else {
            if local != t.text || !(t.kind == Kind::Name || matches!(local, "." | "[" | "]")) {
                return None;
            }
            parked.push_str(local);
        }
    }
    if axes.next().is_some() {
        return None;
    }
    let lhs = &w[guard..compare - 1];
    let write = unique(&w[*resume..park], lhs)? + resume;
    if w.get(write + lhs.len()..write + lhs.len() + 5)? != ["=", "DialogLastCreated", "(", ")", ";"]
    {
        return None;
    }
    // Fresh execution captures the cursor after all constructors and spills.
    // The resumed path skips this park block and uses only the load receipt.
    if w.get(sleep.checked_sub(3)?..*sleep)? != ["if", "(", "!"] {
        return None;
    }
    Some(Site {
        guard,
        after_guard: compare + 3,
        live_bounds,
        hide,
        park: sleep - 3,
        cell: lhs.concat(),
        parked,
        bounds,
    })
}

pub fn install(
    script: &mut String,
    tree: &Value,
    fields: &[&Field],
) -> Result<Vec<String>, String> {
    let pubs = publications(tree);
    let candidates: Vec<_> = fields
        .iter()
        .filter(|f| pubs.contains(declaration(&f.path).as_str()))
        .collect();
    if candidates.is_empty() {
        return Ok(vec![]);
    }
    let syntax = Syntax::parse(script)?;
    let tokens = &syntax.items;
    let words: Vec<_> = tokens.iter().map(|t| t.text).collect();
    let mut edits = vec![];
    let mut receipts = vec![];
    let mut save = String::new();
    let mut load = String::new();
    let mut validate = String::new();
    for (i, sig) in words.windows(5).enumerate() {
        let ["bool", worker, "(", ")", "{"] = sig else {
            continue;
        };
        let Some(owner) = worker
            .strip_prefix("UMSW_Run")
            .filter(|o| o.parse::<u32>().is_ok_and(|n| n > 0))
        else {
            continue;
        };
        let start = i + 5;
        let w = &words[start..syntax.closes[i + 4]];
        if !w.windows(2).any(|p| p == ["==", "DialogLastCreated"]) {
            continue;
        }
        for f in &candidates {
            let Some(s) = site(w, owner, f) else { continue };
            let args = [
                ("owner", owner),
                ("cell", s.parked.as_str()),
                ("bounds", s.bounds.as_str()),
                ("liveBounds", s.live_bounds.as_str()),
            ];
            save.push('\n');
            save.push_str(&render(PARTS["save"], &args));
            load.push('\n');
            load.push_str(&render(PARTS["load"], &args));
            validate.push('\n');
            validate.push_str(&render(PARTS["validate"], &args));
            edits.push((
                start + s.park,
                start + s.park,
                format!("{}\n        ", PARTS["park"]),
            ));
            edits.push((
                start + s.guard,
                start + s.after_guard,
                render(PARTS["guard"], &[("cell", &s.cell)]),
            ));
            edits.push((start + s.hide, start + s.hide + 3, s.cell));
            receipts.push(format!("{owner} {} {} {}", f.path, s.parked, s.bounds));
        }
    }
    if receipts.is_empty() {
        return Ok(receipts);
    }
    let index = |p: &[&str]| {
        unique(&words, p)
            .ok_or_else(|| format!("Missing or ambiguous dialog cursor boundary {p:?}"))
    };
    let owner = index(&["]", "uwOwner", ";"])?;
    let slots = words
        .get(..owner)
        .and_then(|w| w.last())
        .ok_or("Missing dialog pool size")?;
    if slots.parse::<usize>().is_err() {
        return Err("Invalid wait pool size".into());
    }
    let helper = index(&["bool", "UMSW_Validate", "(", "bool"])?;
    edits.push((
        helper,
        helper,
        format!("{}\n", render(PARTS["helpers"], &[("slots", slots)])),
    ));
    for (pattern, code) in [
        (
            &[
                "current",
                "=",
                "UMS_LoadInt",
                "(",
                "k",
                "+",
                "\"id\"",
                ")",
                ";",
            ][..],
            validate,
        ),
        (
            &["UMSW_Fields", "(", "i", ",", "k", ",", "true", ")", ";"][..],
            save,
        ),
        (
            &["UMSW_Fields", "(", "i", ",", "k", ",", "false", ")", ";"][..],
            load,
        ),
    ] {
        let after = index(pattern)? + pattern.len();
        // Insert just after the semicolon, retaining whitespace and comments.
        edits.push((after, after, format!("{code}\n")));
    }
    edits.sort_unstable();
    let text = ScalarText::new(script);
    let mut out = String::with_capacity(script.len());
    let mut last = 0;
    for (i, j, body) in edits {
        let a = tokens.get(i).ok_or("Missing wait hook terminator")?.start;
        if a < last {
            return Err("Overlapping dialog cursor edits".into());
        }
        out.push_str(text.slice(last, a));
        out.push_str(&body);
        last = if i == j { a } else { tokens[j - 1].end };
    }
    out.push_str(&script[text.byte(last)..]);
    *script = out;
    Ok(receipts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FRAME: &str = r#"
int[513] uwOwner;
bool UMSW_Validate(bool a,bool b) { current=UMS_LoadInt(k+"id"); return true; }
void Save(){UMSW_Fields(i,k,true);}
void Load(){UMSW_Fields(i,k,false);}
bool UMSW_Run83(){
    int p; int n;
    if(uwSlot>0){
        p=uwDataint3[uwSlot]; n=uwDataint1[uwSlot];
        if (!UMSW_Sleep(uwSlot,uwDelay)){ return true; }
    }
    if(uwPc==0){
        Print("雪 DialogLastCreated()");
        gv_ui[p].popups[n]=DialogLastCreated();
    }
    if(uwPc==1){uwPc=0;}
    else if(uwPc==0){
        uwSlot=UMSW_Park(83,1,delay,t);
        if(uwSlot>0){uwDataint3[uwSlot]=p; uwDataint1[uwSlot]=n;}
        if(!UMSW_Sleep(uwSlot,uwDelay)){ return true; }
    }
    if(false || (uwPc==0 && ((gv_ui[p].popups[n]==DialogLastCreated())))){
        if(uwPc==0){UMSL47_HideDialog(DialogLastCreated()); Release(p,n);}
    }
    return true;
}"#;

    fn patch(s: &mut String, extra: bool) -> Result<Vec<String>, String> {
        let mut tree = json!({"errors":[],"calls":[[44,63,0,"DialogLastCreated",0]],
            "widgets":{"unprovenGetters":[["gv_ui[].popups[]","Dialog",44]]}});
        if extra {
            tree["widgets"]["assignmentAxes"] = json!([["gv_ui[].popups[]", null, 122]]);
        }
        let field = Field {
            kind: "Dialog".into(),
            path: "gv_ui[i0].popups[i1]".into(),
            axes: vec![("i0".into(), "17".into()), ("i1".into(), "5".into())],
        };
        install(s, &tree, &[&field])
    }

    #[test]
    fn cursor_is_portable_and_separate_from_engine_id() {
        let mut s = FRAME.to_string();
        let receipts = patch(&mut s, false).unwrap();
        assert_eq!(receipts.len(), 1);
        assert!(s.contains("int[513] uwDialog70;"));
        assert!(s.contains("uwDataint1[i]>=5"));
        assert!(s.contains("UMSW70_Owns(i,gv_ui[uwDataint3[i]].popups[uwDataint1[i]])"));
        assert!(s.contains("UMSW70_Owns(uwSlot,gv_ui[p].popups[n])"));
        assert!(s.contains("UMSL47_HideDialog(gv_ui[p].popups[n]); Release(p,n);"));
        assert!(s.contains("UMSW70_Pin(i,gv_ui[uwDataint3[i]].popups[uwDataint1[i]]);"));
        assert!(s.contains("UMSW70_Pin(i,0);"));
        assert!(s.contains("UMS_LoadInt(k+\"int3\")>=17"));
        assert!(s.contains("UMS_LoadInt(k+\"int1\")>=5"));
        assert!(s.contains("雪 DialogLastCreated()"));
        assert!(!s.contains("@"));
        assert_eq!(s.matches("UMS_SaveInt(").count(), 2);
        assert!(!s.contains("UMS_SaveInt(k+\"dialog70\",uw"));
        Syntax::parse(&s).unwrap();
    }

    #[test]
    fn ambiguous_publications_spills_and_effectful_indices_leave_worker_unchanged() {
        for (mut script, extra) in [
            (FRAME.to_string(), true),
            (FRAME.replace("p=uwDataint3", "p=uwDataint4"), false),
            (FRAME.replace("[n]", "[Next()]"), false),
            (FRAME.replace("83,1", "83,2"), false),
            (
                FRAME
                    .replace("gv_ui[p].popups[n]=", "gv_ui[p].popups[0]=")
                    .replacen("popups[0]==", "popups[n]==", 1),
                false,
            ),
        ] {
            let before = script.clone();
            assert!(patch(&mut script, extra).unwrap().is_empty());
            assert_eq!(script, before);
        }
        let mut broken = FRAME.replace("UMSW_Fields(i,k,true);", "");
        assert!(patch(&mut broken, false).is_err());
        assert!(!broken.contains("UMSW70_Pin"));
    }
}
