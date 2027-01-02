//! Adopt only field publications verified in the installed library closure.
//! The caller's source is unchanged in the original editor map.
mod captions;
use super::{ui, Module};
use std::collections::{BTreeMap, HashSet};
use ums_galaxy::transfer::provider_clock::group;
use ums_galaxy::{
    frames::registrations::patch,
    keys::binding_key,
    tokens,
    transfer::{
        pipeline::{Pipeline, Program, Schedule},
        router::Router,
        Output, Phase,
    },
};
use ums_recovery::analysis::Analysis;

pub(crate) use ums_recovery::analysis::imports::ProviderWindow as Recipe;

pub(crate) fn resolve(
    ast: &mut Analysis<'_>,
    code: &str,
    scripts: Vec<(String, String)>,
    windows: Vec<String>,
) -> Result<Vec<Recipe>, String> {
    let source = std::iter::once(code.to_string())
        .chain(scripts.into_iter().map(|(_, s)| s))
        .collect::<Vec<_>>()
        .join("\n");
    if source.contains("UMSP51") || source.contains("umsp51") {
        return Ok(vec![]);
    }
    let rows = ast
        .provider_windows(&source, code, &windows)
        .map_err(|e| format!("{e:?}"))?;
    let mut seen = HashSet::new();
    if rows
        .iter()
        .any(|(path, ..)| !windows.contains(path) || !seen.insert(path))
    {
        return Err("Invalid external dialog proof".into());
    }
    Ok(rows)
}

#[derive(Default)]
pub(super) struct Linked {
    pub signatures: Vec<String>,
    pub readback: Vec<String>,
    windows: BTreeMap<String, (String, [usize; 3])>,
    pub(super) captions: BTreeMap<String, String>,
    cohort: Vec<group::Member>,
}

fn symbol(path: &str) -> String {
    format!("UMSP51{}", binding_key(path, "Dialog"))
}

fn helper(recipe: &Recipe, observed: bool) -> String {
    let (field, entry, args, image, ..) = recipe;
    include_str!("../../../../../../src/ums_scenario/galaxy/ProviderWindow51.galaxy")
        .replace("@unknown", if observed { "false" } else { "true" })
        .replace(
            "@siblings",
            if recipe.4[0] == 1 && recipe.4[1] == 0 {
                "false"
            } else {
                "true"
            },
        )
        .replace("@field", field)
        .replace("@entry", entry)
        .replace("@args", &args.join(","))
        .replace("@key", &binding_key(field, "Dialog"))
        .replace("@width", &args[0])
        .replace("@height", &args[1])
        .replace("@anchor", &args[2])
        .replace("@dx", &args[3])
        .replace("@dy", &args[4])
        .replace("@modal", &args[5])
        .replace("@image", image)
}

