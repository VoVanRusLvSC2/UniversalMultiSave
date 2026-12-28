"""Emit UI helpers in dependency order while preserving bank signature order."""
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
