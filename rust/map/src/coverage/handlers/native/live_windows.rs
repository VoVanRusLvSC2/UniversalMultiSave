//! Report the author-side writers behind incomplete field transfers. A call
//! site identifies where to investigate, never permission to replay a factory.
//! Work only on rejected schedules or final verdicts, after ownership proofs.
use super::{Analysis, Module};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;
use ums_galaxy::{
    inventory::domains::root, tokens, transfer::registry::layout::declaration, Kind, Token,
};

#[derive(Default)]
struct Evidence {
    sites: usize,
    first: Option<String>,
    caller: Option<String>,
    event: Option<String>,
    after_wait: Option<String>,
    children: usize,
    retired: Option<String>,
    resets: usize,
    handlers: BTreeSet<String>,
    unresolved: BTreeSet<String>,
    parents: BTreeSet<String>,
    incomplete: bool,
}

type Families = BTreeMap<String, Evidence>;

fn targets(report: &str) -> Vec<(&str, &str, String)> {
    report
        .lines()
        .filter_map(|line| {
            let mut columns = line.splitn(4, '\t');
            let ("Partial", kind, path, detail) = (
                columns.next()?,
                columns.next()?,
                columns.next()?,
                columns.next()?,
            ) else {
                return None;
            };
            matches!(
                (kind, detail),
                ("Dialog", "Existing window") | ("Control", "Existing control")
            )
            .then(|| (kind, path, declaration(path)))
        })
        .collect()
}

// Recovery's compact index stores call spans but omits some assignment
// parents, notably EventDialogControl and custom helper results. Project the
// destination from adjacent tokens. Indices may themselves contain calls.
pub(super) fn destination(tokens: &[Token<'_>], mut end: usize) -> Option<String> {
    let mut parts = Vec::new();
    while end != 0 {
        end -= 1;
        if tokens[end].text == "]" {
            let mut depth = 1;
            while depth > 0 {
                end = end.checked_sub(1)?;
                match tokens[end].text {
                    "[" => depth -= 1,
                    "]" => depth += 1,
                    _ => {}
                }
            }
            parts.push("[]");
            continue;
        }
        if tokens[end].kind != Kind::Name {
            return None;
        }
        parts.push(tokens[end].text);
        if end == 0 || tokens[end - 1].text != "." {
            parts.reverse();
            return Some(parts.concat());
        }
        parts.push(".");
        end -= 1;
    }
    None
}

fn rows<'a>(tree: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    tree[key].as_array().into_iter().flatten()
}

fn names(row: &Value) -> impl Iterator<Item = String> + '_ {
    row.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
}

