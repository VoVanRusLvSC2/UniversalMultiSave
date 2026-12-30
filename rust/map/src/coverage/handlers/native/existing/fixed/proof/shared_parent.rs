//! A field naming two dialogs cannot itself be a stable child owner.
//! Identify the actual parent publication by startup order. Restrict this
//! route to direct, full, literal slot sets and non-overlapping native shapes.
use super::super::StaticChild;
use super::{declaration, offset, rows, Index, Names, Value};
use std::collections::{BTreeMap, BTreeSet};

mod grid;

#[cfg(test)]
mod tests;

const BUTTON: &str = "c_triggerControlTypeButton";
const LABEL: &str = "c_triggerControlTypeLabel";

impl Index<'_> {
    pub(super) fn sentinel(&self, site: usize, imports: &Names) -> Option<Vec<usize>> {
        let f = self.containing(site)?;
        let name = f[2].as_str()?;
        let mut callers = self.calls.iter().filter(|(_, r)| r[3] == name);
        let (&pos, call) = callers.next()?;
        if callers.next().is_some()
            || call[4] != 0
            || imports.contains(name)
            || self.terms.iter().enumerate().any(|(i, t)| {
                t.text == name
                    && self.terms[i].start != pos
                    && !(i > 0 && self.at(i - 1) == "void" && self.at(i + 1) == "(")
            })
        {
            return None;
        }
        self.ancestry(self.position(pos)?, imports)
    }

    fn sites(
        &self,
        family: &str,
        invalid: &str,
        imports: &Names,
    ) -> Option<(Vec<usize>, Vec<usize>)> {
        if rows(self.widgets, "escaped").any(|s| s == family) {
            return None;
        }
        self.assignment_sites(family, invalid, imports)
    }

    fn assignment_sites(
        &self,
        family: &str,
        invalid: &str,
        imports: &Names,
    ) -> Option<(Vec<usize>, Vec<usize>)> {
        if ["invalidWrites", "destroyed"]
            .iter()
            .any(|k| rows(self.widgets, k).any(|s| s == family))
            || ["widgetRetirements", "unprovenGetters"]
                .iter()
                .any(|k| rows(self.widgets, k).any(|r| r[0] == family))
        {
            return None;
        }
        let mut init = None;
        let mut getters = vec![];
        for &idx in self.writes.get(family)? {
            if self.at(idx + 1) == invalid && self.at(idx + 2) == ";" {
                if init.replace(self.sentinel(idx, imports)?).is_some() {
                    return None;
                }
            } else {
                let pos = self.terms.get(idx + 1)?.start;
                if self.calls.get(&pos)?[4] != 0 || self.at(idx + 4) != ";" {
                    return None;
                }
                getters.push(pos);
            }
        }
        let mut recovery = rows(self.widgets, "assignmentAxes")
            .filter(|r| r[0] == family)
            .map(|r| offset(&r[2]))
            .collect::<Option<Vec<_>>>()?;
        recovery.sort_unstable();
        (getters == recovery).then_some((init?, getters))
    }

    fn immutable_parents(
        &self,
        parent: &str,
        imports: &Names,
    ) -> Option<BTreeMap<Vec<usize>, (u32, u32)>> {
        let (sentinel, sites) = self.sites(parent, "c_invalidDialogId", imports)?;
        if sites.len() != 2 {
            return None;
        }
        let mut effects = rows(self.widgets, "windowEffects").filter(|r| r[0] == parent);
        let row = effects.next()?;
        if effects.next().is_some()
            || row[1] != 2
            || row[2].as_array()?.iter().any(|v| {
                !matches!(
                    v.as_str(),
                    Some("DialogSetImage" | "DialogSetVisible" | "DialogSetImageVisible")
                )
            })
            || row[4].as_array()?.iter().any(|v| v != "BinaryExpression")
        {
            return None;
        }
        let mut result = BTreeMap::new();
        let mut shapes = BTreeSet::new();
        for getter in sites {
            let (&origin, c) = self
                .calls
                .range(..getter)
                .rev()
                .find(|(_, c)| c[3] == "DialogCreate")?;
            if self.calls[&getter][3] != "DialogLastCreated"
                || c[4] != 6
                || c[2] != self.calls[&getter][2]
            {
                return None;
            }
            let end = self
                .terms
                .partition_point(|t| t.start < offset(&c[1]).unwrap_or(0));
            if self.span_text(end, self.position(getter)?)? != format!(";{parent}=") {
                return None;
            }
            let start = self.position(origin)?;
            let mut path = self.startup_prefix(self.position(getter)?, imports)?;
            if path <= sentinel || self.at(start + 3) != "," || self.at(start + 5) != "," {
                return None;
            }
            let shape = (
                self.at(start + 2).parse::<u32>().ok()?,
                self.at(start + 4).parse::<u32>().ok()?,
            );
            if shape.0 == 0 || shape.1 == 0 || !shapes.insert(shape) {
                return None;
            }
            path.push(origin);
            result.insert(path, shape);
        }
        (result.len() == 2).then_some(result)
    }

    // Reject aliases of the whole record as well as an unexpected use of
    // either member. A wildcard event is safe only when the callback reads
    // the same literal cells and the registration itself is permanent.
    fn closed_reads(
        &self,
        parent: &str,
        child: Option<(&str, usize, &str)>,
        imports: &Names,
    ) -> Option<()> {
        let (root, window) = parent.split_once('.')?;
        if imports.contains(root) || window.contains('.') {
            return None;
        }
        let child = if let Some((field, width, kind)) = child {
            let (other, leaf) = field.split_once('.')?;
            if root != other || leaf.contains('.') {
                return None;
            }
            Some((leaf, width, kind))
        } else {
            None
        };
        let mut declarations = 0;
        for (i, _) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == root)
        {
            if i == 0 || self.at(i - 1) == "." {
                return None;
            }
            if self.at(i + 1) == ";" && self.containing(i).is_none() {
                declarations += 1;
                continue;
            }
            if i < 2 || self.at(i + 1) != "." {
                return None;
            }
            let member = self.at(i + 2);
            let method = self.at(i - 2);
            if member == window {
                if self.at(i + 3) == "=" {
                    continue;
                }
                if self.at(i - 1) != "("
                    || self.at(i + 3) != ","
                    || !matches!(
                        method,
                        "DialogSetImage"
                            | "DialogSetVisible"
                            | "DialogControlCreate"
                            | "libNtve_gf_CreateDialogItemButton"
                            | "libNtve_gf_CreateDialogItemLabel"
                    )
                    || imports.contains(method)
                    || self.functions.iter().any(|f| f[2] == method)
                {
                    return None;
                }
                continue;
            }
            let Some((leaf, width, kind)) = child else {
                continue;
            };
            if member != leaf.trim_end_matches("[]") {
                continue;
            }
            let end = if leaf.ends_with("[]") {
                if self.at(i + 3) != "[" || self.at(i + 5) != "]" {
                    return None;
                }
                if self.at(i + 6) != "=" && self.at(i + 4).parse::<usize>().ok()? >= width {
                    return None;
                }
                i + 6
            } else {
                i + 3
            };
            if self.at(end) == "=" {
                continue;
            }
            if self.at(i - 1) == "("
                && self.at(end) == ","
                && method == "libNtve_gf_SetDialogItemText"
                && kind == LABEL
                && !imports.contains(method)
                && !self.functions.iter().any(|f| f[2] == method)
            {
                continue;
            }
            if self.at(i - 1) != "==" || self.at(end) != ")" || kind != BUTTON {
                return None;
            }
            let f = self.containing(i)?;
            self.startup_event(f[2].as_str()?, true, imports)?;
            if i >= 4 && self.span_text(i - 4, i - 1)? == "EventDialogControl()" {
                continue;
            }
            let begin = self.position(offset(&f[0])?)?;
            let defs = (begin..i)
                .filter(|&j| self.at(j) == method && self.at(j + 1) == "=")
                .collect::<Vec<_>>();
            let [def] = defs.as_slice() else {
                return None;
            };
            if self.span_text(*def + 1, *def + 6)? != "=EventDialogControl();" {
                return None;
            }
        }
        (declarations == 1).then_some(())
    }

    pub(in super::super) fn static_child(
        &self,
        path: &str,
        width: usize,
        imports: &Names,
    ) -> Option<StaticChild> {
        if !(1..=64).contains(&width)
            || path.matches('[').count() > 1
            || [
                "libNtve_gf_SetDialogItemImage",
                "libNtve_gf_SetDialogItemColor",
                "libNtve_gf_SetDialogItemText",
            ]
            .iter()
            .any(|&name| imports.contains(name) || self.functions.iter().any(|f| f[2] == name))
        {
            return None;
        }
        let family = declaration(path);
        let parents = rows(self.widgets, "widgetOwners")
            .filter(|r| r[0] == family)
            .collect::<Vec<&Value>>();
        let parent = parents.first()?[2].as_str()?;
        if parents.len() != width
            || parent.contains('[')
            || parents.iter().any(|r| r[1] != "Control" || r[2] != parent)
        {
            return None;
        }
        let shapes = self.immutable_parents(parent, imports)?;
        let (sentinel, sites) = self.sites(&family, "c_invalidDialogControlId", imports)?;
        if sites.len() != width {
            return None;
        }
        let mut slots = BTreeSet::new();
        let mut identity = None;
        for getter in sites {
            let site = self.position(getter)?;
            if self.calls[&getter][3] != "DialogControlLastCreated" {
                return None;
            }
            let slot = if path.ends_with("[i0]") {
                let index = self.at(site.checked_sub(3)?).parse::<usize>().ok()?;
                self.literal_destination(getter, &[index])?;
                index
            } else {
                0
            };
            if slot >= width || !slots.insert(slot) {
                return None;
            }
            let (&origin, c) = self.calls.range(..getter).rev().find(|(_, c)| {
                c[3].as_str()
                    .is_some_and(|s| s.starts_with("libNtve_gf_CreateDialogItem"))
            })?;
            let kind = match (c[3].as_str()?, c[4].as_u64()?) {
                ("libNtve_gf_CreateDialogItemLabel", 10) => LABEL,
                ("libNtve_gf_CreateDialogItemButton", 9) => BUTTON,
                _ => return None,
            };
            let start = self.position(origin)?;
            let end = self
                .terms
                .partition_point(|t| t.start < offset(&c[1]).unwrap_or(0));
            if c[2] != self.calls[&getter][2]
                || self.span_text(start + 2, start + 6)? != format!("{parent},")
                || self.span_text(end, site)?
                    != format!(";{}=", path.replace("[i0]", &format!("[{slot}]")))
            {
                return None;
            }
            let mut order = self.startup_prefix(site, imports)?;
            if order <= sentinel {
                return None;
            }
            order.push(origin);
            let shape = *shapes.range(..order).next_back()?.1;
            if identity
                .replace((kind, shape))
                .is_some_and(|other| other != (kind, shape))
            {
                return None;
            }
        }
        let (kind, (width_px, height)) = identity?;
        self.closed_reads(parent, Some((&family, width, kind)), imports)?;
        let mut effects = rows(self.widgets, "controlEffects").filter(|r| r[0] == family);
        let rec = effects.next()?;
        if effects.next().is_some()
            || !rec[4].as_array()?.is_empty()
            || [2, 5].iter().any(|&i: &usize| {
                !rec[i].as_array().is_some_and(|a| {
                    a.iter().all(|v| {
                        matches!(
                            v.as_str(),
                            Some(
                                "libNtve_gf_SetDialogItemText"
                                    | "libNtve_gf_SetDialogItemImage"
                                    | "libNtve_gf_SetDialogItemColor"
                            )
                        )
                    })
                })
            })
        {
            return None;
        }
        for listener in rec[3].as_array()? {
            self.startup_event(listener.as_str()?, true, imports)?;
        }
        Some(StaticChild {
            parent: parent.to_owned(),
            kind,
            width: width_px,
            height,
        })
    }
}
