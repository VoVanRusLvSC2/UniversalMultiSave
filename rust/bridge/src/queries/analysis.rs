//! Thin adapter from the transitional host. The analysis can also run
//! without Python, using exactly the same frontend, scope and cache.
use super::{policy, Files, RecoverySession, RESULTS};
use crate::catalog::RecoveryFrontend;
use pyo3::{exceptions::PyValueError, prelude::*};
use serde_json::Value;
use std::path::PathBuf;
use ums_recovery::analysis::worker;
use ums_recovery::{
    analysis::{
        objects::{Clocks, Objects},
        triggers::{EventSite, Periodic, Registrations, Startup},
        Analysis,
    },
    Failure,
};

#[pyclass(frozen, module = "_ums_native")]
pub(crate) struct RecoveryAnalysis {
    api: Py<RecoveryFrontend>,
    session: Py<RecoverySession>,
    disabled: bool,
    folder: Option<Files>,
}

type Placed = (
    Vec<i64>,
    Vec<i64>,
    Vec<String>,
    Vec<i64>,
    Vec<ums_galaxy::events::rewind::Listener>,
);
type Screens = (Vec<String>, Vec<String>, Vec<String>);
type Observed = (bool, bool, bool, bool, bool);
type Options = (bool, bool, bool, bool, bool);
mod events;
type EventResult = (
    String,
    String,
    String,
    Vec<ums_map::gui::document::scripts::TextEdit>,
);
type Statements = Vec<(usize, usize, String)>;

fn decode_error(e: serde_json::Error) -> PyErr {
    PyValueError::new_err(e.to_string())
}

