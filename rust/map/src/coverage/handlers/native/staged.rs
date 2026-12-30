//! Link only families already proved by Recovery. The worker edge order owns
//! the suffix of a staged label, even when declaration order differs.
use super::{strings, surface, Field, Module, Names, Order, Output, Router};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::{
    calls::Syntax,
    frames::CAPACITY,
    keys::binding_key,
    source::ScalarText,
    transfer::{contracts, copies, dialogs, registry::layout::declaration, Phase, Plan, Row},
};

macro_rules! template {
    ($name:literal) => {
        include_str!(concat!(
            "../../../../../../src/ums_scenario/galaxy/",
            $name,
            ".galaxy"
        ))
    };
}

fn read<T: serde_core::de::DeserializeOwned>(v: &Value) -> Result<T, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("Invalid startup evidence: {e}"))
}

#[derive(Default)]
pub(super) struct Staged {
    windows: BTreeMap<String, surface::Dialog>,
    controls: Names,
    images: Names,
    histories: BTreeMap<String, Head>,
    groups: Vec<Vec<String>>,
    modules: Vec<String>,
    notes: Vec<String>,
    checks: Vec<String>,
    pub readback: Vec<String>,
    pub copies: BTreeMap<String, String>,
}

struct Head {
    worker: String,
    kind: &'static str,
    slots: String,
    seat: String,
}

impl Staged {
    pub(super) fn collect(m: &Module) -> Result<Self, String> {
        let d = &m.inventory.dialogs;
        let recipes = &d["recipes"];
        let stages: BTreeMap<String, (String, usize)> = read(&d["stages"])?;
        let direct: BTreeMap<String, (String, usize)> = read(&d["flags"])?;
        let mut out = Self::default();
        let mut families = BTreeMap::<String, Vec<String>>::new();
        let mut proof = contracts::Inventory::default();
        for (path, (kind, count)) in stages.iter().chain(&direct) {
            let staged = stages.contains_key(path);
            let widget = m
                .linking
                .widgets
                .get(path)
                .ok_or_else(|| format!("Missing startup child {path}"))?;
            let parent = widget.parent.as_ref().ok_or("Missing startup parent")?;
            if !m.private_window(parent)
                || widget.stage.as_ref() != staged.then_some(kind)
                || !out.controls.insert(path.clone())
                || !matches!(
                    (staged, kind.as_str()),
                    (true, "staged_label" | "staged_image" | "staged_button")
                        | (false, "label" | "button")
                )
            {
                return Err(format!("Invalid startup control {path}"));
            }
            let members = if staged {
                proof.staged.insert(path.clone(), kind.clone());
                strings(&recipes["staged_images"][path][5])?
            } else {
                strings(&recipes["flag_panels"][parent])?
            };
            if !members.contains(path)
                || families
                    .insert(parent.clone(), members.clone())
                    .is_some_and(|prior| prior != members)
            {
                return Err(format!("Inconsistent startup order under {parent}"));
            }
            proof.parents.insert(path.clone(), parent.clone());
            proof.verified.insert(path.clone(), (kind.clone(), *count));
        }
        let reset = dialogs::label_resets(&proof.staged, families.clone().into_iter().collect());
        out.modules.extend(reset.code);
        if !families.is_empty() {
            out.modules.push(template!("WindowGraph49").into());
        }
        for (parent, members) in families {
            let owned = strings(&recipes["private"][&parent])?;
            if owned.len() != members.len()
                || owned.iter().collect::<BTreeSet<_>>() != members.iter().collect::<BTreeSet<_>>()
                || !members
                    .iter()
                    .all(|p| proof.parents.get(p) == Some(&parent))
            {
                return Err(format!("Incomplete startup family {parent}"));
            }
            proof.panels.insert(parent.clone(), members.clone());
            proof.private.insert(parent.clone());
            out.groups.push(members);
            out.windows.insert(
                parent.clone(),
                surface::Dialog {
                    private: true,
                    builder: true,
                    reset: reset.owners.contains(&parent),
                    ..Default::default()
                },
            );
        }
        for (kind, path, reason) in proof
            .verified
            .keys()
            .map(|p| ("Control", p, "Existing control"))
            .chain(out.windows.keys().map(|p| ("Dialog", p, "Existing window")))
            .collect::<BTreeSet<_>>()
        {
            let line = format!("Partial\t{kind}\t{path}\t{reason}");
            let Some(contracts::Change::Text(note)) =
                contracts::Row::parse(&line).and_then(|row| proof.describe(&row))
            else {
                return Err(format!("Unverified startup dependency {path}"));
            };
            out.notes.push(note);
        }
        let aliases: BTreeMap<String, String> = read(&recipes["copies"])?;
        let candidates = aliases
            .into_iter()
            .filter(|(_, src)| stages.contains_key(src))
            .collect::<Vec<_>>();
        let rows = candidates
            .iter()
            .map(|(p, _)| format!("Partial\tControl\t{p}\tExisting control"))
            .collect::<Vec<_>>();
        let verified = copies::verify(candidates, &stages.into_keys().collect(), &rows)?;
        out.copies = verified.signature;
        out.notes
            .extend(verified.notes.into_iter().map(|(_, note)| note));
        out.checks.extend(verified.checks);
        out.players(m, &recipes["seat_candidates"])?;
        Ok(out)
    }