fn scan(file: &str, source: &str, tree: &Value, fields: &mut Families) -> Option<()> {
    if !tree["errors"].as_array()?.is_empty() {
        return None;
    }
    let calls = tree["calls"].as_array()?;
    let functions = tree["functions"].as_array()?;
    let ui = &tree["widgets"];
    let terms = tokens(source).collect::<Result<Vec<_>, _>>().ok()?;
    let location = |offset: usize, function: &str, name: &str| {
        let token = &terms[terms.binary_search_by_key(&offset, |t| t.start).ok()?];
        (token.text == name).then(|| format!("{file}:{} {function} -> {name}", token.line))
    };
    let mut direct = HashMap::new();
    for (i, t) in terms.iter().enumerate() {
        if t.text != "=" {
            continue;
        }
        let Some(rhs) = terms.get(i + 1) else {
            continue;
        };
        let Some(next) = terms.get(i + 2) else {
            continue;
        };
        if !matches!(next.text, "(" | ";") {
            continue;
        }
        let Some(path) = destination(&terms, i) else {
            continue;
        };
        if let Some(evidence) = fields.get_mut(&path) {
            if next.text == ";"
                && matches!(
                    rhs.text,
                    "c_invalidDialogId" | "c_invalidDialogControlId" | "0"
                )
            {
                evidence.resets += 1;
            } else if next.text == "(" {
                direct.insert(rhs.start, path);
            }
        }
    }

    // Prefer exact AST destinations. A getter may refer to a different
    // object after a yield, even if a constructor preceded the wait.
    let mut delayed = BTreeSet::new();
    for group in ["registrations", "directWidgets", "unprovenGetters"] {
        for row in rows(ui, group) {
            if let (Some(path), Some(pos)) = (row[0].as_str(), row[2].as_u64()) {
                if fields.contains_key(path) {
                    direct.insert(pos as usize, path.to_owned());
                    if row[3] == "Wait" {
                        delayed.insert(pos as usize);
                    }
                }
            }
        }
    }
    let mut callers = HashMap::new();
    for call in calls {
        callers.entry(call[3].as_str()?).or_insert(call);
    }
    for call in calls {
        let pos = call[0].as_u64()? as usize;
        let Some(field) = direct.get(&pos).and_then(|path| fields.get_mut(path)) else {
            continue;
        };
        // Reject getters in arithmetic or nested expressions. They are
        // reads, not necessarily the value assigned to this field.
        let end = call[1].as_u64()? as usize;
        let after = terms.partition_point(|t| t.start < end);
        if terms.get(after).is_none_or(|t| t.text != ";") {
            continue;
        }
        let name = call[3].as_str()?;
        let owner = functions.get(call[2].as_u64()? as usize)?[2].as_str()?;
        let site = location(pos, owner, name)?;
        field.sites += 1;
        if field.first.is_none() {
            // Report one direct call edge, without mistaking a possible
            // caller for proof of execution or startup dominance.
            field.caller = callers.get(owner).and_then(|r| {
                let caller = functions.get(r[2].as_u64()? as usize)?[2].as_str()?;
                location(r[0].as_u64()? as usize, caller, owner)
            });
        }
        field.first.get_or_insert_with(|| site.clone());
        if name == "EventDialogControl" {
            field.event.get_or_insert(site);
        } else if delayed.contains(&pos) {
            field.after_wait.get_or_insert(site);
        }
    }
    for row in rows(ui, "widgetOwners") {
        if row[1] == "Control" {
            if let Some(field) = row[0].as_str().and_then(|path| fields.get_mut(path)) {
                if let Some(parent) = row[2]
                    .as_str()
                    .filter(|s| !s.is_empty() && !s.starts_with(['#', '?']))
                {
                    field.parents.insert(parent.to_owned());
                }
            }
        }
    }
    for key in ["controlEffects", "windowEffects"] {
        for row in rows(ui, key) {
            if let Some(field) = row[0].as_str().and_then(|path| fields.get_mut(path)) {
                // Both projections place unclassified uses in column four.
                field.unresolved.extend(names(&row[4]));
                if key == "controlEffects" {
                    field.handlers.extend(names(&row[3]));
                }
            }
        }
    }
    for row in rows(ui, "widgetRetirements") {
        if let Some(field) = row[0].as_str().and_then(|path| fields.get_mut(path)) {
            let site = location(
                row[2].as_u64()? as usize,
                row[3].as_str()?,
                row[1].as_str()?,
            )?;
            field.retired.get_or_insert(site);
        }
    }
    for row in rows(ui, "unboundChildren") {
        if let Some(field) = row[0].as_str().and_then(|path| fields.get_mut(path)) {
            field.children += 1;
        }
    }
    Some(())
}