impl RecoveryAnalysis {
    pub(crate) fn with<T: Send>(
        &self,
        py: Python<'_>,
        fnc: impl FnOnce(&mut Analysis<'_>) -> Result<T, Failure> + Send,
    ) -> PyResult<T> {
        self.session.get().run(py, move |session| {
            fnc(&mut Analysis {
                frontend: &self.api.get().0,
                worker: session,
                cache: &RESULTS,
                policy: policy(self.disabled, &self.folder),
            })
        })
    }
    /// Reuse both warmed VMs inside one GIL-free compiler invocation. Avoid
    /// waiting on a nested lock if another task already holds the worker.
    pub(crate) fn paired<T: Send>(
        &self,
        ast: &Self,
        py: Python<'_>,
        run: impl FnOnce(&mut Analysis<'_>, &mut Analysis<'_>) -> Result<T, Failure> + Send,
    ) -> PyResult<T> {
        self.with(py, move |tree| {
            let mut worker = ast
                .session
                .get()
                .0
                .try_lock()
                .map_err(|_| Failure::Query("Recovery worker already in use".into()))?;
            run(
                tree,
                &mut Analysis {
                    frontend: &ast.api.get().0,
                    worker: &mut worker,
                    cache: &RESULTS,
                    policy: policy(ast.disabled, &ast.folder),
                },
            )
        })
    }

    fn json(
        &self,
        py: Python<'_>,
        fnc: impl FnOnce(&mut Analysis<'_>) -> Result<Value, Failure> + Send,
    ) -> PyResult<String> {
        self.with(py, move |ctx| fnc(ctx).map(|v| v.to_string()))
    }
}

#[pymethods]
impl RecoveryAnalysis {
    #[new]
    #[pyo3(signature=(api,session,disabled,folder=None))]
    fn new(
        api: Py<RecoveryFrontend>,
        session: Py<RecoverySession>,
        disabled: bool,
        folder: Option<PathBuf>,
    ) -> Self {
        Self {
            api,
            session,
            disabled,
            folder: folder.map(Files),
        }
    }
    fn entry(&self, py: Python<'_>, source: &str) -> PyResult<Option<(usize, usize, usize)>> {
        self.with(py, |a| a.entry(source))
    }
    fn publish_labels(
        &self,
        py: Python<'_>,
        source: &str,
        libraries: Vec<String>,
        tracked: bool,
    ) -> PyResult<(String, Claims)> {
        self.with(py, |a| a.scroll_publications(source, &libraries, tracked))
    }
    fn placed_plan(
        &self,
        py: Python<'_>,
        source: &str,
        points: Vec<i64>,
        units: std::collections::HashSet<String>,
    ) -> PyResult<(
        ums_galaxy::events::rewind::Facts,
        Vec<ums_galaxy::events::rewind::Listener>,
    )> {
        self.with(py, |a| {
            let facts = a.rewind_facts(source, points)?;
            let placed = ums_galaxy::events::rewind::placed(&facts, &units);
            Ok((facts, placed))
        })
    }

    fn rewind_facts(&self, py: Python<'_>, source: &str, points: Vec<i64>) -> PyResult<String> {
        self.json(py, |a| {
            a.rewind_facts(source, points)
                .map(|facts| serde_json::json!(facts))
        })
    }

    fn rewind_handlers(
        &self,
        py: Python<'_>,
        adapter: &str,
        request: &str,
        modes: std::collections::HashMap<String, String>,
    ) -> PyResult<events::RewindResult> {
        let (facts, required): (
            ums_galaxy::events::rewind::Facts,
            Vec<ums_galaxy::events::rewind::Listener>,
        ) = serde_json::from_str(request).map_err(decode_error)?;
        let registered = self.with(py, |a| a.registered_handlers(adapter))?;
        let patch = py
            .allow_threads(|| {
                ums_galaxy::events::rewind::plan(adapter, registered, facts, &required, &modes)
            })
            .map_err(PyValueError::new_err)?;
        Ok((
            patch.code,
            patch.report,
            patch.before,
            patch.restore,
            patch.install,
        ))
    }
    fn visual_factories(
        &self,
        py: Python<'_>,
        main: &str,
        delays: std::collections::BTreeSet<String>,
        files: Vec<String>,
    ) -> PyResult<ums_recovery::analysis::factories::Factories> {
        self.with(py, move |a| a.visual_factories(main, &delays, &files))
    }

    fn marker_inventory(
        &self,
        py: Python<'_>,
        source: &str,
        scalar: bool,
        strict: &Bound<'_, PyAny>,
    ) -> PyResult<crate::markers::Handlers> {
        use ums_recovery::analysis::markers::Mode;
        let mode = if strict.extract::<String>().is_ok_and(|s| s == "readback") {
            Mode::Readback
        } else if strict.extract::<bool>()? {
            Mode::Strict
        } else {
            Mode::Discover
        };
        let inventory = self.with(py, |a| a.marker_inventory(source, scalar, mode))?;
        Ok((inventory.calls, inventory.timed))
    }

    fn objective_pings(
        &self,
        py: Python<'_>,
        source: &str,
        catalog: &Bound<'_, pyo3::types::PyDict>,
    ) -> PyResult<(String, Vec<String>)> {
        let plan = self.with(py, |a| a.marker_plan(source))?;
        if plan.fields.is_empty() {
            return Ok((String::new(), vec![]));
        }
        let clocks = crate::markers::clocks(catalog)?;
        py.allow_threads(|| {
            ums_galaxy::markers::emit(plan.fields, &clocks, &plan.checked, &plan.finite)
        })
        .map_err(PyValueError::new_err)
    }

    fn marker_clocks(
        &self,
        py: Python<'_>,
        original: &str,
        units: [String; 2],
        libraries: Vec<String>,
        fields: std::collections::HashSet<String>,
        existing: usize,
    ) -> PyResult<crate::markers::Updates> {
        let result = self.with(py, |a| {
            a.marker_clocks(original, units, &libraries, &fields, existing)
        })?;
        let [main, code] = result.units;
        let changes = result
            .clocks
            .into_iter()
            .map(|(name, c)| (name, c.id, c.span, c.model))
            .collect();
        Ok((main, code, changes))
    }

    fn marker_drops(&self, py: Python<'_>, source: &str, fields: Vec<String>) -> PyResult<String> {
        self.with(py, |a| a.marker_drops(source, &fields))
    }

    fn bind_events(&self, py: Python<'_>, source: String, xml: &str) -> PyResult<EventResult> {
        let patch = self.with(py, |a| {
            ums_map::gui::document::events::project(a, xml, source)
        })?;
        let out = patch.output;
        Ok((out.code, out.runtime, out.diagnostics, patch.scripts))
    }
    #[pyo3(signature=(source,xml,entry=None))]
    fn bind_clocks(
        &self,
        py: Python<'_>,
        source: &str,
        xml: &str,
        entry: Option<String>,
    ) -> PyResult<events::ClockResult> {
        let (plan, updates, additions) = self.with(py, |a| {
            if entry.is_some() {
                return Ok((
                    a.project_clocks(source, Default::default(), entry)?,
                    vec![],
                    String::new(),
                ));
            }
            let patch = ums_map::gui::document::clocks::project(xml, source, a)?;
            Ok((patch.plan, patch.updates, patch.additions))
        })?;
        let out = plan.output;
        Ok((
            out.code,
            out.runtime,
            out.diagnostics,
            updates,
            additions,
            plan.keys,
        ))
    }
    fn binding_sites(
        &self,
        py: Python<'_>,
        source: &str,
        snippet: bool,
    ) -> PyResult<Vec<EventSite>> {
        self.with(py, |a| a.binding_sites(source, snippet))
    }
    fn periodic_site(
        &self,
        py: Python<'_>,
        source: &str,
        owner: &str,
        event: &str,
    ) -> PyResult<Option<Periodic>> {
        self.with(py, |a| a.periodic_site(source, owner, event))
    }
    fn idle_calls(&self, py: Python<'_>, actions: &str, body: &str) -> PyResult<worker::Parked> {
        self.with(py, |a| a.idle_calls(actions, body))
    }
    fn bank_aliases(
        &self,
        py: Python<'_>,
        actions: &str,
        decl: &str,
        source: &str,
    ) -> PyResult<String> {
        self.with(py, |a| a.bank_aliases(actions, decl, source))
    }
    fn private_timers(
        &self,
        py: Python<'_>,
        decl: &str,
        initial: &str,
        actions: &str,
    ) -> PyResult<std::collections::HashSet<String>> {
        self.with(py, |a| a.private_timers(decl, initial, actions))
    }
    fn entry_values(
        &self,
        py: Python<'_>,
        identity: (String, u32),
        parts: (String, String, String),
        timers: std::collections::HashSet<String>,
        rectangles: bool,
    ) -> PyResult<worker::Initial> {
        let (decl, initial, actions) = parts;
        self.with(py, |a| {
            a.initialize(
                (&identity.0, identity.1),
                &decl,
                &initial,
                &actions,
                &timers,
                rectangles,
            )
        })
    }
    fn guarded_entry(
        &self,
        py: Python<'_>,
        kind: &str,
        args: &str,
        body: &str,
    ) -> PyResult<(String, ums_galaxy::frames::entry::Prologue)> {
        self.with(py, |a| a.guarded_entry(kind, args, body))
    }
    fn unit_cells(
        &self,
        py: Python<'_>,
        actions: &str,
        aliases: Vec<(String, String)>,
    ) -> PyResult<Option<(String, Vec<String>)>> {
        self.with(py, |a| a.unit_cells(actions, &aliases))
    }
    fn sound_references(
        &self,
        py: Python<'_>,
        actions: &str,
        decl: &str,
    ) -> PyResult<ums_galaxy::frames::audio::Bound> {
        self.with(py, |a| a.sound_references(actions, decl))
    }
    fn pin_scroll(&self, py: Python<'_>, actions: &str, decl: &str) -> PyResult<(String, String)> {
        self.with(py, |a| a.scrolling(actions, decl))
    }
    fn pin_portraits(
        &self,
        py: Python<'_>,
        actions: &str,
        decl: &str,
    ) -> PyResult<(String, String)> {
        self.with(py, |a| a.portraits(actions, decl))
    }
    fn transient_panel(
        &self,
        py: Python<'_>,
        actions: &str,
        body: &str,
    ) -> PyResult<(String, Vec<String>)> {
        self.with(py, |a| a.transient_panel(actions, body))
    }
    fn scroll_targets(&self, py: Python<'_>, actions: &str) -> PyResult<Vec<Vec<usize>>> {
        self.with(py, |a| a.scroll_targets(actions))
    }
    fn statements(&self, py: Python<'_>, source: &str) -> PyResult<Statements> {
        self.with(py, |a| a.statements(source))
    }
    fn calls(
        &self,
        py: Python<'_>,
        source: String,
        names: Vec<String>,
        exclude_local: bool,
    ) -> PyResult<String> {
        self.json(py, |a| a.calls(source, names, exclude_local))
    }
    fn vision(
        &self,
        py: Python<'_>,
        source: String,
        placed: &str,
        anonymous: bool,
    ) -> PyResult<String> {
        let placed = serde_json::from_str(placed).map_err(decode_error)?;
        self.json(py, |a| a.vision(source, placed, anonymous))
    }
    fn selectors(
        &self,
        py: Python<'_>,
        original: String,
        code: String,
        runtime: String,
        libraries: Vec<String>,
        regions: Vec<i64>,
    ) -> PyResult<ums_galaxy::events::selectors::Output> {
        self.with(py, move |a| {
            a.selectors(&original, code, runtime, &libraries, &regions)
        })
    }

    fn named_selectors(
        &self,
        py: Python<'_>,
        original: String,
        code: String,
        runtime: String,
        libraries: Vec<String>,
        regions: (Vec<i64>, Vec<String>),
    ) -> PyResult<ums_galaxy::events::named::Output> {
        self.with(py, move |a| {
            a.named_selectors(&original, code, runtime, &libraries, &regions.0, &regions.1)
        })
    }

    fn camera_bounds(
        &self,
        py: Python<'_>,
        units: Vec<String>,
    ) -> PyResult<Option<(Vec<String>, usize)>> {
        self.with(py, move |a| a.camera_bounds(units))
    }

    fn map_vision<'py>(
        &self,
        args: &Bound<'py, pyo3::types::PyDict>,
    ) -> PyResult<Option<crate::vision::Patch<'py>>> {
        let request = crate::vision::project(args)?;
        let py = args.py();
        self.with(py, |a| a.map_vision(request))?
            .map(|(key, out)| Ok((key, crate::vision::bound(py, out)?)))
            .transpose()
    }