impl Linked {
    pub(super) fn bind(
        m: &mut Module,
        schedule: &Schedule,
        ui: &ui::Routes,
    ) -> Result<Self, String> {
        let mut out = Self::default();
        if m.linking.provider_windows.is_empty() {
            return Ok(out);
        }
        let script = &m.output.runtime.frames.script;
        let items = tokens(script)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut edits = vec![];
        let mut prelude = String::new();
        for row in &m.linking.provider_windows {
            let (field, entry, ..) = row;
            if m.empty_ui["external"].get(field).and_then(|v| v.as_str()) != Some("Dialog")
                || ui.codec(m, field) != "external"
                || schedule.live.contains(field)
                || schedule.images.contains(field)
                || !schedule
                    .fields
                    .iter()
                    .any(|f| f.kind == "Dialog" && f.path == *field && f.axes.is_empty())
                || m.linking
                    .provider_windows
                    .iter()
                    .filter(|r| r.1 == *entry)
                    .count()
                    != 1
                || m.output.code.contains(entry)
            {
                continue;
            }
            let mut candidates = items.windows(4).filter(|x| {
                x[0].text == entry.as_str()
                    && x[1].text == "("
                    && x[2].text == ")"
                    && x[3].text == ";"
            });
            let Some(site) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some()
                || items.iter().filter(|t| t.text == entry.as_str()).count() != 1
                || !items
                    .iter()
                    .any(|t| t.text == "UMSX_DialogDestroyAll" && t.start < site[0].start)
            {
                continue;
            }
            let name = symbol(field);
            edits.push((site[0].start, site[0].end, format!("{name}Publish")));
            let mut guards = vec![];
            let mut observers = String::new();
            for (ix, peer) in row.5.iter().enumerate() {
                if m.output.code.contains(peer.as_str())
                    || !peer.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    || m.linking
                        .provider_windows
                        .iter()
                        .any(|r| r.1 == *peer || (r.0 != *field && r.5.contains(peer)))
                    || items.iter().filter(|t| t.text == peer.as_str()).count() != 1
                {
                    break;
                }
                let Some(call) = items.windows(4).find(|x| {
                    x[0].text == peer.as_str()
                        && x[1].text == "("
                        && x[2].text == ")"
                        && x[3].text == ";"
                }) else {
                    break;
                };
                let observer = format!("{name}Observe{ix}");
                observers.push_str(
                    &include_str!(
                        "../../../../../../src/ums_scenario/galaxy/ProviderObserver52.galaxy"
                    )
                    .replace("@observer", &observer)
                    .replace("@entry", peer)
                    .replace("@key", &binding_key(field, "Dialog")),
                );
                observers.push('\n');
                guards.push((call[0].start, call[0].end, observer));
            }
            let watched = !guards.is_empty() && guards.len() == row.5.len();
            let mut published = out.publish(m, schedule, ui, row, &items, row.4[2] == 0 || watched);
            if watched
                && row.4[2] == row.5.len()
                && row.4[1] <= 1
                && out.captions.len() == 1
                && m.linking.provider_windows.len() == 1
            {
                let caption = out.captions.keys().next().unwrap();
                let fields = schedule
                    .fields
                    .iter()
                    .filter_map(|f| {
                        let p = &f.path;
                        if !matches!(f.kind.as_str(), "Control" | "Dialog")
                            || ui.codec(m, p) != "external"
                            || schedule.live.contains(p)
                            || schedule.images.contains(p)
                            || schedule.branches.contains_key(p)
                        {
                            return None;
                        }
                        let width = match f.axes.as_slice() {
                            [] => 1,
                            [(a, n)] if a == "i0" && p.ends_with("[i0]") => n.parse().ok()?,
                            _ => return None,
                        };
                        Some((p.clone(), (f.kind.clone(), width)))
                    })
                    .collect();
                let mut proofs = m.linking.provider_scripts.iter().filter_map(|source| {
                    group::inspect(source, entry, row.4[0], field, caption, &fields)
                });
                if let Some(proof) = proofs.next().filter(|_| proofs.next().is_none()) {
                    let key = binding_key(field, "Dialog");
                    let caption_key = binding_key(caption, "Control");
                    let mut adopt = String::new();
                    prelude.push_str(group::RUNTIME);
                    prelude.push('\n');
                    for member in &proof.members {
                        prelude.push_str(&member.code());
                        prelude.push('\n');
                        adopt += &format!("{}Adopt();\n", member.name());
                        out.readback.push(format!(
                            "    if (!{}Window(3)) {{ return false; }}",
                            member.name()
                        ));
                        out.signatures.push(member.note());
                    }
                    let guard = group::guard(&key, &caption_key);
                    published=published.replace(&format!("int umsp51{key}Epoch=-1;"),&format!("int umsp131{key}Fault=-1;\nint umsp51{key}Epoch=-1;"))
                        .replace(&format!("umsp51{key}Publishing=epoch;"),&format!("if (umsp51{key}Epoch==epoch || umsp51{key}PeerEpoch==epoch) {{ umsp131{key}Fault=epoch; }}\n    umsp51{key}Publishing=epoch;"))
                        .replace(&format!("umsp51{key}Id={field};"),&format!("umsp51{key}Id={field};\n        {adopt}"))
                        // Preflight once, before the first identity test. The second test
                        // checks the result of a deferred publication.
                        .replacen(&format!("if (!UMSP51{key}Identity())"),&format!("{guard}\n    if (!UMSP51{key}Identity())"),1)
                        .replace("@estimate","false");
                    out.signatures
                        .push(format!("Ordered dependency 131 {:?}", proof.order));
                    out.cohort = proof.members;
                }
            }
            prelude.push_str(&published.replace("@estimate", "true"));
            prelude.push('\n');
            if watched {
                edits.extend(guards);
                prelude.push_str(&observers);
            }
            // Keep the original six-part window signature when no new codec is linked.
            let host = (&row.0, &row.1, &row.2, &row.3, &row.4, &row.5);
            out.signatures.push(format!("{host:?} watched={watched}"));
            out.readback
                .push(format!("    if (!{name}Window(3)) {{ return false; }}"));
            out.windows.insert(field.clone(), (name, row.4));
        }
        if !edits.is_empty() {
            m.output.runtime.frames.script = prelude + &patch(script, edits)?;
        }
        Ok(out)
    }

