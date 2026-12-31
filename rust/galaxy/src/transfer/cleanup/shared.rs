//! A model may be published both to a cleanup array and to a parked
//! invocation. Keep the two identities separate from the array index:
//! a later invocation can replace that index while the first is asleep.
use super::{ident, once, transform, Range, Tree, LAST, SEND};
use std::collections::BTreeSet;

pub(super) const DETACH: &str = "UMSV63_Detach";
pub(super) type Change = (Range<usize>, String);
pub(super) struct Worker {
    pub owner: u32,
    pub changes: Vec<Change>,
    pub finish_refs: Vec<(usize, usize)>,
}

pub(super) fn signature(writes: usize, workers: &[Worker]) -> String {
    let mut result = writes.to_string();
    for worker in workers {
        result.push_str(&format!(":{}", worker.owner));
    }
    result
}

fn function(tree: &Tree, site: usize) -> Option<(usize, usize, u32)> {
    let w = tree.w;
    for start in (4..site).rev() {
        if w[start] != "{" || tree.pairs[start] <= site {
            continue;
        }
        if w[start - 4] == "bool" && w[start - 2..start] == ["(", ")"] {
            let owner = w[start - 3].strip_prefix("UMSW_Run")?.parse().ok()?;
            return Some((start + 1, tree.pairs[start], owner));
        }
    }
    None
}

// Require a single straight-line publication from a captured point recipe.
// Inspect every local and frame-column access in the enclosing worker, even
// ones outside the block containing the factory (early exits, other waits).
pub(super) fn worker(tree: &Tree, site: usize, end: usize) -> Option<Worker> {
    let w = tree.w;
    let [.., "[", index, "]"] = &w[site..end] else {
        return None;
    };
    index.parse::<usize>().ok()?;
    let (begin, limit, owner) = function(tree, site)?;
    let body = &w[begin..limit];
    let [factory, "(", model, ",", point, ")", ";", local, "=", LAST, "(", ")", ";"] =
        w.get(site.checked_sub(13)?..site)?
    else {
        return None;
    };
    if *factory != "UMSV47_libNtve_gf_CreateModelAtPoint"
        || ![model, point, local].iter().all(|v| ident(v))
        || site < begin + 14
        || !matches!(w[site - 14], ";" | "{")
    {
        return None;
    }
    let slot = w[site..end].concat();
    let mut allowed = vec![];
    let mut require = |code: String| -> Option<Range<usize>> {
        let r = once(body, &code).ok()?;
        let r = begin + r.start..begin + r.end;
        allowed.push(r.clone());
        Some(r)
    };
    require(format!("actor {local};"))?;
    require(format!("uwSlot=UMSW_Claim({owner});"))?;
    let load = require(format!("{local}=uwDataactor1[uwSlot];"))?;
    let publish = require(format!("{local}={LAST}();{slot}={LAST}();"))?;
    // The old resume stub also stores the local into this column. Only the
    // write after publication captures a live invocation for the next wait.
    let park = once(
        &w[publish.end..limit],
        &format!("uwDataactor1[uwSlot]={local};"),
    )
    .ok()?;
    let park = publish.end + park.start..publish.end + park.end;
    let mut changes = vec![];
    if !tree.packed {
        let resume=require(format!("if (uwDataactor1Saved[uwSlot] && {point}!=null) {{libNtve_gf_CreateModelAtPoint({model},{point}); {local}={LAST}(); uwDataactor1[uwSlot]={local};}}"))?;
        if resume.start < load.end || resume.end > publish.start {
            return None;
        }
        changes.push((resume, String::new()));
    }
    let mut finish_refs = vec![];
    let args = format!("{local},libNtve_gf_Destroy());");
    let finish = if tree.packed {
        let r = require(format!("{slot}=UMSV63_Finish({slot},{args}"))?;
        let second = r.start + (end - site) + 3;
        finish_refs.extend([
            (r.start, r.start + end - site),
            (second, second + end - site),
        ]);
        r
    } else {
        let r = require(format!("{SEND}({args}"))?;
        changes.push((r.clone(), format!("{slot}=UMSV63_Finish({slot},{args}")));
        r
    };
    if load.end > publish.start
        || publish.end > park.start
        || park.end > finish.start
        || !matches!(w[finish.start - 1], ";" | "{" | "}")
    {
        return None;
    }
    allowed.push(park.clone());
    let mut j = publish.end;
    while w.get(j) == Some(&SEND) {
        if w.get(j + 1..j + 4) != Some(&["(", *local, ","]) {
            return None;
        }
        let close = tree.pairs[j + 1];
        if close + 1 >= park.start || w[close + 1] != ";" || !transform(w.get(j + 4..close)?) {
            return None;
        }
        allowed.push(j..close + 2);
        j = close + 2;
    }
    for i in begin..limit {
        if !matches!(w[i], "uwDataactor1" | "uwDataactor1Saved") && w[i] != *local {
            continue;
        }
        if allowed.iter().any(|r| r.contains(&i)) {
            continue;
        }
        if i < publish.start
            && w.get(i..i + 7) == Some(&["uwDataactor1", "[", "uwSlot", "]", "=", "null", ";"])
        {
            continue;
        }
        return None;
    }
    Some(Worker {
        owner,
        changes,
        finish_refs,
    })
}