    pub(super) fn kind(&self, path: &str) -> Option<&'static str> {
        if self.windows.contains_key(path) {
            Some("Dialog")
        } else if self.controls.contains(path)
            || self.images.contains(path)
            || self.copies.contains_key(path)
        {
            Some("Control")
        } else {
            self.histories.get(path).map(|h| h.kind)
        }
    }

    pub(super) fn project(&self, path: &str, fields: &mut Vec<Field>) -> Result<bool, String> {
        let Some(head) = self.histories.get(path) else {
            return Ok(false);
        };
        fields.push(Field {
            path: path.to_owned(),
            kind: head.kind.into(),
            axes: vec![],
        });
        fields.push(Field {
            path: format!("{}[i0]", head.slots),
            kind: head.kind.into(),
            axes: vec![("i0".into(), "16".into())],
        });
        Ok(true)
    }

    pub(super) fn order(&self, order: &mut Order) {
        order.groups.extend_from_slice(&self.groups);
    }

    pub(super) fn configure(&self, router: &mut Router) {
        router.widgets.dialogs.extend(self.windows.keys().cloned());
        router
            .widgets
            .seat_children
            .extend(self.images.iter().cloned());
        router.widgets.heads.extend(self.histories.keys().cloned());
        router.widgets.copies.extend(self.copies.keys().cloned());
    }

    pub(super) fn install(
        &self,
        lines: &mut Vec<String>,
        checks: &mut Vec<String>,
        report: &mut Vec<String>,
        workers: &mut String,
    ) -> Result<(), String> {
        if !self.histories.is_empty() {
            *workers = instrument(workers, &self.histories)?;
        }
        for body in &self.modules {
            if !lines.iter().any(|s| s.trim() == body.trim()) {
                lines.push(body.clone());
            }
        }
        checks.extend_from_slice(&self.checks);
        report.extend_from_slice(&self.notes);
        Ok(())
    }

    pub(super) fn step(
        &self,
        m: &Module,
        plan: &Plan,
        row: &Row,
        index: bool,
    ) -> Result<Output, String> {
        if row.phase == Phase::Refresh {
            return Ok(Output {
                code: surface::refresh(row, index),
                ..Default::default()
            });
        }
        if let Some(window) = self.windows.get(&row.path) {
            return window.emit(plan, row);
        }
        if self.images.contains(&row.path) {
            return match row.phase {
                Phase::Save => surface::Control::default().capture(plan, row, &row.key_line),
                Phase::Restore => Ok(Output::default()),
                _ => Err(format!("Duplicate player image preparation {}", row.path)),
            };
        }
        m.widget_step(plan, row, index)
    }

    fn players(&mut self, m: &Module, candidates: &Value) -> Result<(), String> {
        let Some(rows) = candidates.as_array().filter(|v| !v.is_empty()) else {
            return Ok(());
        };
        let imports = &m.linking.imports;
        if [
            "DialogDestroy",
            "DialogDestroyAll",
            "DialogControlDestroy",
            "DialogControlDestroyAll",
            "DialogLastCreated",
            "DialogControlLastCreated",
        ]
        .iter()
        .any(|name| imports.contains(*name))
        {
            return Ok(());
        }
        let init: Vec<(String, String)> = read(&m.triggers["initializers"])?;
        let mut seen = vec![];
        let mut cases = vec![];
        let mut pairs = vec![];
        let mut verdicts = vec![];
        let fields = &m.inventory.domains.fields;
        let find = |path: &str, kind: &str| {
            fields.iter().find(|f| {
                f.path == path
                    && f.kind == "int"
                    && m.inventory
                        .handles
                        .hints
                        .get(&declaration(path))
                        .is_some_and(|t| *t == kind)
            })
        };
        for row in rows {
            let trigger: String = read(&row[0])?;
            let callback: String = read(&row[1])?;
            let seat: String = read(&row[2])?;
            let parent: String = read(&row[3])?;
            let child: String = read(&row[4])?;
            let args = strings(&row[5])?;
            let group: String = read(&row[6])?;
            let writes = strings(&row[7])?;
            let mode = row.get(8).and_then(Value::as_str);
            let history = mode == Some("history");
            let delayed = mode == Some("delayed");
            if mode.is_some() && !(history || delayed)
                || args.len() != 6
                || !init.iter().any(|(t, c)| *t == trigger && *c == callback)
                || writes.iter().any(|op| imports.contains(op))
                || [&parent, &child]
                    .iter()
                    .any(|p| imports.contains(*p) || reserved(p))
            {
                continue;
            }
            let storage = |name: &str, kind: &str| {
                if history {
                    format!("ums49Slots{}[i0]", binding_key(name, kind))
                } else {
                    format!("{name}[i0]")
                }
            };
            let panel = storage(&parent, "Dialog");
            let image = storage(&child, "Control");
            let panel_path = if history { &parent } else { &panel };
            let image_path = if history { &child } else { &image };
            let (Some(a), Some(b)) = (find(panel_path, "Dialog"), find(image_path, "Control"))
            else {
                continue;
            };
            if [panel_path, image_path].iter().any(|p| {
                self.kind(p).is_some()
                    || m.linking.widgets.contains_key(*p)
                    || m.linking.xml_owners.controls.contains_key(*p)
                    || m.linking.startup.fields.contains(*p)
                    || m.private_window(p)
            }) {
                return Err(format!("Conflicting player image owner {parent}"));
            }
            if a.axes != b.axes {
                continue;
            }
            let width = if history {
                if !a.axes.is_empty()
                    || [&parent, &child].iter().any(|v| {
                        matches!(
                            v.as_str(),
                            "last" | "headIndex" | "state" | "seat" | "phase" | "issue"
                        )
                    })
                {
                    continue;
                }
                "16".to_string()
            } else {
                let [(axis, n)] = a.axes.as_slice() else {
                    continue;
                };
                if axis != "i0" || !matches!(n.parse::<usize>(), Ok(2..=16)) {
                    continue;
                }
                n.clone()
            };
            let positioned = writes.iter().any(|op| op == "DialogControlSetPosition");
            if positioned
                && matches!(
                    child.as_str(),
                    "i" | "p"
                        | "q"
                        | "id"
                        | "anchor"
                        | "x"
                        | "y"
                        | "mask"
                        | "k"
                        | "pos"
                        | "error"
                        | "verify"
                )
            {
                continue;
            }
            let mut workers = m.output.receipts.iter().filter(|r| r.handle == trigger);
            let Some(r) = workers.next() else { continue };
            let [(first, (p, false)), (second, (c, true))] = r.targets.as_slice() else {
                continue;
            };
            let target = |s: &str| {
                if history {
                    s.to_owned()
                } else {
                    format!("{s}[{seat}]")
                }
            };
            if workers.next().is_some()
                || r.profile.is_some()
                || *p != target(&parent)
                || *c != target(&child)
                || *first == 0
                || first >= second
                || (delayed && *first < 2)
            {
                continue;
            }
            let slot = |name: &str, kind: &str| {
                r.fields
                    .iter()
                    .find(|(k, _)| k == name)
                    .and_then(|(_, v)| v.strip_prefix("uwData"))
                    .filter(|v| {
                        v.strip_prefix(kind).is_some_and(|n| {
                            n.parse::<usize>()
                                .is_ok_and(|i| i > 0 && !n.starts_with('0'))
                        })
                    })
            };
            let (Some(cursor), Some(audience)) = (slot(&seat, "int"), slot(&group, "playergroup"))
            else {
                continue;
            };
            let owner = r.owner;
            let key = binding_key(&panel, "Dialog");
            let id = binding_key(&image, "Control");
            if history {
                for (field, kind, path) in
                    [(&parent, "Dialog", &panel), (&child, "Control", &image)]
                {
                    let slots = path.trim_end_matches("[i0]");
                    let head = binding_key(field, kind);
                    let function = format!("UMSF49_Head{head}");
                    if m.output.code.contains(slots) || m.output.code.contains(&function) {
                        return Err(format!("Occupied player history name for {field}"));
                    }
                    self.histories.insert(
                        field.clone(),
                        Head {
                            worker: format!("UMSW_Run{owner}"),
                            seat: seat.clone(),
                            slots: slots.into(),
                            kind,
                        },
                    );
                    self.modules.push(
                        template!("PlayerHistory49")
                            .replace("@key", &head)
                            .replace("@panel", &key)
                            .replace("@slots", slots)
                            .replace("@field", field)
                            .replace(
                                "@kind",
                                if kind == "Dialog" {
                                    "Dialog"
                                } else {
                                    "DialogControl"
                                },
                            )
                            .replace("@threshold", if kind == "Dialog" { "2" } else { "3" }),
                    );
                    self.checks
                        .push(format!("    if (!{function}(1)) {{ return false; }}"));
                    self.readback
                        .push(format!("    if (!{function}(2)) {{ return false; }}"));
                    self.notes.push(format!("Supported\t{kind}\t{field}\tPlayer loop history. Independent published handle and all per-player instances checked. Fade interpolation approximate."));
                    self.notes.push(format!(
                        "PlayerHead49\t{kind}\t{field}\t{path}\t{panel}\tUMSW_Run{owner}\t{seat}"
                    ));
                }
                self.notes.push(format!(
                    "PlayerImageWrites\t{panel}\t{image}\t{}",
                    writes.join(",")
                ));
            } else {
                verdicts.push(format!("Partial\tDialog\t{panel}\tExisting window"));
                verdicts.push(format!("Partial\tControl\t{image}\tExisting control"));
                pairs.push((panel.clone(), image.clone(), writes));
            }
            seen.push(format!("    bool seen{owner}=false;"));
            cases.push(
                template!("PlayerFrameCase")
                    .replace(
                        "@initial",
                        if delayed {
                            template!("PlayerFrameInitial49")
                        } else {
                            ""
                        },
                    )
                    .replace("@owner", &owner.to_string())
                    .replace("@width", &width)
                    .replace("@panelStep", &first.to_string())
                    .replace("@imageStep", &second.to_string())
                    .replace("@cursor", cursor)
                    .replace("@group", audience)
                    .replace("@panelKey", &key),
            );
            if positioned {
                self.modules.push(
                    template!("PlayerPlacement50")
                        .replace("@key", &id)
                        .replace("@width", &width)
                        .replace("@array", image.trim_end_matches("[i0]")),
                );
                self.checks.push(format!(
                    "    if (!UMSF50_PlayerPlacement{id}(false)) {{ return false; }}"
                ));
                self.readback.push(format!(
                    "    if (!UMSF50_PlayerPlacement{id}(true)) {{ return false; }}"
                ));
            }
            self.checks.push(
                template!("PlayerImageCheck")
                    .replace("@width", &width)
                    .replace("@window", &key)
                    .replace("@modal", &args[5])
                    .replace("@image", &id),
            );
            self.notes.push(format!(
                "PlayerImage\t{panel}\t{image}\tUMSW_Run{owner}\t{seat}\t{width}"
            ));
            self.windows.insert(
                panel,
                surface::Dialog {
                    seat_pair: Some((image.clone(), args)),
                    ..Default::default()
                },
            );
            self.images.insert(image);
        }
        if !cases.is_empty() {
            self.notes.extend(contracts::images(&mut verdicts, pairs));
            self.notes.extend(verdicts);
            self.modules.extend([
                template!("ForgetControl").into(),
                template!("CheckStartupImage").into(),
                template!("PlayerPanel").into(),
                template!("PlayerImageRoster").into(),
            ]);
            self.modules.push(
                template!("PlayerFrameCheck")
                    .replace("@capacity", &CAPACITY.to_string())
                    .replace("@seen", &seen.join("\n"))
                    .replace("@cases", &cases.join("\n")),
            );
            self.checks
                .push("        if (!UMSF48_PlayerFrames()) { return false; }".into());
        }
        Ok(())
    }
}

