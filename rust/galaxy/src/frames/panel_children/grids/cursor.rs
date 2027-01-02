//! Recover the sole anonymous label of a retained window across waits.
//! Only the worker that published this window can use its saved layer.
use super::super::variants::call_end;
use super::{shapes::Evidence, *};
use crate::keys::binding_key;

const HELPER: &str = galaxy!("LayerCursor102");
const LOCAL: &str = "umsRank102";
const CURSOR: &str = "DialogControlLastCreated";

pub(super) fn reserved(s: &str) -> bool {
    s.starts_with("UMSW102_") || s == LOCAL
}

fn start(w: Words, owner: &str) -> Option<usize> {
    single(positions(
        w,
        &[owner, "=", "DialogLastCreated", "(", ")", ";"],
    ))
}

fn uses(p: &Program<'_>, owner: &str, site: usize) -> Option<()> {
    let w = p.w;
    let mut declared = false;
    let mut init = false;
    for i in positions(w, &[owner]) {
        if i == site {
            continue;
        }
        if !declared && w[i.checked_sub(1)?] == "int" && w.get(i + 1) == Some(&";") {
            declared = true;
        } else if !init
            && w.get(i + 1..i + 4)? == ["=", "c_invalidDialogId", ";"]
            && matches!(
                w[shapes::enter(p, i)? + 1],
                "InitGlobals" | "umsSourceInitGlobals"
            )
        {
            init = true;
        } else if !(w.get(i + 1..i + 3)? == ["!=", "c_invalidDialogId"]
            || w[..i].ends_with(&["DialogDestroy", "("]) && w.get(i + 1..i + 3)? == [")", ";"])
        {
            return None;
        }
    }
    (declared && init).then_some(())
}