impl Evidence {
    fn explain(&self, kind: &str) -> String {
        let mut note = match &self.first {
            Some(first) if self.sites == 1 => format!("Candidate writer {first}."),
            Some(first) => format!(
                "Candidate writers found at {} sites. First {first}.",
                self.sites
            ),
            None => {
                "No direct writer located. Trace copies, aliases and library return values.".into()
            }
        };
        if let Some(site) = &self.caller {
            let _ = write!(note, " Possible caller {site}.");
        }
        if let Some(site) = &self.event {
            let _ = write!(
                note,
                " Rebind the clicked control to its event source at {site}."
            );
        }
        if let Some(site) = &self.after_wait {
            let _ = write!(
                note,
                " Getter follows Wait at {site}. Preserve the pre-wait constructor identity."
            );
        }
        if self.sites > 1 {
            note.push_str(" Track the publishing site and generation for each slot.");
        }
        if let Some(site) = &self.retired {
            let _ = write!(
                note,
                " Retirement at {site}. Reconcile live and saved generations."
            );
        }
        for (label, values) in [
            ("Check parent bindings", &self.parents),
            ("Rebind event handlers", &self.handlers),
            ("Trace unresolved uses", &self.unresolved),
        ] {
            if !values.is_empty() {
                let sample = values
                    .iter()
                    .take(3)
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = write!(note, " {label} {sample}.");
            }
        }
        if self.resets > 0 {
            let _ = write!(
                note,
                " {} sentinel assignment(s). Distinguish an empty slot from a retained object.",
                self.resets
            );
        }
        if self.children > 0 {
            let _ = write!(
                note,
                " Check {} unbound child site(s) and their draw order.",
                self.children
            );
        }
        if kind == "Dialog" {
            note.push_str(" Replay of a missing window and its child bindings is unproven.");
        } else if kind == "Control" {
            note.push_str(
                " Recovery of a missing control, its parent and event bindings is unproven.",
            );
        } else {
            note.push_str(match kind {
                "timer" | "TimerWindow" => {
                    " Check clock identity, start observations and retirement."
                }
                "trigger" => " Check startup ownership, event arguments and re-registration.",
                "bank" => " Check profile owners, aliases and values read by the active match.",
                "revealer" | "Objective" | "actor" => {
                    " Check generation, visibility, replacement and destruction."
                }
                _ => " Check aliases, external effects and the transfer owner.",
            });
        }
        if self.incomplete {
            note.push_str(" Incomplete source index.");
        }
        note.replace(['\n', '\r', '\t'], " ")
    }
}

fn evidence(module: &Module, ast: &mut Analysis<'_>, targets: &[(&str, &str, String)]) -> Families {
    if targets.is_empty() {
        return Families::new();
    }
    let mut fields: Families = targets
        .iter()
        .map(|(_, _, path)| (path.clone(), Evidence::default()))
        .collect();
    let roots: BTreeSet<_> = targets.iter().map(|(_, _, path)| root(path)).collect();
    // Use the entry before retention rewrites so HideDialog and generated
    // worker instructions are not reported as actions written by the author.
    let scripts = std::iter::once(("MapScript.galaxy", module.entry.source.as_str())).chain(
        module
            .linking
            .originals
            .iter()
            .map(|(name, body)| (name.as_str(), body.as_str())),
    );
    for (name, body) in scripts {
        if !body.contains('{') || !roots.iter().any(|r| body.contains(*r)) {
            continue;
        }
        let file = name.replace(['\n', '\r', '\t'], " ");
        let result = ast
            .project_tree(body)
            .ok()
            .and_then(|tree| scan(&file, body, &tree, &mut fields));
        if result.is_none() {
            for (path, evidence) in &mut fields {
                if body.contains(root(path)) {
                    evidence.incomplete = true;
                }
            }
        }
    }
    fields
}

pub(super) fn missing(
    module: &Module,
    ast: &mut Analysis<'_>,
    rejected: &[(String, String)],
) -> String {
    let rows = rejected
        .iter()
        .map(|(kind, path)| (kind.as_str(), path.as_str(), declaration(path)))
        .collect::<Vec<_>>();
    let fields = evidence(module, ast, &rows);
    rows.iter()
        .map(|(kind, path, key)| format!("{kind} {path} [{}]", fields[key].explain(kind)))
        .collect::<Vec<_>>()
        .join(" | ")
}