fn reserved(s: &str) -> bool {
    matches!(s, "k" | "mask" | "p")
        || ["i", "slot"].iter().any(|prefix| {
            s.strip_prefix(prefix)
                .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        })
}

// Mirror both resumed and fresh publications. A worker is only edited if
// each proved handoff has exactly one matching generated branch.
fn instrument(workers: &str, heads: &BTreeMap<String, Head>) -> Result<String, String> {
    let syntax = Syntax::parse(workers)?;
    let tokens = &syntax.items;
    let mut edits = BTreeMap::new();
    let mut result = String::new();
    let mut bodies = BTreeMap::new();
    for (i, sig) in tokens.windows(5).enumerate() {
        if sig[0].text != "bool"
            || !sig[1].text.starts_with("UMSW_Run")
            || sig[2].text != "("
            || sig[3].text != ")"
            || sig[4].text != "{"
        {
            continue;
        }
        let mut depth = 1;
        let body = &tokens[i + 5..];
        let end = body
            .iter()
            .position(|t| {
                match t.text {
                    "{" => depth += 1,
                    "}" => depth -= 1,
                    _ => {}
                };
                depth == 0
            })
            .ok_or("Incomplete worker body")?;
        if bodies.insert(sig[1].text, &body[..end]).is_some() {
            return Err(format!("Duplicate player worker {}", sig[1].text));
        }
    }
    for (field, h) in heads {
        let body = bodies
            .get(h.worker.as_str())
            .ok_or_else(|| format!("Missing player worker {}", h.worker))?;
        let getter = if h.kind == "Dialog" {
            "DialogLastCreated"
        } else {
            "DialogControlLastCreated"
        };
        let pattern = [
            "if",
            "(",
            "uwHandoffResume",
            ")",
            "{",
            field,
            "=",
            "uwHandoffNew",
            ";",
            "uwHandoffResume",
            "=",
            "false",
            ";",
            "}",
            "else",
            "{",
            field,
            "=",
            getter,
            "(",
            ")",
            ";",
            "}",
        ];
        let mut hits = body
            .windows(pattern.len())
            .filter(|v| v.iter().map(|t| t.text).eq(pattern));
        let span = hits
            .next()
            .ok_or_else(|| format!("Missing player handoff {field}"))?;
        if hits.next().is_some() || workers.contains(&h.slots) {
            return Err(format!("Ambiguous player handoff {field}"));
        }
        result.push_str(&format!("int[16] {};\n", h.slots));
        edits.insert(
            span[span.len() - 1].end,
            format!(" {}[{}]={field};", h.slots, h.seat),
        );
    }
    let text = ScalarText::new(workers);
    let mut start = 0;
    for (end, stmt) in edits {
        result.push_str(text.slice(start, end));
        result.push_str(&stmt);
        start = end;
    }
    result.push_str(text.slice(start, workers.chars().count()));
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_mirrors_only_the_proved_worker_and_requires_one_branch() {
        let heads = BTreeMap::from([(
            "panel".into(),
            Head {
                worker: "UMSW_Run2".into(),
                kind: "Dialog",
                slots: "mirror".into(),
                seat: "cursor".into(),
            },
        )]);
        let branch = "if(uwHandoffResume){panel=uwHandoffNew;uwHandoffResume=false;}else{panel=DialogLastCreated();}";
        let other = format!("// Écran\nbool UMSW_Run1(){{{branch}}}\n");
        let code = format!("{other}bool UMSW_Run2(){{{branch}}}");
        let edited = instrument(&code, &heads).unwrap();
        assert_eq!(
            edited,
            format!("int[16] mirror;\n{other}bool UMSW_Run2(){{{branch} mirror[cursor]=panel;}}")
        );
        assert!(instrument(&other, &heads).is_err());
        assert!(instrument(
            &format!("{other}bool UMSW_Run2(){{{branch}{branch}}}"),
            &heads
        )
        .is_err());
        assert!(instrument(&edited, &heads).is_err());
    }
}
