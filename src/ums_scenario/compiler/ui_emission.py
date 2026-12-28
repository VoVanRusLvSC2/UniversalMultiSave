"""Emit UI helpers in dependency order while preserving bank signature order."""
from .ui_candidates import Origin, slots as candidate_slots
from dataclasses import dataclass, field

from ..analysis.ui_graph import UIGraph
from ..presentation import binding_key
from ..templates import galaxy
from . import shared_ui
from .fixed_windows import check_window_slots


@dataclass
class UIEmission:
    """One compilation only. Binding discovers new window families in stages."""

    graph: UIGraph
    rows: list
    report: list
    lines: list
    checks: list
    _window_graph_emitted: bool = field(default=False, init=False)

    def _require_window_graph(self):
        if not self._window_graph_emitted:
            self.lines.append(galaxy("WindowGraph49"))
            self._window_graph_emitted = True

    def prepare_windows(self, shared_recipes, signature):
        lines, rows = self.lines, self.rows
        verified_windows = shared_recipes.windows if shared_recipes else set()
        if self.graph.edges or verified_windows:
            self._require_window_graph()
        if shared_recipes and shared_recipes.derived_art:
            lines.append(galaxy("OverlayImage50"))
        if verified_windows:
            signature = (signature, "shared-window49", sorted(verified_windows),sorted(shared_recipes.retired))
            for path, _, dims in rows:
                if path in verified_windows:
                    lines.append(shared_ui.window_validator(path, int(dims[0][1]) if dims else 1))
        return signature

    def emit_owners(self, signature):
        graph, lines, checks = self.graph, self.lines, self.checks
        if graph.cursor_owners or graph.private_windows:
            self._require_window_graph()
        if graph.art_history:
            lines.append(galaxy("FixedWindow49"))
            from . import art_order
            lines.append(art_order.history(graph.art_history))
            for parent in sorted(graph.art_history):
                lines.append(galaxy("ArtPrepare49").replace("@key", binding_key(parent, "Dialog"))
                             .replace("@owner",parent))
            if len(graph.art_history) > 1:
                lines.append(art_order.order(graph.art_history))
                checks.append("    if (!UMSF49_ArtOrder(1)) { return false; }")
                signature = (signature, "art-order49", sorted(graph.art_history))
            signature = (signature, "art-history49", sorted(graph.art_history))
        if graph.private_windows:
            lines.append(galaxy("PrivateWindow49"))
            signature = (signature, "private-window49", sorted(graph.private_windows.items()))
        if graph.cursor_owners:
            lines.append(galaxy("CursorOwner49"))
            signature = (signature, "cursor-owner49", sorted(graph.cursor_owners.items()))
        return signature

    def emit_fixed_windows(self, signature):
        graph, lines = self.graph, self.lines
        if graph.fixed_windows:
            self._require_window_graph()
        check_window_slots(self.rows, graph.windows.keys() | graph.fixed_windows.keys(),
                           self.checks, self.report)
        if graph.fixed_windows or graph.atomic_windows:
            if graph.atomic_windows:
                lines.append(galaxy("AtomicWindow50"))
                signature = (signature, "atomic-window50", sorted(graph.atomic_windows.items()))
                if graph.once_windows:
                    signature = (signature, "once-window50", sorted(graph.once_windows.items()))
            if not graph.art_history:
                lines.append(galaxy("FixedWindow49"))
            if graph.fixed_cells or graph.atomic_windows:
                lines.append(galaxy("FixedCell49"))
                signature = (signature, "fixed-cells49", sorted(graph.fixed_cells.items()))
            signature = (signature, "fixed-surface49", sorted(graph.fixed_windows.items()))
        return signature

    def emit_controls(self, signature, shared, shared_recipes, parts, positioned,
                      displaced, live_links):
        graph, lines, report = self.graph, self.lines, self.report
        rows, checks = self.rows, self.checks
        if shared:
            checks.extend(shared_ui.transfer(path, t, loops, "Check", False, shared_recipes)
                          for path, t, loops in rows if path in shared)
        if shared_recipes and (shared_recipes.raw_buttons or shared_recipes.native_labels):
            signature = (signature, "shared-native49", sorted(shared_recipes.raw_buttons),sorted(shared_recipes.native_labels))
        if shared_recipes and shared_recipes.edits:
            signature = (signature, "shared-edit49", sorted(shared_recipes.edits))
        if shared_recipes and shared_recipes.broadcast_buttons:
            signature = (signature, "broadcast-buttons50", sorted(shared_recipes.broadcast_buttons))
        if shared_recipes and (
            shared_recipes.broadcast_buttons or shared_recipes.seat_captions
            or shared_recipes.lists or shared_recipes.edits or shared_recipes.artwork
            or shared_recipes.raw_buttons or shared_recipes.native_labels
        ):
            if not any("void UMSL47_ForgetControl(" in line for line in lines):
                lines.append(galaxy("ForgetControl"))
            signature = (signature, "shared-artwork49", sorted(shared_recipes.artwork.items()))
        if shared_recipes and shared_recipes.stock and not positioned:
            lines.append(galaxy("StockPosition"))
        if parts or graph.profiles or graph.registered or graph.built or (shared_recipes and shared_recipes.stock):
            lines.append(galaxy("GraphControl49"))
        if parts:
            lines.append(galaxy("StockPart50"))
        if shared_recipes and shared_recipes.seat_captions:
            signature = (signature, "shared-seat-caption50", sorted(shared_recipes.seat_captions))
            lines.append(galaxy("SharedSeatCaption50"))
        if shared_recipes and shared_recipes.lists:
            signature = (signature, "shared-list50", sorted(shared_recipes.lists.items()))
            for field, (kind, count) in sorted(shared_recipes.lists.items()):
                lines.append(galaxy("SharedList50").replace("@key", binding_key(field, "Control"))
                             .replace("@kind",kind).replace("@rows",str(count)))
        if graph.builder_lists:
            signature = (signature, "builder-lists50", sorted(graph.builder_lists.items()))
        if (shared_recipes and shared_recipes.lists) or graph.builder_lists or any(row.startswith("RegisteredRows50\t") for row in report):
            lines.append(galaxy("RegisteredList50"))
        if graph.panel_routes:
            lines.append(galaxy("PanelAnchor49"))
        from .registered_ui import emit_samples
        signature = emit_samples(graph, lines, signature)
        if displaced:
            lines.append(galaxy("DisplacedControls48"))
            if graph.profiles.intersection(displaced):
                lines.append(galaxy("GraphHistory49"))
            signature = (signature, "displaced48", sorted(displaced.items()))
            for path, count in sorted(displaced.items()):
                report.append(f"Displaced48\tControl\t{path}\t{live_links[path]}\t{count}")
        if live_links:
            signature = (signature, "live-owners48", sorted(live_links.items()))
        return signature

    def certify_controls(self, source, scripts, fixed_triggers, children, builders, raw,
                         displaced, retained, cursor_tree, profiles):
        """Check child ownership before admitting the parent reconstruction."""
        graph, rows, report = self.graph, self.rows, self.report
        lines, checks = self.lines, self.checks
        from ..verification.graph_controls import built_controls
        if children:
            from ..verification.click_routes import describe_children
            describe_children(source, fixed_triggers, children, report)
        from ..analysis.scroll_labels import committed_labels
        scroll = committed_labels(scripts, children, builders)
        built_controls(source, report, graph, raw, children, scripts.include_names,
                       scripts.staged_bindings, fixed_triggers, rows, ui_excluded=displaced, retained=retained, scroll=scroll, cursor_tree=cursor_tree)
        certified_decorations = {r.split("\t")[2] for r in report if r.startswith("CursorStartup49\t")} & profiles.keys()
        for entry in tuple(report):
            if entry.startswith("CursorGuard49\t"):
                _,_,child,parent=entry.split("\t")
                if child in certified_decorations or (child in graph.built and graph.built[child][2]=="Raw48"):
                    graph.cursor_owners[child]=parent
                    report.append(f"CursorOwner49\tControl\t{child}\t{parent}")

    def bind_art(self, signature, art_windows, private, builders, eligible, handoffs, closed_windows):
        graph, report = self.graph, self.report
        from ..verification import window_art
        art_recipes = {}
        for parent in sorted((art_windows & private & builders.keys() & eligible) - graph.windows.keys()):
            graph.private_windows[parent]=()
            if handoffs is not None and handoffs.bind_art(parent):
                graph.art_history.add(parent)
                report.append(f"ArtHistory49\tDialog\t{parent}")
            art_recipes[parent] = window_art.describe(parent, builders[parent])
            report.append(f"ArtWindow49\tDialog\t{parent}\t{art_recipes[parent]}")
        if graph.art_history and graph.art_history==art_windows:
            from .art_order import certify
            certify(report, graph.art_history)
        if art_recipes:
            signature = (signature, "window-art49", sorted(art_recipes.items()))
        pending_windows = candidate_slots(report, Origin.BUILDER)
        for parent,members in closed_windows.items():
            if parent not in private or len(members)!=1 or members[0] not in graph.inherited_labels:
                continue
            slot = pending_windows.get(parent)
            if slot is None or parent not in builders:
                continue
            child=members[0]
            graph.private_windows[parent]=(child,)
            report[slot]=f"Supported\tDialog\t{parent}\tPrivate window with staged child. Lifetime, visibility and flags checked."
            report.append(f"PrivateWindow49\tDialog\t{parent}\t{child}")
        return signature

    def bind_layout(self, signature, source, scripts, fixed_triggers, children, builders,
                    private, specialized, live_links, stock_checks, closed_windows,
                    selector_windows, clock_keys, position_panels, positioned, displaced):
        graph, rows, report = self.graph, self.rows, self.report
        lines, checks = self.lines, self.checks
        if children:
            from . import selector_arrays
            selector_arrays.bind(source, rows, scripts, fixed_triggers, children, graph, report,
                                 specialized | live_links.keys() | graph.delayed_clicks.keys())
            if graph.selectors:
                signature = (signature, "selector-arrays49", sorted(graph.selectors.items()))
                selector_arrays.emit(graph.selectors, lines, checks, stock_checks)
            if graph.selectors or closed_windows:
                selector_arrays.bind_windows(selector_windows, graph, builders, private, children, rows,
                                             scripts, report, lines, closed_windows)
        signature = self.emit_owners(signature)
        if graph.windows or (graph.built and builders):
            from .fixed_windows import bind as bind_fixed_windows
            graph.fixed_windows = bind_fixed_windows(source, graph, report, fixed_triggers,
                                                     scripts.include_names, rows, lines, builders, clock_keys)
            signature = self.emit_fixed_windows(signature)
        if graph.fixed_windows:
            from .native_panels import bind as bind_native_panels
            signature = bind_native_panels(source, graph, live_links, fixed_triggers, scripts.include_names,
                                           report, lines, position_panels, positioned, signature)
        if graph.inherited_labels:
            lines.append(galaxy("StagedInheritance49"))
            signature=(signature,"inherited-label49",sorted(graph.inherited_labels))
        if any(r.startswith("BranchOwner49\t") for r in report) and "umsBranchRepair49" not in scripts.roots:
            from .branch_factories import bind_order
            from ..frontend.recovery_ast import index as branch_index
            bind_order(branch_index(source)["widgets"], graph, report, rows, set(displaced))
            if graph.branch_runs:
                signature=(signature,"branch-order49",graph.branch_runs)
        return signature

    def bind_images(self, signature, source, scripts, fixed_triggers, builders, eligible,
                    specialized, live_links, positioned, conflicts, startup_callbacks, private, children):
        graph, rows, report = self.graph, self.rows, self.report
        lines, checks = self.lines, self.checks
        from .image_cells import bind
        graph.image_cells = bind(source, scripts, fixed_triggers, builders.keys() & eligible,
                                 rows, report, specialized | live_links.keys() | positioned, conflicts)
        if graph.image_cells:
            from .image_cells import bind_sequences, closed_arrays
            graph.image_sequences = bind_sequences(graph, scripts.staged_bindings, report, checks)
            graph.image_defaults = closed_arrays(source, graph, scripts, fixed_triggers,
                                                  startup_callbacks, rows, report)
            signature = (signature, "checked-image-cells50-v2", sorted(graph.image_cells.items()),
                         sorted(graph.image_sequences.items()))
            if graph.image_defaults:
                from .image_cells import bind_windows
                bind_windows(source, graph, scripts, fixed_triggers, private, children, report, lines)
                if graph.image_windows:
                    for template, marker in (("WindowGraph49", "bool UMSF49_WindowRecord("),
                                             ("PrivateWindow49", "bool UMSF49_PrivateRecord(")):
                        if not any(marker in line for line in lines):
                            lines.append(galaxy(template))
                    lines.append(galaxy("ImageWindow50"))
                    signature = (signature, "staged-image-windows50", sorted(graph.image_windows))
                signature = (signature, "frozen-image-slots50", sorted(graph.image_defaults.items()))
            if not any("void UMSL47_ForgetControl(" in line for line in lines):
                lines.append(galaxy("ForgetControl"))
            if not any("void UMSX_StockPosition47(" in line for line in lines):
                lines.append(galaxy("StockPosition"))
            if not any("bool UMSF49_Built(" in line for line in lines):
                lines.append(galaxy("GraphControl49"))
            lines.append(galaxy("ImageCell50"))
        return signature

    def bind_surfaces(self, signature, source, scripts, fixed_triggers, builders, private,
                      live_links, children, raw, startup_callbacks, stock_checks, handoffs,
                      conditional, retained, reserved):
        graph, rows, report = self.graph, self.rows, self.report
        lines, checks = self.lines, self.checks
        from .builder_surfaces import bind as bind_builder_surfaces
        bind_builder_surfaces(graph, rows, builders, report, lines, checks)
        from . import journal_lists
        journals = journal_lists.bind(source, graph, private, live_links, children, raw, scripts.include_names,
                                      startup_callbacks, report, lines, checks, stock_checks)
        if journals:
            signature = (signature, "journal-list50", journals)
        from .parked_windows import bind as bind_parked_windows
        parked = bind_parked_windows(source, graph, builders, private, scripts.include_names,
                                     fixed_triggers, handoffs, report, lines, checks)
        if parked:
            signature = (signature, "parked-window50", parked)
        if conditional or retained:
            from .builder_surfaces import bind_conditional
            certified = bind_conditional(conditional, graph, private, children, scripts.include_names,
                                         report, fixed_triggers, lines, checks, retained=retained, builders=builders)
            if certified:
                signature=(signature,"conditional-builder50",sorted(certified.items()))
                from .family_history import bind as bind_history
                histories=bind_history(graph,certified,retained,handoffs,report,lines,checks,builders)
                if histories:
                    signature=(signature,"family-history50-v2",histories)
        from .builder_surfaces import bind_isolated
        bind_isolated(graph, rows, builders, report, lines, checks, reserved)
        return signature