pub(super) fn explain(module: &Module, ast: &mut Analysis<'_>, review: &mut String) {
    let mut targets = targets(review);
    let existing = targets.len();
    targets.extend(review.lines().filter_map(|row| {
        let mut cols = row.splitn(4, '\t');
        let (status, kind, path, detail) = (cols.next()?, cols.next()?, cols.next()?, cols.next()?);
        if !matches!(status, "Partial" | "Unsupported" | "Blocked" | "Unknown")
            || (status == "Partial"
                && matches!(
                    (kind, detail),
                    ("Dialog", "Existing window") | ("Control", "Existing control")
                ))
            || path.is_empty()
            || kind.parse::<usize>().is_ok()
        {
            return None;
        }
        Some((kind, path, declaration(path)))
    }));
    let fields = evidence(module, ast, &targets);
    let mut notes = String::new();
    for (i, (kind, path, key)) in targets.into_iter().enumerate() {
        let detail = fields[&key].explain(kind);
        let tag = if i < existing {
            "ExistingWriter50"
        } else {
            "FieldWriter51"
        };
        let _ = writeln!(notes, "{tag}\t{kind}\t{path}\t{detail}");
    }
    review.push_str(&notes);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use ums_galaxy::transfer::lifecycle::field_counts;

    #[test]
    fn only_diagnose_existing_handles() {
        let review="Partial\tControl\tu[i0].choice\tExisting control\nSupported\tDialog\td\tExisting window\nPartial\tDialog\td2\tRecreate\n";
        assert_eq!(
            targets(review),
            vec![("Control", "u[i0].choice", "u[].choice".to_string())]
        );
        let before = field_counts(&review.lines().map(String::from).collect::<Vec<_>>()).unwrap();
        let mut report: Vec<_> = review.lines().map(String::from).collect();
        report.push("ExistingWriter50\tControl\tu[i0].choice\tMissing parent".into());
        assert_eq!(field_counts(&report).unwrap(), before);
    }

    #[test]
    fn clock_diagnosis_is_scoped_and_never_uses_a_comment_or_string() {
        let code = "// 🙂 gv_t=Fake();\nvoid Init(){gv_t=TimerCreate();}\nvoid Start(){Init();}";
        let pos = |text: &str| code[..code.rfind(text).unwrap()].chars().count();
        let at = pos("TimerCreate");
        let call = pos("Init()");
        let tree = json!({"errors":[],"functions":[[0,0,"Init"],[0,0,"Start"]],
            "calls":[[at,at+13,0,"TimerCreate",0],[call,call+6,1,"Init",0]]});
        let mut fields = Families::from([("gv_t".into(), Evidence::default())]);
        scan("MapScript.galaxy", code, &tree, &mut fields).unwrap();
        let note = fields["gv_t"].explain("timer");
        assert!(note.contains("MapScript.galaxy:2 Init -> TimerCreate"));
        assert!(note.contains("MapScript.galaxy:3 Start -> Init"));
        assert!(!note.contains("control") && !note.contains("Fake"));
    }

    #[test]
    fn event_alias_is_not_a_factory() {
        let code="// 🙂\nvoid OnClick(){\n u[ids[Seat()]].choice = EventDialogControl();\n u[1].choice=c_invalidDialogControlId;\n}";
        let start = code
            .split_once("EventDialogControl")
            .unwrap()
            .0
            .chars()
            .count();
        let tree = json!({"errors":[],"functions":[[10,100,"OnClick"]],
            "calls":[[start,start+20,0,"EventDialogControl",0]],
            "widgets":{"controlEffects":[["u[].choice",[],[],["OnClick"],["mixed:peer"]]],
                "widgetOwners":[["u[].choice","Control","u[].host"]]}});
        let mut fields = Families::from([("u[].choice".into(), Evidence::default())]);
        scan("Include.galaxy", code, &tree, &mut fields).unwrap();
        let row = fields["u[].choice"].explain("Control");
        assert!(row.contains("Include.galaxy:3 OnClick -> EventDialogControl"));
        assert!(row.contains("Rebind the clicked control"));
        assert!(row.contains("u[].host"));
        assert!(row.contains("mixed:peer"));
        assert!(row.contains("Rebind event handlers OnClick"));
        assert_eq!(fields["u[].choice"].resets, 1);
    }

    #[test]
    fn lookup_after_wait_keeps_lifecycle_risks() {
        let code = "void Setup(){ Wait(1.0,0); win=DialogLastCreated(); DialogDestroy(win); }";
        let start = code.find("DialogLastCreated").unwrap();
        let end = code.find("DialogDestroy").unwrap();
        let tree = json!({"errors":[],"functions":[[5,80,"Setup"]],"calls":[[start,start+19,0,"DialogLastCreated",0]],
            "widgets":{"unprovenGetters":[["win","Dialog",start,"Wait","DialogCreate"]],
            "widgetRetirements":[["win","DialogDestroy",end,"Setup"]],"unboundChildren":[["win","DialogControlCreate",0,"Setup"]]}});
        let mut fields = Families::from([("win".into(), Evidence::default())]);
        scan("MapScript.galaxy", code, &tree, &mut fields).unwrap();
        let result = fields["win"].explain("Dialog");
        assert!(result.contains("follows Wait"));
        assert!(result.contains("DialogDestroy"));
        assert!(result.contains("1 unbound child"));
        assert_eq!(fields["win"].sites, 1);
    }
}