    pub(super) fn configure(&self, router: &mut Router) {
        router
            .widgets
            .provider_windows
            .extend(self.cohort.iter().map(|m| (m.path.clone(), m.name())));
        router
            .widgets
            .provider_windows
            .extend(self.captions.clone());
        router.widgets.provider_windows.extend(
            self.windows
                .iter()
                .map(|(field, (symbol, _))| (field.clone(), symbol.clone())),
        );
    }

    pub(super) fn verify(
        &self,
        pipeline: &Pipeline<'_>,
        body: &Program,
    ) -> Result<Vec<String>, String> {
        let mut report = vec![];
        for m in &self.cohort {
            let name = m.name();
            let axes = if m.path.ends_with("[i0]") {
                vec![("i0".into(), m.width.to_string())]
            } else {
                vec![]
            };
            for (phase, id) in [(Phase::Save, 0), (Phase::Prepare, 2)] {
                let row = pipeline.plan.row(&m.path, &m.kind, axes.clone(), phase)?;
                let condition = if axes.is_empty() { "" } else { "i0==0 && " };
                let expected = Output {
                    code: format!("if ({condition}!{name}Window({id})) {{ return; }}"),
                    ..Default::default()
                };
                if !body.confirms(pipeline, &row, &expected)? {
                    return Err(format!("Missing publication pass {}", m.path));
                }
            }
            if !body
                .checks
                .contains(&format!("    if (!{name}Window(1)) {{ return false; }}"))
            {
                return Err("Lost publication preflight".into());
            }
            report.extend([m.note(), m.verdict()]);
        }
        let windows = self.windows.iter().map(|(f, (s, c))| (f, s, Some(*c)));
        let captions = self.captions.iter().map(|(f, s)| (f, s, None));
        for (field, symbol, counts) in windows.chain(captions) {
            let role = if counts.is_some() {
                "Dialog"
            } else {
                "Control"
            };
            for (phase, id) in [(Phase::Save, 0), (Phase::Prepare, 2)] {
                let row = pipeline.plan.row(field, role, vec![], phase)?;
                let expected = Output {
                    code: format!("if (!{symbol}Window({id})) {{ return; }}"),
                    ..Default::default()
                };
                if !body.confirms(pipeline, &row, &expected)? {
                    return Err(format!("Missing {phase:?} provider dialog {field}"));
                }
            }
            if !body
                .checks
                .contains(&format!("    if (!{symbol}Window(1)) {{ return false; }}"))
                || !self
                    .readback
                    .contains(&format!("    if (!{symbol}Window(3)) {{ return false; }}"))
            {
                return Err(format!("Missing external dialog validation {field}"));
            }
            if !self.cohort.is_empty() {
                report.push(group::ordered(role, field));
            } else if let Some(counts) = counts {
                report.push(verdict(field, counts));
            } else {
                report.push(format!("Partial\tControl\t{field}\tProvider caption. Checked publication, parent, per-seat flags, position and caption journal. Cross-epoch layer order and rendered text unverified."));
            }
        }
        Ok(report)
    }
}

fn verdict(field: &str, [together, earlier, independent]: [usize; 3]) -> String {
    let detail = format!("Provider publication. Same entry {together}, earlier {earlier}, independent or unknown {independent}. Presence, recipe, seat visibility, priority and channel checked.");
    // Restoring siblings from independent save fields can reorder even
    // jointly created windows. A single authored layer has no such tie.
    if together == 1 && earlier == 0 && independent == 0 {
        format!("Supported\tDialog\t{field}\t{detail} Physical slot retained across same-epoch rollback.")
    } else {
        format!("Partial\tDialog\t{field}\t{detail} Cross-epoch order against sibling windows not proved.")
    }
}

#[test]
fn identity_does_not_prove_global_layer_order() {
    for (counts, expected) in [
        ([1, 0, 0], "Supported"),
        ([3, 1, 0], "Partial"),
        ([3, 0, 0], "Partial"),
        ([0, 1, 0], "Partial"),
        ([3, 0, 1], "Partial"),
        ([15, 1, 1], "Partial"),
    ] {
        assert_eq!(
            verdict("hud.panel", counts).split('\t').next(),
            Some(expected)
        );
    }
}
