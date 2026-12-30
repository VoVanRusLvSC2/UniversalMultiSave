//! A public scalar can name an image on several unrelated panels. Give its
//! first panel a private, persistent handle and bank the publication choice
//! as an ordinary bool. Never save a second copy of the native ID.
use super::{fingerprint, input, invalid, name, strings, Failure, Panels, Source, Value};
use std::collections::BTreeSet;

pub(crate) struct Split {
    pub body: String,
    pub routes: Vec<(String, String, String)>,
    owners: Vec<(String, Vec<String>)>,
}

impl Split {
    /// AST spans prove that reads and writes can be routed. They do not prove
    /// that an image can be restored. Require the existing factory and event
    /// analyses to accept every projected member before emitting the rewrite.
    pub fn complete(&self, panels: &Panels) -> bool {
        let p = &panels.registered;
        self.owners.iter().all(|(host, children)| {
            p.subscriptions.windows.contains_key(host)
                && p.members.get(host).is_some_and(|group| {
                    group.len() == children.len()
                        && children.iter().all(|child| group.contains(child))
                })
                && p.factories
                    .code
                    .iter()
                    .any(|(id, (owner, _))| id == host && owner.is_empty())
                && children.iter().all(|child| {
                    p.subscriptions
                        .origins
                        .get(child)
                        .is_some_and(|(kind, _, _)| {
                            kind == "c_triggerControlTypeImage" || kind == "Image"
                        })
                        && !p.subscriptions.bindings.contains_key(child)
                        && p.factories
                            .code
                            .iter()
                            .any(|(id, (owner, _))| id == child && owner == host)
                })
        })
    }
}

pub(crate) fn project(
    source: &str,
    w: &Value,
    others: &[String],
) -> Result<Option<Split>, Failure> {
    let Some(groups) = w["reusedImages"].as_array().filter(|g| !g.is_empty()) else {
        return Ok(None);
    };
    if others.iter().any(|s| {
        s.contains("TriggerAddEventDialogControl") || s.contains("c_invalidDialogControlId")
    }) {
        return Ok(None);
    }
    let text = Source::new(source, &input(source.into()));
    let mut edits = vec![];
    let mut owners = vec![];
    let mut routes = vec![];
    let mut taken = BTreeSet::new();
    let external = |id: &str| others.iter().any(|s| s.contains(id));
    for row in groups {
        let parent = name(&row[0])?;
        let mut members = strings(&row[2])?;
        if external(&parent) || members.iter().any(|s| external(s)) {
            continue;
        }
        let activate = text.at(&row[1])?;
        let mut before_visible = String::new();
        let slots = row[3]
            .as_array()
            .ok_or_else(|| invalid("Invalid shared image slots"))?;
        for slot in slots {
            let id = name(&slot[0])?;
            let key = fingerprint(&format!("{parent}.{id}"));
            let image = format!("gv_umsImage50_{key}");
            let active = format!("gv_umsActive50_{key}");
            if !taken.insert(id.clone())
                || [image.as_str(), active.as_str()]
                    .iter()
                    .any(|s| external(s) || source.contains(*s))
            {
                return Ok(None);
            }
            let Some(member) = members.iter_mut().find(|m| **m == id) else {
                return Ok(None);
            };
            *member = image.clone();
            routes.push((id.clone(), image.clone(), active.clone()));
            let decl = text.at(&slot[1])?;
            let a = text.at(&slot[2])?;
            let b = text.at(&slot[3])?;
            if !text.after(decl) || text.span(a, b)? != id || b > activate {
                return Ok(None);
            }
            edits.push((decl, decl, format!("\nint {image};\nbool {active};")));
            edits.push((a, b, image.clone()));
            // The straight-line factory has no reads of this slot. Publish
            // only after it, so factory replay never changes the selector.
            before_visible.push_str(&format!("{active} = true; "));
            for write in slot[4]
                .as_array()
                .ok_or_else(|| invalid("Invalid image writes"))?
            {
                let at = text.at(write)?;
                if !text.after(at) {
                    return Ok(None);
                }
                edits.push((at, at, format!(" {active} = false;")));
            }
            for read in slot[5]
                .as_array()
                .ok_or_else(|| invalid("Invalid image reads"))?
            {
                let start = text.at(&read[0])?;
                let end = text.at(&read[1])?;
                let a = text.at(&read[2])?;
                let b = text.at(&read[3])?;
                if !text.after(end) || text.span(a, b)? != id {
                    return Ok(None);
                }
                let call = text.span(start, end)?;
                let alias = format!("{}{image}{}", text.span(start, a)?, text.span(b, end)?);
                edits.push((
                    start,
                    end,
                    format!("if ({active}) {{ {alias} }} else {{ {call} }}"),
                ));
            }
        }
        edits.push((activate, activate, before_visible));
        owners.push((parent, members));
    }
    if owners.is_empty() {
        return Ok(None);
    }
    Ok(Some(Split {
        body: text.apply(edits)?,
        routes,
        owners,
    }))
}