const FIELD: &str = "void UMSW_Fields(int i,string key,bool save) {";
const COLUMN: &str = r#"k=key+"actor1";
        if (save) { UMS_SaveBool(k,uwDataactor1[i]!=null); }
        else { uwDataactor1[i]=null; uwDataactor1Saved[i]=UMS_LoadBool(k); }"#;
const CHECK: &str =
    r#"if (!UMSW_ValidJoin(i,n,owner,step,UMS_LoadInt(k+"child"))) { return false; }"#;
const CLEAR: &str = r#"UMSV47_ActorSend(uwDataactor1[i],"Destroy Immediate");"#;

pub(super) fn hooks(tree: &Tree, owners: &BTreeSet<u32>) -> Result<Vec<Change>, String> {
    let w = tree.w;
    if owners.is_empty() {
        if w.contains(&"UMSV63_Owner") {
            return Err("Unreported shared model worker".into());
        }
        return Ok(vec![]);
    }
    let predicate = owners
        .iter()
        .map(|n| format!("owner=={n}"))
        .collect::<Vec<_>>()
        .join(" || ");
    let head = format!(
        "bool UMSV63_Owner(int owner) {{ return {predicate}; }}
void UMSV63_Field(int i,string key,bool save);
bool UMSV63_Check(string key);
actor UMSV63_Detach(actor value,string msg);
actor UMSV63_Finish(actor current,actor localEffect,string msg);
{FIELD}"
    );
    let column = COLUMN.replace(
        "if (save)",
        "if (UMSV63_Owner(uwOwner[i])) { UMSV63_Field(i,k,save); }\n        else if (save)",
    );
    let check=format!("{CHECK}\n        if (UMSV63_Owner(owner) && !UMSV63_Check(k+\"actor1\")) {{ return false; }}");
    let clear = format!("if (!UMSV63_Owner(uwOwner[i])) {{ {CLEAR} }}");
    let mut changes = vec![];
    for (old, new, scope) in [
        (FIELD, head, ""),
        (COLUMN, column, "UMSW_Fields"),
        (CHECK, check, "UMSW_Validate"),
        (CLEAR, clear, "UMSW_Load"),
    ] {
        let r = once(w, if tree.packed { &new } else { old })?;
        if !scope.is_empty() {
            let name = once(
                w,
                &format!(
                    "{} {scope}(",
                    if scope == "UMSW_Fields" {
                        "void"
                    } else {
                        "bool"
                    }
                ),
            )?;
            let start = tree.pairs[name.end - 1] + 1;
            if start >= r.start || tree.pairs[start] < r.end {
                return Err(format!("Misplaced shared model codec in {scope}"));
            }
        }
        changes.push((r, new));
    }
    if tree.packed {
        once(w, super::SHARED_CODE)?;
        for (symbol, count) in [
            ("UMSV63_Field", 3),
            ("UMSV63_Check", 3),
            ("UMSV63_Owner", 5),
            ("UMSV63_Finish", 2 + owners.len()),
        ] {
            if w.iter().filter(|v| **v == symbol).count() != count {
                return Err(format!("Unexpected use of {symbol}"));
            }
        }
        let install = once(w, "UMSW_Install();")?;
        for bind in [
            r#"UMSX_Bind(16,TriggerCreate("UMS_AutoCapture"));"#,
            r#"UMSX_Bind(19,TriggerCreate("UMS_AutoApply"));"#,
        ] {
            if once(w, bind)?.end > install.start {
                return Err("Actor journal must run before frame transfers".into());
            }
        }
    }
    Ok(changes)
}