    fn declarations(
        &self,
        py: Python<'_>,
        source: &str,
        sizes: Vec<(String, i32)>,
        all_globals: bool,
        allow_fragment: bool,
    ) -> PyResult<Option<Vec<ums_galaxy::storage::Field>>> {
        self.with(py, |a| {
            a.declarations(source, sizes, all_globals, allow_fragment)
        })
    }

    fn named_vision(
        &self,
        py: Python<'_>,
        source: String,
        labels: Vec<String>,
    ) -> PyResult<Vec<(String, Vec<String>)>> {
        self.with(py, |a| a.named_vision(source, labels))
    }

    fn fixed_vision<'py>(
        &self,
        py: Python<'py>,
        source: String,
        rows: &Bound<'py, PyAny>,
        complete: bool,
    ) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        let fields = crate::vision::fields(rows)?;
        let result = self.with(py, |a| a.fixed_vision(source, &fields, complete))?;
        let out = pyo3::types::PyDict::new(py);
        for (field, recipe) in result {
            out.set_item(field, recipe)?;
        }
        Ok(out)
    }

    fn vision_rules<'py>(
        &self,
        py: Python<'py>,
        source: &str,
        rows: &Bound<'py, PyAny>,
        regions: (Vec<i32>, Vec<i32>),
        whole: bool,
        lowered: Option<Vec<String>>,
    ) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        use ums_recovery::analysis::sight::Check;
        let fields = crate::vision::fields(rows)?;
        let mode = match lowered.as_deref() {
            Some(s) if whole => Check::Whole(s),
            Some(s) => Check::Lowered(s),
            None => Check::Original,
        };
        let result = self.with(py, |a| {
            a.vision_rules(source, &fields, &regions.0, &regions.1, mode)
        })?;
        let out = pyo3::types::PyDict::new(py);
        for (name, count, recipe) in result {
            out.set_item(name, (count, crate::vision::codes(py, &recipe)?))?;
        }
        Ok(out)
    }

    fn bind_vision<'py>(
        &self,
        registry: &crate::vision::VisionRegistry,
        args: &Bound<'py, pyo3::types::PyDict>,
    ) -> PyResult<Option<crate::vision::Program<'py>>> {
        let input = crate::vision::binding_input(args)?;
        let py = args.py();
        self.with(py, |a| a.bind_vision(&registry.0, input))?
            .map(|output| crate::vision::bound(py, output))
            .transpose()
    }
    fn trigger_sites(&self, py: Python<'_>, source: &str) -> PyResult<Registrations> {
        self.with(py, |a| a.trigger_sites(source))
    }
    fn factories(&self, py: Python<'_>, source: String, clocks: Vec<String>) -> PyResult<String> {
        self.json(py, |a| a.factories(source, clocks))
    }
    #[pyo3(signature=(source,folder=None))]
    fn user_fields(
        &self,
        py: Python<'_>,
        source: String,
        folder: Option<PathBuf>,
    ) -> PyResult<ums_map::user_fields::Selection> {
        self.with(py, |ast| {
            ums_map::user_fields::select(ast, &source, folder.as_deref())
        })
    }
    fn tables(&self, py: Python<'_>, source: String) -> PyResult<String> {
        self.json(py, |ast| ast.tables(source))
    }
    fn read_only_areas(
        &self,
        py: Python<'_>,
        sources: Vec<String>,
        candidates: std::collections::BTreeMap<String, Vec<i32>>,
        placed: Vec<i32>,
    ) -> PyResult<std::collections::BTreeSet<String>> {
        self.with(py, move |ast| {
            ast.read_only_areas(sources, candidates, &placed)
        })
    }
    #[pyo3(signature=(source,regions=None))]
    fn startup_input(
        &self,
        py: Python<'_>,
        source: String,
        regions: Option<Vec<i64>>,
    ) -> PyResult<String> {
        self.json(py, |a| a.startup_input(source, regions))
    }
    #[allow(clippy::too_many_arguments)]
    fn startup(
        &self,
        py: Python<'_>,
        source: String,
        clocks: Vec<String>,
        timers: Vec<String>,
        placed: Placed,
        ui: Screens,
        observe: Observed,
        options: Options,
    ) -> PyResult<String> {
        let (regions, points, names, units, listeners) = placed;
        let (unused, linked, screens) = ui;
        let (observe_timers, observe_ranges, observe_players, observe_bounds, filters) = observe;
        let (variable_units, library, modes, dynamic_circles, replacement_owners) = options;
        let facts = Startup {
            clocks,
            timers,
            regions,
            points,
            names,
            units,
            listeners,
            unused,
            linked_unused: linked.into_iter().collect(),
            screens,
            observe_timers,
            observe_ranges,
            observe_players,
            // Only the native map compiler installs the EventPlayer wrappers.
            observe_event_player: false,
            observe_bounds,
            filters,
            variable_units,
            library,
            modes,
            dynamic_circles,
            replacement_owners,
        };
        self.json(py, |a| a.startup(source, facts))
    }
    #[pyo3(signature=(source,kind,names=None,retire=false))]
    fn objects(
        &self,
        py: Python<'_>,
        source: String,
        kind: &str,
        names: Option<Vec<String>>,
        retire: bool,
    ) -> PyResult<String> {
        let task = match kind {
            "boards" => Objects::BoardFamilies(names.unwrap_or_default()),
            "private_boards" => Objects::PrivateBoards,
            "objectives" => Objects::OwnedObjectives,
            "members" => Objects::ObjectiveMembers(names.unwrap_or_default()),
            "countdown" => Objects::PrivateCountdown(retire),
            "regions" => Objects::RegionBatches,
            "moved" => Objects::MovedRegions,
            "panels" => Objects::PanelStamps,
            "table" => Objects::TableSchema,
            _ => return Err(PyValueError::new_err("Unknown Recovery object category")),
        };
        self.json(py, |a| a.objects(source, task))
    }
    fn origins(
        &self,
        py: Python<'_>,
        source: String,
        dimensions: Vec<(String, usize)>,
        external: Vec<String>,
        dialog: bool,
        audit: bool,
    ) -> PyResult<String> {
        self.json(py, |a| {
            a.origins(source, dimensions, external, dialog, audit)
        })
    }
    fn clock_ages(
        &self,
        py: Python<'_>,
        library: String,
        source: String,
        observed: Vec<(String, Vec<String>)>,
    ) -> PyResult<String> {
        self.json(py, |a| a.clocks(library, source, Clocks::Ages(observed)))
    }
    fn imported_clocks(
        &self,
        py: Python<'_>,
        library: String,
        source: String,
        requested: Vec<String>,
    ) -> PyResult<String> {
        self.json(py, |a| {
            a.clocks(library, source, Clocks::Imported(requested))
        })
    }
    fn popup(
        &self,
        py: Python<'_>,
        declarations: &str,
        actions: &str,
        image: bool,
    ) -> PyResult<String> {
        self.json(py, |a| a.popup(declarations, actions, image))
    }
    fn parent(&self, py: Python<'_>, source: String, parent: &str) -> PyResult<String> {
        self.json(py, |a| a.parent(source, parent))
    }
}

