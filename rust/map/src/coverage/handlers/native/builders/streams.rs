//! Bind scalar builders only after specialized layouts have selected their
//! owners. A split child may use the raw codec, a direct child the presence
//! codec and an active-player loop one physical caption across many slots.
use super::super::{dialog_proofs::Dialogs, Linking, Schedule};
use super::{Builders, Names};
use std::collections::BTreeMap;
use ums_galaxy::{
    calls::Syntax,
    transfer::seat_windows::stream::{Codec, Stream},
};

impl Builders {
    pub(in super::super) fn streams(
        &mut self,
        source: &str,
        map: &str,
        frames: &str,
        link: &Linking,
        shared: &[String],
        existing: &mut super::super::existing::Existing,
        projected: &mut super::super::projected::Projected,
        schedule: &Schedule,
        excluded: &Names,
        dialogs: &Dialogs,
    ) -> Result<Vec<Stream>, String> {
        let mut candidates = vec![];
        for path in &self.windows {
            if path.contains('[')
                || excluded.contains(path.split('.').next().unwrap())
                || schedule.branches.contains_key(path)
                || !dialogs.available_builder(path)
                || !self.notes.contains(&format!(
                    "Partial\tDialog\t{path}\tUI-only builder and live controls"
                ))
            {
                continue;
            }
            if let Some((members, codecs)) = (|| {
                let mut members = BTreeMap::new();
                let mut codecs = BTreeMap::new();
                let mut add = |f: &str, kind: &str, codec: Option<Codec>| {
                    if excluded.contains(f.split(['[', '.']).next()?)
                        || schedule.branches.contains_key(f)
                            && !self.notes.iter().any(|r| {
                                r.starts_with("BranchRun49\t")
                                    && r.split('\t').skip(5).any(|p| p == f)
                            })
                        || link.sparse.contains(f)
                    {
                        return None;
                    }
                    let field = schedule
                        .fields
                        .iter()
                        .find(|r| r.path == f && r.kind == "Control")?;
                    let width = match field.axes.as_slice() {
                        [] if !f.contains('[') => 1,
                        [(axis, n)] if axis == "i0" && f.ends_with("[i0]") => n.parse().ok()?,
                        _ => return None,
                    };
                    if !(1..=1024).contains(&width)
                        || members
                            .insert(f.to_owned(), (kind.to_owned(), width))
                            .is_some()
                    {
                        return None;
                    }
                    if let Some(c) = codec {
                        codecs.insert(f.to_owned(), c);
                    }
                    Some(())
                };
                for (field, (owner, control)) in
                    self.split.iter().filter(|(_, (o, _))| o.parent == *path)
                {
                    if owner.displaced
                        || (control.built.is_none() && owner.decoration.is_none())
                        || !self
                            .notes
                            .iter()
                            .any(|r| r.starts_with(&format!("Supported\tControl\t{field}\t")))
                    {
                        return None;
                    }
                    add(field, owner.kind.as_deref()?, None)?;
                }
                for (field, c) in link
                    .widgets
                    .iter()
                    .filter(|(_, c)| c.parent.as_ref() == Some(path))
                {
                    if !self.direct.contains(field) || c.inherited {
                        return None;
                    }
                    let (kind, p, codec) = c.built.as_ref()?;
                    if p != path || codec != "Child" {
                        return None;
                    }
                    add(field, kind, Some(Codec::Child))?;
                }
                for d in &existing.delayed {
                    let (p, t) = d.binding();
                    if p == path {
                        add(d.field(), t, None)?;
                    }
                }
                for row in shared {
                    if let ["SharedFactory", "Control", f, p, ..] =
                        row.split('\t').collect::<Vec<_>>().as_slice()
                    {
                        if *p == path {
                            if !shared
                                .contains(&format!("SharedSeatCaption50\tControl\t{f}\t{path}"))
                            {
                                return None;
                            }
                            add(f, "c_triggerControlTypeLabel", Some(Codec::Caption))?;
                        }
                    }
                }
                Some((members, codecs))
            })() {
                candidates.push((path.clone(), 1, members, codecs));
            }
        }
        let mut refs = std::collections::BTreeSet::new();
        for f in &schedule.fields {
            let path = &f.path;
            if (existing.kind(path) != Some(f.kind.as_str()) || !existing.drawing_candidate(path))
                && projected.fixed_drawings(path).is_none()
                || excluded.contains(path.split(['.', '[']).next().unwrap())
                || schedule.branches.contains_key(path)
                || link.sparse.contains(path)
            {
                continue;
            }
            let width = match f.axes.as_slice() {
                [] if !path.contains('[') => 1,
                [(axis, n)] if axis == "i0" && path.ends_with("[i0]") => n.parse().unwrap_or(0),
                _ => continue,
            };
            if f.kind == "Control" {
                refs.insert(path.clone());
            } else if (1..=64).contains(&width) && dialogs.get(path).is_none() {
                candidates.push((path.clone(), width, BTreeMap::new(), BTreeMap::new()));
            }
        }
        let mut plans = Vec::new();
        if candidates.is_empty() {
            return Ok(plans);
        }
        let orig = Syntax::parse(source)?;
        let body = Syntax::parse(map)?;
        let tasks = Syntax::parse(frames)?;
        let words =
            [&orig, &body, &tasks].map(|s| s.items.iter().map(|t| t.text).collect::<Vec<_>>());
        for (path, width, members, codecs) in candidates {
            let Some(mut history) =
                Stream::analyze(&words[0], &words[1], &words[2], &path, width, members)
            else {
                continue;
            };
            if history
                .relative()
                .any(|p| dialogs.get(p).is_none_or(|d| !d.panels.contains(&path)))
            {
                continue;
            }
            history.codecs = codecs;
            if let Some(cells) = projected.fixed_drawings(&path) {
                let Some(cells) = cells
                    .into_iter()
                    .map(|(f, t, i)| {
                        let field = schedule
                            .fields
                            .iter()
                            .find(|r| r.kind == "Control" && r.path == f)?;
                        if schedule.branches.contains_key(&f) || link.sparse.contains(&f) {
                            return None;
                        }
                        let count = match field.axes.as_slice() {
                            [] if !f.contains('[') => 1,
                            [(axis, n)] if axis == "i0" && f.ends_with("[i0]") => n.parse().ok()?,
                            _ => return None,
                        };
                        Some((f, t, i, count))
                    })
                    .collect::<Option<Vec<_>>>()
                else {
                    continue;
                };
                if !history.fixed_cells(&cells) {
                    continue;
                }
            }
            for (p, _) in &mut history.map {
                *p = body.items[*p].end;
            }
            for (p, _) in &mut history.frames {
                *p = tasks.items[*p].end;
            }
            plans.push(history);
        }
        existing.references = ums_galaxy::transfer::seat_windows::stream::links::Link::discover(
            &words[0],
            &plans,
            &refs,
            &existing.suspended,
        )?;
        plans.retain(|s| {
            !s.private_only()
                || s.simple_art()
                || existing.references.values().any(|l| l.draws(&s.owner))
        });
        for history in &plans {
            if self.windows.contains(&history.owner) {
                self.bind_rows(&history.owner, history.verdict())?;
            } else if projected.pending_window(&history.owner) {
                projected.bind_drawings(&history.owner, history.verdict())?;
            } else {
                existing
                    .drawings
                    .insert(history.owner.clone(), history.verdict());
            }
        }
        Ok(plans)
    }
}
