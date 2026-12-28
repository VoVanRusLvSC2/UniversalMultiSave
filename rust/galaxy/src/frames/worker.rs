//! Resolve generated calls on the syntax tree. A quoted method name in
//! dialogue must not install a join, reserve an alias or change a wait.
use super::{any_of, Worker, HOOKS};
use crate::{calls::Syntax, Kind};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Routes {
    pub joins: Vec<String>,
    pub returning: Vec<String>,
    pub aliases: Vec<String>,
    pub reject: Vec<String>,
    pub entries: Vec<String>,
}

fn alias(tree: &Syntax<'_>, start: usize, var: &str) -> Option<String> {
    let ts = &tree.items;
    let token = |i: usize| ts.get(i).map_or("", |t| t.text);
    if ts.get(start)?.kind != Kind::Name {
        return None;
    }
    let mut i = start + 1;
    for expected in ["[", "udIndex", "[", var, "]", "]"] {
        if token(i) != expected {
            return None;
        }
        i += 1;
    }
    let mut path = format!("{}[udIndex[i]]", token(start));
    while token(i) == "." && ts.get(i + 1)?.kind == Kind::Name {
        path.push('.');
        path.push_str(token(i + 1));
        i += 2;
    }
    for expected in ["=", "udWindow", "[", var, "]"] {
        if token(i) != expected {
            return None;
        }
        i += 1;
    }
    Some(path)
}

fn insert(body: &str, edits: Vec<(usize, String)>) -> Result<String, String> {
    if edits.is_empty() {
        return Ok(body.to_owned());
    }
    let mut output = String::with_capacity(body.len());
    let mut chars = body.chars();
    let mut prev = 0;
    for (offset, code) in edits {
        let width = offset.checked_sub(prev).ok_or("Overlapping frame edits")?;
        output.extend(chars.by_ref().take(width));
        // A continuation stays at the depth of its own Park call.
        if let Some(statement) = code.strip_prefix('\n') {
            let line = output.rsplit('\n').next().unwrap();
            let start = output.len() - line.len();
            let width = line.len() - line.trim_start_matches([' ', '\t']).len();
            output.push('\n');
            output.extend_from_within(start..start + width);
            output.push_str(statement);
        } else {
            output.push_str(&code);
        }
        prev = offset;
    }
    output.push_str(chars.as_str());
    Ok(output)
}

impl Routes {
    pub fn add(&mut self, worker: &Worker, join: bool) -> Result<(), String> {
        let (owner, name, body, _, _) = worker;
        if !join && !body.contains("TriggerWaitForTrigger") && !body.contains("UMSD_Bind(") {
            self.entries.push(body.clone());
            return Ok(());
        }
        let tree = Syntax::parse(body)?;
        let ts = &tree.items;
        let token = |i: usize| ts.get(i).map_or("", |t| t.text);
        let mut step = None;
        let mut events = BTreeSet::new();
        let mut edits = vec![];
        let mut returns = false;
        for call in tree.calls("") {
            let arg = call.index + 2;
            match call.name {
                "TriggerWaitForTrigger" if ts[arg].kind == Kind::Name && token(arg + 1) == "," => {
                    events.insert(token(arg));
                }
                "UMSD_Bind" if token(call.after) == ";" && token(arg + 1) == "," => {
                    let path = alias(&tree, call.after + 1, token(arg))
                        .ok_or_else(|| format!("Missing countdown alias for worker {owner}"))?;
                    let number = self.aliases.len() + 1;
                    self.aliases.push(
                        galaxy!("CountdownAlias")
                            .replace("@number", &number.to_string())
                            .replace("@path", &path),
                    );
                    edits.push((ts[call.after - 1].start, format!(",{number}")));
                }
                "UMSW_Park"
                    if join
                        && call.index >= 2
                        && token(call.index - 2) == "uwSlot"
                        && token(call.index - 1) == "=" =>
                {
                    if token(call.after) != ";" || token(arg + 1) != "," {
                        return Err(format!("Invalid park in worker {owner}"));
                    }
                    step = Some(
                        token(arg + 2)
                            .parse::<u32>()
                            .map_err(|_| format!("Invalid step in worker {owner}"))?,
                    );
                    edits.push((
                        ts[call.after].end,
                        "\nif (uwSlot>0) { uwParentId[uwSlot]=uwParent; }".to_owned(),
                    ));
                }
                "UMSW_Call" if join && token(arg) == "uwSlot" => {
                    let step = step
                        .take()
                        .ok_or_else(|| format!("Missing park before join in worker {owner}"))?;
                    self.joins.push(format!("(owner=={owner} && step=={step})"));
                }
                "UMSW_ReturnBool" if join && token(arg) == "uwParent" => returns = true,
                _ => (),
            }
        }
        for handle in events {
            self.reject.push(
                HOOKS["waiter"]
                    .replace("$owner", &owner.to_string())
                    .replace("$handle", handle),
            );
        }
        let mut entry = insert(body, edits)?;
        if join {
            if returns {
                self.returning.push(format!("child=={owner}"));
            }
            let claim = format!("    uwSlot=UMSW_Claim({owner});");
            entry = entry
                .replacen("    int uwSlot;", "    int uwSlot;\n    int uwParent;", 1)
                .replacen(
                    &claim,
                    &format!("{claim}\n    uwParent=UMSW_Parent({name},uwSlot);"),
                    1,
                );
        }
        self.entries.push(entry);
        Ok(())
    }
    pub fn join_module(&self) -> String {
        let bools = if self.returning.is_empty() {
            String::from("false")
        } else {
            any_of(self.returning.clone())
        };
        galaxy!("WaitJoin")
            .replace("@joinSteps", &any_of(self.joins.clone()))
            .replace("@booleanChildren", &bools)
    }
}

/// Move only the compiler's leading argument cells ahead of all worker
/// functions, so mutual calls see the same declarations in either order.
pub(super) fn take_arguments(worker: &mut Worker, lines: &mut Vec<String>) {
    let mut used = 0;
    for line in worker.2.split_inclusive('\n') {
        let Some((kind, slot)) = line
            .strip_suffix(";\n")
            .and_then(|s| s.split_once(" uwArg"))
        else {
            break;
        };
        let Some((number, index)) = slot.split_once('_') else {
            break;
        };
        if kind.is_empty()
            || !kind.chars().all(crate::word)
            || ![number, index]
                .iter()
                .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        {
            break;
        }
        lines.push(line.to_owned());
        used += line.len();
    }
    worker.2.drain(..used);
}