use pyo3::types::PyDict;
use ums_galaxy::frames::scroll::{self, Claims};

#[pyfunction]
pub(super) fn committed_labels(
    scripts: &Bound<'_, PyAny>,
    children: &Bound<'_, PyDict>,
    builders: &Bound<'_, PyDict>,
) -> PyResult<Claims> {
    let claims: Claims = scripts.getattr("scroll_labels")?.extract()?;
    if claims.is_empty() {
        return Ok(claims);
    }
    let mut hosts = std::collections::HashMap::new();
    let mut entries = scroll::Children::new();
    let mut sites = std::collections::HashMap::new();
    let waits = scripts.getattr("wait_control_sites")?;
    for (field, (owner, _, _, _)) in &claims {
        if let Some(body) = builders.get_item(owner)? {
            hosts.insert(owner.clone(), body.extract()?);
        }
        if let Some(row) = children.get_item(field)? {
            entries.insert(
                field.clone(),
                (row.get_item(0)?.extract()?, row.get_item(1)?.extract()?),
            );
        }
        if let Some(values) = waits
            .call_method1("get", (field,))?
            .extract::<Option<Vec<String>>>()?
        {
            sites.insert(field.clone(), values);
        }
    }
    Ok(scroll::committed(
        claims,
        &sites,
        &scripts.getattr("include_names")?.extract()?,
        &entries,
        &hosts,
    ))
}