pub(super) fn analyze(p: &Program<'_>, owner: &str, raw: bool, packed: bool) -> Option<Evidence> {
    let w = p.w;
    let at = start(w, owner)?;
    if raw {
        uses(p, owner, at)?;
    }
    let create = p.pairs[at.checked_sub(2)?].checked_sub(1)?;
    if bare(w[create]) != "DialogCreate"
        || call_end(p, create)? + 1 != at
        || w.get(create + 2..at - 2)?.contains(&"(")
        || !matches!(w[create.checked_sub(1)?], "{" | ";" | "}")
    {
        return None;
    }
    let scope = shapes::enter(p, at)?;
    let open = p.pairs[scope + 2] + 1;
    let end = p.pairs[open];
    // The creation must dominate every wait. An enclosing branch or
    // loop could leave the invocation without a unique layer.
    if raw && (open + 1..create).any(|j| w[j] == "{" && p.pairs[j] > create) {
        return None;
    }
    let hides = super::retained(w, owner, raw, packed)?;
    let mut e = Evidence::default();
    let key = binding_key(owner, "Dialog");
    let mut label = at + 6;
    for expected in [
        "DialogSetImageVisible(DialogLastCreated(),false);",
        "DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);",
    ] {
        let v = tokens(expected).ok()?;
        if w.get(label..)?.starts_with(&v) {
            label += v.len();
        }
    }
    if bare(*w.get(label)?) != "libNtve_gf_CreateDialogItemLabel"
        || w.get(label + 2..label + 6)? != ["DialogLastCreated", "(", ")", ","]
    {
        return None;
    }
    sections::stock_args(p, label, 10)?;
    let semi = call_end(p, label)?;
    let style = semi + 1;
    if bare(*w.get(style)?) != "libNtve_gf_SetDialogItemStyle"
        || w.get(style + 2..style + 6)? != [CURSOR, "(", ")", ","]
    {
        return None;
    }
    let ready = call_end(p, style)?;
    if w[label + 6..ready].windows(2).any(|s| {
        s[1] == "("
            && identifier(s[0])
            && !matches!(
                bare(s[0]),
                "StringToText"
                    | "StringExternal"
                    | "IntToText"
                    | "ColorWithAlpha"
                    | "Color"
                    | "libNtve_gf_SetDialogItemStyle"
                    | "PlayerGroupAll"
                    | "DialogControlLastCreated"
            )
    }) {
        return None;
    }
    let wait = if raw { "Wait" } else { "UMSW_Park" };
    let first = positions(w.get(open..end)?, &[wait, "("]).next()? + open;
    if first <= ready {
        return None;
    }
    let mut updates = vec![];
    let mut after = false;
    let mut i = ready + 1;
    while i < end {
        let op = bare(w[i]);
        if matches!(
            op,
            "DialogCreate"
                | "DialogLastCreated"
                | "DialogDestroyAll"
                | "DialogControlDestroyAll"
                | "DialogControlLastCreated"
        ) || op.starts_with("DialogControlCreate")
            || op.starts_with("libNtve_gf_CreateDialogItem")
        {
            return None;
        }
        if matches!(
            op,
            "libNtve_gf_SetDialogItemText" | "Fade" | "DialogControlFadeTransparency"
        ) {
            let stop = call_end(p, i)?;
            let arg = i + 2;
            let name = format!(r#"UMSW102_Last("{key}",{LOCAL},DialogControlLastCreated())"#);
            let expr = if packed {
                tokens(&name).ok()?
            } else {
                vec![CURSOR, "(", ")"]
            };
            if !w.get(arg..stop)?.starts_with(&expr) || *w.get(arg + expr.len())? != "," {
                return None;
            }
            let tail = &w[arg + expr.len()..stop];
            if tail.windows(2).any(|s| {
                s[1] == "("
                    && identifier(s[0])
                    && !matches!(
                        s[0],
                        "StringToText" | "StringExternal" | "IntToText" | "PlayerGroupAll"
                    )
            }) {
                return None;
            }
            e.worker.push((arg, arg + expr.len(), name));
            after |= i > first;
            updates.push(if op == "libNtve_gf_SetDialogItemText" {
                'T'
            } else {
                'F'
            });
            i = stop;
        } else if packed && w[i] == "UMSW102_Spill" {
            i = call_end(p, i)?;
        }
        i += 1;
    }
    if !after {
        return None;
    }
    e.patterns.push(format!(
        "cursor:{hides}:{}:{}",
        positions(&w[open..end], &[wait, "("]).count(),
        updates.into_iter().collect::<String>()
    ));
    // The label is anonymous but its single site uses the layer bitmap.
    // Dense grids ("+") instead require zero bits.
    e.shapes.insert("L".into(), "A".into());
    e.edits
        .push((at + 5, format!(r#"UMSW95_Push("{key}",{owner});"#)));
    e.edits.push((
        semi,
        format!(r#"UMSW95_Add({owner},DialogControlLastCreated(),"L");"#),
    ));
    if raw {
        return Some(e);
    }
    let id = w[scope + 1]
        .strip_prefix("UMSW_Run")?
        .parse::<usize>()
        .ok()?;
    let claim = ["uwSlot", "=", "UMSW_Claim", "("];
    let claim = single(positions(&w[open..at], &claim))? + open;
    if *w.get(claim + 4)? != id.to_string() {
        return None;
    }
    let mut insert = |at: usize, code: String| -> Option<()> {
        if packed && !w.get(at..)?.starts_with(&tokens(&code).ok()?) {
            return None;
        }
        e.worker
            .push((at, at, format!("\n        {code}\n        ")));
        Some(())
    };
    insert(open + 1, format!("int {LOCAL};"))?;
    insert(
        call_end(p, claim + 2)? + 1,
        format!("{LOCAL}=UMSW102_Read(uwSlot);"),
    )?;
    insert(ready + 1, format!(r#"{LOCAL}=UMSW102_Begin("{key}");"#))?;
    for j in positions(&w[open..end], &[wait, "("]).map(|j| j + open) {
        if w.get(j - 2..j)? != ["uwSlot", "="] || *w.get(j + 2)? != id.to_string() {
            return None;
        }
        insert(
            call_end(p, j)? + 1,
            format!(r#"UMSW102_Spill(uwSlot,"{key}",{LOCAL},DialogControlLastCreated());"#),
        )?;
    }
    e.cursor = Some(id);
    Some(e)
}

fn hooks(p: &Program<'_>) -> Option<(usize, usize)> {
    let (_, fields) = p.body("UMSW_Fields")?;
    let (_, check) = p.body("UMSW_Validate")?;
    let find = |open: usize, code: &str| -> Option<usize> {
        let words = tokens(code).ok()?;
        let i = single(positions(p.w.get(open..p.pairs[open])?, &words))?;
        Some(open + i + words.len())
    };
    Some((
        find(fields, "{string k; int p; int mask;")?,
        // A retained label depends only on the owning worker. Leave the
        // frame ID boundary to invocation-specific window references.
        find(
            check,
            r#"owner=UMS_LoadInt(k+"owner");step=UMS_LoadInt(k+"step");"#,
        )
        .or_else(|| find(check, r#"current=UMS_LoadInt(k+"id");"#))?,
    ))
}

#[derive(Default)]
pub(super) struct Frames {
    ids: BTreeMap<usize, String>,
    count: usize,
}

fn count(code: &str) -> usize {
    tokens(code)
        .expect("generated cursor code")
        .into_iter()
        .filter(|s| reserved(s))
        .count()
}

impl Frames {
    pub fn record(&mut self, p: &Program<'_>, e: &Evidence, name: &str) -> bool {
        let Some(id) = e.cursor else { return true };
        if self.ids.contains_key(&id) || hooks(p).is_none() {
            return false;
        }
        self.ids.insert(id, binding_key(name, "Dialog"));
        self.count += e
            .worker
            .iter()
            .map(|(_, _, line)| count(line))
            .sum::<usize>();
        true
    }
    pub fn helper(&self) -> &'static str {
        if self.ids.is_empty() {
            ""
        } else {
            HELPER
        }
    }
    pub fn edits(&self, p: &Program<'_>) -> Vec<WorkerEdit> {
        if self.ids.is_empty() {
            return vec![];
        }
        let (fields, check) = hooks(p).expect("checked worker hooks");
        let mut io = String::new();
        let mut valid = String::new();
        for (id, key) in &self.ids {
            io +=
                &format!("if (uwOwner[i]=={id}) {{ UMSW102_Field(i,key,save,\"{key}\"); }}\n    ");
            valid += &format!(
                "if (owner=={id} && !UMSW102_Valid(k,\"{key}\")) {{ return false; }}\n        "
            );
        }
        vec![(fields, fields, io), (check, check, valid)]
    }
    pub fn verify(&self, p: &Program<'_>) -> Result<(), String> {
        let mut n = self.count;
        if !self.ids.is_empty() {
            n += count(HELPER);
            for (at, _, code) in self.edits(p) {
                if !p.w[at..].starts_with(&tokens(&code)?) {
                    return Err("Changed wait cursor transfer".into());
                }
                n += count(&code);
            }
        }
        if p.w.iter().filter(|s| reserved(s)).count() != n {
            return Err("Unmatched wait cursor operations".into());
        }
        Ok(())
    }
}
