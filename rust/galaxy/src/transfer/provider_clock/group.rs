//! Ordered publications under a synchronous library entry. Binding uses
//! the native constructor, not the name of the variable or a Board receiver.
use super::{binding_key, function, ident, once, tokens, Tree, Words};
use crate::packed::positions;
use std::collections::BTreeMap;
pub const RUNTIME: &str = galaxy!("ProviderSeats131");
pub fn ordered(kind: &str, path: &str) -> String {
    format!("Supported\t{kind}\t{path}\tOrdered library entry. Retained sibling positions, phase, published identity and seat state checked before resume.")
}
pub fn guard(key: &str, caption: &str) -> String {
    format!(
        r#"if (umsp131{key}Fault==uxDialogEpoch || owned!=(umsp56{caption}Epoch==uxDialogEpoch) ||
        (owned && !UMSP56{caption}Valid()) ||
        (phase!=0 && ((UMS_LoadInt(key+"PW")==2)!=owned ||
        (UMS_LoadInt("{caption}caption56")>0)!=owned ||
        (owned && UMS_LoadInt(key+"PO")!=1+BoolToInt(uncertain))))) {{
        DataTableSetString(true,error,"Provider order mismatch "+key);
        return false;
    }}"#
    )
}
pub struct Member {
    pub path: String,
    pub kind: String,
    pub width: usize,
    parent: String,
    slots: Vec<usize>,
}
impl Member {
    pub fn name(&self) -> String {
        format!("UMSP131{}", binding_key(&self.path, &self.kind))
    }
    pub fn note(&self) -> String {
        format!(
            "Published131\t{}\t{}\t{}\t{}\t{}",
            self.kind,
            self.path,
            self.width,
            self.parent,
            self.slots
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(",")
        )
    }
    pub fn verdict(&self) -> String {
        format!("Supported\t{}\t{}\tOrdered dependency publication. Rebind the retained allocation, including vacant slots. Verify owner, layer, geometry and mapped seats.",self.kind,self.path)
    }
    pub fn code(&self) -> String {
        let control = self.kind == "Control";
        let identity = if !control {
            "parent==id".to_string()
        } else {
            let mut proof="DialogControlGetDialog(id)==parent && DialogControlGetType(id)==c_triggerControlTypeButton".to_owned();
            if !self.parent.is_empty() {
                proof += &format!(" && ({}==parent || {}<=0)", self.parent, self.parent);
            }
            proof
        };
        galaxy!("ProviderGroup131")
            .replace("@identity", &identity)
            .replace(
                "@parent",
                if control {
                    "DialogControlGetDialog(@field)"
                } else {
                    "@field"
                },
            )
            .replace("@field", &self.path)
            .replace("@size", &self.width.to_string())
            .replace(
                "@invalid",
                if control {
                    "c_invalidDialogControlId"
                } else {
                    "c_invalidDialogId"
                },
            )
            .replace("@control", if control { "true" } else { "false" })
            .replace("@key", &binding_key(&self.path, &self.kind))
    }
}
pub struct Publication {
    pub members: Vec<Member>,
    pub order: Vec<String>,
}
fn publications(tree: &Tree, entry: &str) -> Option<Vec<(usize, usize, String)>> {
    let w = tree.w;
    let r = function(tree, entry)?;
    let mut list = vec![];
    if w[r.clone()].contains(&"Wait") {
        return None;
    }
    for i in r {
        if w[i + 1] != "(" || !ident(w[i]) || w[tree.pairs[i + 1] + 1] != ";" {
            continue;
        }
        let Some(body) = function(tree, w[i]) else {
            continue;
        };
        if !w[body.clone()].contains(&"DialogCreate") {
            continue;
        }
        let mut depth = 0;
        let mut prev = None;
        for j in body.clone() {
            match w[j] {
                "Wait" | "DialogDestroyAll" | "DialogDestroy" | "return" => return None,
                "{" => depth += 1,
                "}" => depth -= 1,
                "DialogCreate" if depth == 0 => {
                    if let Some(start) = prev {
                        list.push((start, j, w[i].to_owned()));
                    }
                    prev = Some(j);
                }
                "DialogCreate" => return None,
                _ => (),
            }
        }
        list.push((prev?, body.end, w[i].to_owned()));
    }
    Some(list)
}
fn member(
    tree: &Tree,
    path: &str,
    kind: &str,
    width: usize,
    order: &[(usize, usize, String)],
) -> Option<Member> {
    let w = tree.w;
    let root = path.strip_suffix("[i0]").unwrap_or(path);
    if root.contains('[') || !(1..=64).contains(&width) || (path == root && width != 1) {
        return None;
    }
    let base = tokens(root).ok()?;
    let mut slots = vec![];
    let mut parent = None;
    let control = kind == "Control";
    for i in positions(w, &base) {
        let mut j = i + base.len();
        if path != root {
            if w.get(j) != Some(&"[") {
                continue;
            }
            j = tree.pairs[j] + 1;
        }
        if w.get(j) != Some(&"=")
            || w[j + 1] == "="
            || matches!(w[j + 1], "c_invalidDialogId" | "c_invalidDialogControlId")
        {
            continue;
        }
        if !w[j + 1..].starts_with(&[
            if control {
                "DialogControlLastCreated"
            } else {
                "DialogLastCreated"
            },
            "(",
            ")",
            ";",
        ]) {
            return None;
        }
        let (slot, (start, ..)) = order
            .iter()
            .enumerate()
            .find(|(_, (a, b, _))| *a < i && i < *b)?;
        if control {
            let at = (*start..i).rev().find(|&k| {
                w[k].starts_with("libNtve_gf_CreateDialogItem")
                    || w[k].starts_with("DialogControlCreate")
            })?;
            if w[at] != "libNtve_gf_CreateDialogItemButton" {
                return None;
            }
            let p = if w[at + 2..].starts_with(&["DialogLastCreated", "(", ")", ","]) {
                String::new()
            } else if ident(w[at + 2])
                && w[at + 3] == ","
                && w[*start..at]
                    .windows(6)
                    .any(|s| s == [w[at + 2], "=", "DialogLastCreated", "(", ")", ";"])
            {
                w[at + 2].to_owned()
            } else {
                return None;
            };
            if parent.replace(p.clone()).is_some_and(|old| old != p) {
                return None;
            }
        }
        slots.push(slot);
    }
    if slots.is_empty() || slots.iter().any(|k| *k != slots[0]) || path == root && slots.len() != 1
    {
        return None;
    }
    Some(Member {
        path: path.to_owned(),
        kind: kind.into(),
        width,
        parent: parent.unwrap_or_default(),
        slots,
    })
}
pub fn inspect(
    source: &str,
    entry: &str,
    count: usize,
    host: &str,
    caption: &str,
    fields: &BTreeMap<String, (String, usize)>,
) -> Option<Publication> {
    let w = tokens(source).ok()?;
    let tree = Tree::new(&w, false).ok()?;
    let order = publications(&tree, entry)?;
    if order.len() != count {
        return None;
    }
    let mut members = vec![];
    let mut hosts = 0;
    for (f, (ty, width)) in fields {
        if f == host || f == caption {
            let mut proof = tokens(f).ok()?;
            proof.extend([
                "=",
                if f == host {
                    "DialogLastCreated"
                } else {
                    "DialogControlLastCreated"
                },
                "(",
                ")",
                ";",
            ]);
            if order
                .iter()
                .filter(|(a, b, _)| positions(&w[*a..*b], &proof).count() == 1)
                .count()
                != 1
            {
                return None;
            }
            hosts += 1;
        } else if let Some(m) = member(&tree, f, ty, *width, &order) {
            members.push(m);
        }
    }
    if hosts != 2 || members.is_empty() {
        return None;
    }
    Some(Publication {
        members,
        order: order.into_iter().map(|(_, _, name)| name).collect(),
    })
}
pub(super) fn verify(w: Words, rows: &[String]) -> Result<(), String> {
    let mut count = 0;
    for row in rows.iter().filter_map(|s| s.strip_prefix("Published131\t")) {
        let [kind, path, n, parent, list] = row.split('\t').collect::<Vec<_>>()[..] else {
            return Err("Invalid library publication".into());
        };
        let m = Member {
            kind: kind.into(),
            path: path.into(),
            width: n.parse().map_err(|_| "Invalid publication size")?,
            parent: parent.into(),
            slots: list
                .split(',')
                .map(|s| s.parse().map_err(|_| "Invalid publication ordinal"))
                .collect::<Result<_, _>>()?,
        };
        if !rows.contains(&m.verdict()) {
            return Err("Lost provider verdict".into());
        }
        once(w, &m.code())?;
        once(w, &format!("{}Adopt();", m.name()))?;
        for stage in 0..4 {
            once(w, &format!("{}Window({stage})", m.name()))?;
        }
        count += 1;
    }
    if count > 0 {
        once(w, RUNTIME)?;
        let find = |kind: &str| {
            rows.iter()
                .find_map(|s| {
                    let p = s.split('\t').nth(2)?;
                    (s == &ordered(kind, p)).then_some(p)
                })
                .map(|p| binding_key(p, kind))
        };
        let host = find("Dialog").ok_or("Missing ordered dialog")?;
        let caption = find("Control").ok_or("Missing ordered caption")?;
        once(w, &guard(&host, &caption))?;
        once(w,&format!("if (umsp51{host}Epoch==epoch || umsp51{host}PeerEpoch==epoch) {{ umsp131{host}Fault=epoch; }}"))?;
    }
    Ok(())
}
