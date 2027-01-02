//! A common last-control getter after a non-total if/else ladder is
//! safe only when every possible selector value reaches a constructor.
//! Check the source and the actual lowered, non-yielding worker ladder.
use super::*;

pub(super) const TAG: &str = "ChoiceLabel109";
const ACTIVE: &[&str] = &["if", "(", "uwPc", "==", "0", ")", "{"];
const OUTER: &[&str] = &["if", "(", "uwPc", "==", "0", "||", "false", ")", "{"];
const INNER: &[&str] = &[
    "if", "(", "false", "||", "(", "uwPc", "==", "0", "&&", "(", "(",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Label {
    pub(super) field: String,
    pub(super) owner: String,
    selector: String,
    cases: Vec<String>,
}

impl Label {
    pub(super) fn note(&self) -> String {
        format!(
            "{TAG}\tControl\t{}\t{}\t{}\t{}",
            self.field,
            self.owner,
            self.selector,
            self.cases.join(",")
        )
    }
    pub(super) fn call(&self, phase: u8) -> String {
        let field = &self.field;
        let owner = &self.owner;
        let kind = "c_triggerControlTypeLabel";
        if phase == 3 {
            return restore(field, owner, kind);
        }
        let parent = binding_key(owner, "Dialog");
        let value = if phase == 1 {
            format!(r#"UMS_LoadInt("{}")"#, binding_key(&self.selector, "int"))
        } else {
            self.selector.clone()
        };
        let valid = self
            .cases
            .iter()
            .map(|c| format!("{value}=={c}"))
            .collect::<Vec<_>>()
            .join(" || ");
        let fail = if phase == 0 {
            "return;"
        } else {
            "return false;"
        };
        format!(
            r#"if (!UMSF108_Item(k,{field},{owner},"{parent}",{kind},"",{field},({valid}),{phase})) {{ {fail} }}"#
        )
    }
}

fn take(w: Words, i: &mut usize, pattern: Words) -> Option<()> {
    if !w.get(*i..)?.starts_with(pattern) {
        return None;
    }
    *i += pattern.len();
    Some(())
}

fn ladder(p: &Program<'_>, at: usize, linked: bool) -> Option<Label> {
    let w = p.w;
    let field = w[at];
    let end = if linked {
        at.checked_sub(ACTIVE.len())?
    } else {
        at
    };
    if linked && w[end..at] != *ACTIVE {
        return None;
    }
    if w[end.checked_sub(1)?] != "}" {
        return None;
    }
    let brace = p.pairs[end - 1];
    let mut i = if linked {
        brace.checked_sub(OUTER.len() - 1)?
    } else {
        let otherwise = brace.checked_sub(1)?;
        if otherwise == 0 || w[otherwise] != "else" || w[otherwise - 1] != "}" {
            return None;
        }
        p.pairs[otherwise - 1].checked_sub(8)?
    };
    let mut selector = None;
    let mut owner = None;
    let mut cases = Vec::new();
    loop {
        if linked {
            take(w, &mut i, OUTER)?;
            take(w, &mut i, INNER)?;
        } else {
            take(w, &mut i, &["if", "(", "("])?;
        }
        let name = *w.get(i)?;
        if !identifier(name) || selector.get_or_insert(name) != &name {
            return None;
        }
        i += 1;
        take(w, &mut i, &["=="])?;
        let value = *w.get(i)?;
        if !identifier(value) || cases.iter().any(|c| c == value) {
            return None;
        }
        cases.push(value.to_string());
        i += 1;
        if linked {
            take(w, &mut i, &[")", ")", ")", ")", "{"])?;
            take(w, &mut i, ACTIVE)?;
        } else {
            take(w, &mut i, &[")", ")", "{"])?;
        }
        let ctor = *w.get(i)?;
        if (if linked { bare(ctor) } else { ctor }) != "libNtve_gf_CreateDialogItemLabel"
            || w.get(i + 3) != Some(&",")
        {
            return None;
        }
        let parent = w[i + 2];
        if w[i + 1] != "(" {
            return None;
        }
        if !identifier(parent) || owner.get_or_insert(parent) != &parent {
            return None;
        }
        sections::stock_args(p, i, 10)?;
        i = call_end(p, i)? + 1;
        if linked {
            // Recording a birth does not change Galaxy's last-created
            // cursor. Only accept the exact observer for this branch.
            if w.get(i) == Some(&"UMSO123_Add") {
                take(
                    w,
                    &mut i,
                    &[
                        "UMSO123_Add",
                        "(",
                        parent,
                        ",",
                        "DialogControlLastCreated",
                        "(",
                        ")",
                        ",",
                        "c_triggerControlTypeLabel",
                        ")",
                        ";",
                    ],
                )?;
            }
            take(w, &mut i, &["}"])?;
        }
        take(w, &mut i, &["}"])?;
        if w.get(i) != Some(&"else") {
            break;
        }
        take(w, &mut i, &["else", "{"])?;
    }
    let closing = cases.len() - 1 + if linked { cases.len() } else { 0 };
    if cases.len() < 2 || i + closing != end || !w[i..end].iter().all(|t| *t == "}") {
        return None;
    }
    Some(Label {
        field: field.into(),
        owner: owner?.into(),
        selector: selector?.into(),
        cases,
    })
}

fn prove(p: &Program<'_>, field: &str, linked: bool, packed: bool) -> Option<Label> {
    let w = p.w;
    let at = single(positions(
        w,
        &[field, "=", "DialogControlLastCreated", "(", ")", ";"],
    ))?;
    let label = ladder(p, at, linked)?;
    if linked && !w[shapes::enter(p, at)? + 1].starts_with("UMSW_Run") {
        return None;
    }
    factory::site(p, &label.owner, packed)?;
    if linked && !packed {
        return Some(label);
    }
    single(positions(w, &["int", field, ";"]))?;
    single(positions(w, &["int", &label.selector, ";"]))?;
    let mut values = BTreeSet::new();
    for case in &label.cases {
        let pos = single(positions(w, &["const", "int", case, "="]))?;
        if w.get(pos + 5) != Some(&";") || !values.insert(w[pos + 4].parse::<i32>().ok()?) {
            return None;
        }
    }
    let mut init = false;
    let mut restored = false;
    let selector = label.selector.as_str();
    let key = binding_key(selector, "int");
    for i in positions(w, &[selector, "="]) {
        if packed && w[i + 2..].starts_with(&["UMS_LoadInt", "(", "k", ")", ";"]) {
            if restored || !w[..i].ends_with(&["k", "=", &format!("\"{key}\""), ";"]) {
                return None;
            }
            restored = true;
        } else {
            if w.get(i + 3) != Some(&";") || !label.cases.iter().any(|c| c == w[i + 2]) {
                return None;
            }
            init |= w[shapes::enter(p, i)? + 1] == "InitGlobals";
        }
    }
    if !init || packed != restored {
        return None;
    }
    // The only extra selector use in the linked script is the native
    // integer capture. Reject compound writes and escaping references.
    for i in positions(w, &[selector]) {
        if packed
            && w.get(i.checked_sub(4)?..i)? == ["UMS_SaveInt", "(", "k", ","]
            && w.get(i + 1) == Some(&")")
        {
            continue;
        }
        if !matches!(*w.get(i + 1)?, "==" | "!=" | "=" | ";")
            || (w[i + 1] == ";" && w[i.checked_sub(1)?] != "int")
        {
            return None;
        }
    }
    if packed {
        check::once(w, &format!(r#"k="{key}";UMS_SaveInt(k,{selector});"#)).ok()?;
    } else {
        let mut cleared = false;
        for i in positions(w, &[field]) {
            if i == 0 || i + 1 >= w.len() {
                return None;
            }
            if i == at || w[i - 1] == "int" && w[i + 1] == ";" {
                continue;
            }
            if !cleared
                && w[i + 1..].starts_with(&["=", "c_invalidDialogControlId", ";"])
                && w[shapes::enter(p, i)? + 1] == "InitGlobals"
            {
                cleared = true;
                continue;
            }
            if i < 2
                || w[i - 1] != "("
                || w[i + 1] != ","
                || !matches!(
                    w[i - 2],
                    "libNtve_gf_SetDialogItemStyle"
                        | "DialogControlFadeTransparency"
                        | "DialogControlSetVisible"
                )
            {
                return None;
            }
            call_end(p, i - 2)?;
        }
        if !cleared {
            return None;
        }
    }
    Some(label)
}

pub(super) fn candidates(
    raw: &Program<'_>,
    owners: &BTreeSet<String>,
    sizes: &BTreeMap<String, usize>,
    ints: &BTreeSet<&str>,
) -> Vec<Label> {
    positions(raw.w, &["}"])
        .filter_map(|i| {
            let field = *raw.w.get(i + 1)?;
            if sizes.get(field) != Some(&0)
                || !raw.w.get(i + 2..)?.starts_with(&[
                    "=",
                    "DialogControlLastCreated",
                    "(",
                    ")",
                    ";",
                ])
            {
                return None;
            }
            let label = prove(raw, field, false, false)?;
            (owners.contains(&label.owner) && ints.contains(label.selector.as_str()))
                .then_some(label)
        })
        .collect()
}

pub(super) fn matches_worker(p: &Program<'_>, label: &Label) -> bool {
    prove(p, &label.field, true, false).as_ref() == Some(label)
}

pub(super) fn verify(p: &Program<'_>, rows: &[String]) -> Result<usize, String> {
    let mut total = 0;
    let mut seen = BTreeSet::new();
    for line in rows.iter().filter(|l| l.split('\t').next() == Some(TAG)) {
        let field = line.split('\t').nth(2).ok_or("Missing conditional label")?;
        let label = prove(p, field, true, true)
            .ok_or_else(|| format!("Changed conditional label {field}"))?;
        if !seen.insert(field)
            || label.note() != *line
            || !rows
                .iter()
                .any(|r| r.starts_with(&format!("Supported\tControl\t{field}\tConditional label.")))
        {
            return Err(format!("Invalid conditional label {field}"));
        }
        let key = binding_key(field, "Control");
        for phase in 0..4 {
            let code = format!(r#"k="{key}";{}"#, label.call(phase));
            check::once(p.w, &code)?;
            total += tokens(&code)?.iter().filter(|s| reserved(s)).count();
        }
    }
    Ok(total)
}
