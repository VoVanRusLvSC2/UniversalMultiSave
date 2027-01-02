//! Select one physical UI registry per scenario. Provider widgets, registered
//! factories and special frame owners retain their dedicated transfer paths.
use super::{ui::Routes, Module, Schedule};
use ums_galaxy::transfer::widget_graph::{Graph, FORWARD};

pub(super) fn select(m: &mut Module, ui: &mut Routes, schedule: &mut Schedule) -> Option<Graph> {
    let vacancy = super::transfer_paths(&m.empty_ui).ok()?;
    let fields = schedule
        .fields
        .iter()
        .filter(|f| {
            matches!(f.kind.as_str(), "Dialog" | "Control") && !vacancy.contains(f.path.as_str())
        })
        .collect::<Vec<_>>();
    if fields.is_empty()
        || !ui.shared.is_empty()
        || !m.panels.families.is_empty()
        || !m.linking.startup.fields.is_empty()
        || !m.linking.provider_windows.is_empty()
        || !m.linking.xml_owners.initial_frames.is_empty()
        || !m.empty_ui["external"].as_object()?.is_empty()
        || !ui.registered.indexed_borrows.is_empty()
        || fields.iter().any(|f| {
            ui.registered.owns(&f.path)
                || ui.staged.kind(&f.path).is_some()
                || m.linking
                    .imports
                    .contains(f.path.split(['.', '[']).next().unwrap())
                || f.axes
                    .iter()
                    .any(|(_, bound)| bound.parse::<u32>().is_err())
        })
    {
        return None;
    }
    // Earlier analysis can already have committed writes to an ownership
    // journal. Preserve its declarations, implementations and transfer path.
    if [&m.output.code, &m.output.runtime.frames.script]
        .iter()
        .any(|body| {
            [
                "UMSF48_Handoff",
                "UMSF49_ArtHandoff",
                "UMSF50_GridClaim",
                "UMSF50_Publish",
            ]
            .iter()
            .any(|name| body.contains(name))
        })
    {
        return None;
    }
    // Never claim a closed allocation domain with unobserved producers.
    if m.includes.iter().any(|(_, s)| {
        [
            "DialogCreate",
            "DialogControlCreate",
            "CreateDialogItem",
            "DialogControlHookup",
            "DialogDestroy",
            "DialogControlDestroy",
        ]
        .iter()
        .any(|op| s.contains(op))
    }) {
        return None;
    }
    let source = &m.entry.source;
    let ordinary = fields
        .iter()
        .any(|f| ui.existing.drawing_candidate(&f.path) && ui.existing.kind(&f.path).is_some());
    if (!ordinary
        && !source.contains("DialogDestroyAll")
        && !source.contains("DialogControlHookup"))
        || !Graph::closed(source, &schedule.fields)
    {
        return None;
    }
    let code = &mut m.output.code;
    let frames = &mut m.output.runtime.frames.script;
    let graph = Graph::plan(code, frames, &schedule.fields)?;
    let prefix = code.len() - code.trim_start_matches('\u{feff}').len();
    code.insert_str(prefix, FORWARD);
    // Keep the original typed schedule and key order. All active UI slots now
    // bind to graph nodes, so no separate factory may create a second handle.
    for field in fields {
        m.linking.sparse.remove(&field.path);
    }
    schedule.images.clear();
    *ui = Routes::default();
    m.linking.xml_owners = Default::default();
    Some(graph)
}
