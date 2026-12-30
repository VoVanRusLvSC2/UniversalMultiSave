"""Validate the mandatory native backend once at process startup."""
from importlib import import_module

_MODULE = __package__ + ".parser._ums_native"
try:
    core = import_module(_MODULE)
except ModuleNotFoundError as error:
    if error.name != _MODULE:
        raise
    raise ImportError(
        "UMS requires the Rust extension. Build it with tools/build_native.ps1."
    ) from error

required = (
    "dependency_sources", "library_index", "library_cinema", "library_report", "function_report",
    "sound_waits", "lower_blocking_fades", "FrameSource", "index_checks", "emit_staging",
    "verify_indexed_families", "staged_images", "verify_image_cells", "verify_selections", "verify_wait_ui", "verify_shared_windows",
    "verify_factory_claims", "verify_observed_claims", "verify_guarded_transfers",
    "separate_window_claims", "bind_decorations", "describe_decorations", "verify_stock",
    "collect_clicks", "emit_clicks", "verify_delayed_clicks",
    "verify_staged_children", "staged_routes",
    "HISTORY_KINDS", "pair_publication", "pair_journal", "pair_sites", "recipe_matches", "verify_builders",
    "verify_list_rows", "verify_builder_inputs", "verify_scroll_windows", "parked_workers",
    "art_history", "art_dispatch", "family_journal", "art_certify", "art_fingerprint", "verify_private_windows",
    "selector_plans", "selector_windows", "selector_recipe", "emit_selectors", "verify_selectors", "widget_candidates", "widget_journals",
    "FieldSchema", "field_signature", "layer_families", "layer_guards",
    "native_classes", "type_audit", "SDK_RULES", "SDK_MESSAGES", "SDK_CONTROL_READS", "sdk_evidence",
    "RecoveryFrontend", "RecoverySession", "RecoveryAnalysis", "committed_labels", "retain_controls", "scenario_inputs", "query_stats", "reset_queries", "RecoveryEngine", "RecoveryError", "RecoveryStackError", "deep_query",
    "SourcePositions", "cache_read", "cache_write", "cache_fingerprint", "project_fingerprint",
    "EventCatalog", "is_player_response", "entry_bridge", "dispatch_entry", "entry_flags", "entry_guard", "entry_init",
    "array_indices", "wait_locals", "shared_slots", "cell_aliases", "refine_cells",
    "flatten_calls", "first_result", "action_locals", "MAX_EXPANDED_BYTES", "HelperIndex",
    "library_plan", "library_mixed", "library_values",
    "library_scripts", "library_registry", "library_passive",
    "external_layouts", "library_layouts",
    "library_dispatch", "library_candidates", "library_bindings",
    "action_ledger", "ACTION_PROPERTIES", "action_effect", "action_evidence", "consequence_graph",
    "OBSERVER_API", "OBSERVER_GUI", "OBSERVER_TARGETS", "observer_id",
    "include_actors", "map_actors", "actor_batches",
    "placed_doodads", "doodad_defaults", "verify_doodad_actions",
    "presentation_token", "observe_actions", "visual_bindings", "gate_events", "observed_calls",
    "observer_sites", "observer_route", "route_libraries", "observer_report", "observer_audit",
    "library_references", "library_paths", "library_component", "library_types", "library_widgets", "library_retirements",
    "DynamicObserver", "CallbackIndex", "compile_local", "callback_patch",
    "select_mirrors", "sync_mirrors", "mirror_guards", "install_lazy",
    "film_document", "film_module", "film_instrument", "campaign_sites", "film_waits",
    "callback_actions", "callback_prototypes", "idle_statements", "worker_extents", "bank_locals",
    "compile_frame", "emit_overlays", "pin_unit", "FrameControls",
    "borrowed_actors", "worker_layout", "MAX_WORKER_BYTES",
    "checkpoint_ref", "area_witness", "null_statement",
    "project_widgets", "widget_dimensions", "fixed_widget_slots", "widget_loop_members",
    "late_widgets", "WIDGET_CREATORS", "widget_families", "WidgetSites", "indexed_families", "delayed_siblings", "suspended_dialogs", "helper_diagnostics",
    "shared_retirements",
    "ui_layouts", "ui_widgets", "ui_live", "ui_slots", "ui_player_images", "filter_copies", "certify_copies",
    "fixed_vision_workers", "camera_bounds",
    "cell_selector", "cell_definition", "cell_candidates", "cell_emit", "startup_roots", "cursor_links", "cursor_relink", "cursor_library", "cursor_evidence", "cursor_witness",
    "verify_dialog_roots", "verify_owners",
    "mixed_contracts", "bind_mixed", "verify_mixed",
    "gui_binding_slot", "export_scenario", "link_scenario", "builder_surfaces", "startup_windows", "guarded_dialog", "bounded_guards", "emit_window_slots", "verify_startup_windows", "verify_cursor_owner", "verify_branch_order",
    "dormant_handles", "pending_slots", "private_vacant", "list_prefixes",
    "builder_guards", "builder_controls", "selection_bindings", "project_controls", "verified_routes", "unresolved_uses",
    "click_report", "indexed_path", "verify_click_routes", "resumed_local_hits",
    "placed_conditions", "marker_key", "marker_template", "marker_preflight",
    "delayed_marker", "verify_marker_state", "verify_marker_preflight", "presentation_owners",
    "VISION_HOOKS", "vision_observe", "vision_registry", "vision_release",
    "vision_include", "vision_span", "vision_prototypes",
    "verify_vision", "verify_vision_cursor", "verify_vision_table", "vision_area_routes",
    "vision_codec", "vision_describe",
    "placed_regions", "placed_points", "placed_manifest", "region_diagnostics", "startup_event_diagnostics", "region_motion_ids", "verify_region_arguments",
    "verify_region_inventory", "verify_scopes", "verify_mixed_regions", "scope_region",
    "region_scope", "local_shapes", "region_readers", "region_origins",
    "closed_shapes", "forwarded_shapes", "STOCK_REGION_READERS", "NATIVE_REGION_READERS",
    "verify_region_listeners", "verify_region_replay", "verify_region_observers", "expand_region_claims",
    "discover_listeners", "discover_batches", "circle_inputs", "instrument_circles", "rectangle_edits", "event_tables", "local_listener", "union_listener", "union_record", "region_bindings",
    "region_journal", "region_replay", "observe_regions", "copy_statement", "CATALOG_WRITERS", "catalog_writes", "catalog_overlaps", "catalog_prime",
    "user_writers", "user_selectors_for_map",
    "user_routine", "user_calls", "USER_CODECS",
    "METER_ART", "control_operations", "sample_bits", "meter_contract", "METER_RANGE", "METER_SETUP", "METER_ALLOWED",
    "startup_grids", "verify_widget_fades", "widget_fades",
    "PublicationSites", "render_publications",
    "WidgetAudit", "unique_effects", "WidgetRegistry", "ObjectEvidence", "live_parents", "split_children", "cursor_parents", "guarded_children", "retained_labels",
    "private_panels", "startup_geometry", "LinkedControls", "selection_transfer",
    "selected_pages", "emit_selections", "certify_selections",
    "runtime_helpers", "runtime_world", "motion_runtime", "ai_workers",
    "dispatch_select", "dispatch_emit", "dispatch_call", "compile_transfer", "worker_transfer",
    "window_styles", "window_templates", "window_startup", "guarded_constructor",
    "verify_panel_repairs", "widget_plan", "slot_guard", "slot_owns", "variant_guard", "borrowed_guard",
    "shared_construct", "attached_button", "shared_bindings", "shared_families", "SharedRoutes", "panel_surfaces", "startup_dispatch", "active_caption_plans", "shared_transfer", "shared_window", "image_cells", "image_unused", "owner_key", "grid_key", "branch_repairs",
    "finish_fields", "bind_lifecycle", "field_counts", "TransferSetup", "field_labels", "rename_fields",
    "FIELD_DEFAULTS",
    "live_after_wait", "empty_handle", "statement_tree", "canonical_statements", "FRAME_CAPACITY", "FRAME_OWNERS", "SCROLL_CHECKS", "frame_runtime", "frame_windows", "fixed_sequence_key", "frame_fades", "frame_vacancy",
    "frame_ui", "independent_screen", "finish_frames", "frame_routes", "private_callbacks", "compile_editor", "frame_evidence", "independent_clock",
    "frame_scroll", "frame_any", "loop_end", "pin_bounds",
    "WizardJob", "RecentProjects", "wizard_slots", "wizard_selection",
    "FIELD_TYPES", "FIELD_LIVE", "FIELD_LIMITS", "FIELD_UI", "widget_bindings", "guard_dialogs", "retention_plan", "retain_handles", "scenario_coverage", "scenario_tree", "conversion_ledger", "observe_export",
    "checked_stock", "stock_arrays", "stock_children", "stock_layout_symbol", "stock_layout", "stock_attachment",
    "script_scope", "script_project",
    "trigger_identities", "member_ownership",
    "pin_records", "record_globals", "record_compatible",
    "external_libraries", "project_references", "reference_definition", "gui_tree", "trigger_names", "residual_waits", "lower_timer_waits", "guard_handler", "verify_editor_dispatch", "detached_actions", "compile_extras", "extra_entry", "campaign_includes", "arguments", "handle_hints", "prior_units", "wait_schemas", "fragment_fields", "global_declarations", "array_extent", "script_fields",
    "LIBRARY_WAITS", "NATIVE_WAITS", "expose_script",
    "write_scenario", "publish_linked", "bank_document",
    "startup_actions", "preload_actions", "gui_startup", "compiler_entry", "load_site", "install_startup", "expose_checked",
    "prepare_map", "edit_manifest", "author_folder", "prepared_folder",
    "script_snapshot", "script_record",
    "runtime_library", "embed_runtime", "link_local_mods",
    "stage_map", "has_runtime", "remove_ums", "recovery_path",
    "default_id", "game_revision", "local_sources",
    "digest", "component_key", "component_index", "component_hashes", "write_undo",
    "restore_components", "store_file", "publish_map", "pack_components",
    "Token", "scan", "pairs", "call_sites", "statements", "mask_source",
    "binding_order", "recovery_calls", "binding_chunks", "expand_fields", "resolve_owner", "resolve_owners",
    "layout_anchors", "schedule", "binding_key", "fingerprint", "bank_names",
    "decode_entry", "human_slots", "Effects", "suspending", "custom_entries",
)
missing = [name for name in required if not hasattr(core, name)]
analysis = getattr(core, "RecoveryAnalysis", None)
if analysis is not None:
    for method in ("idle_calls", "bank_aliases", "private_timers", "entry_values",
                   "guarded_entry", "sound_references", "pin_scroll", "pin_portraits", "transient_panel",
                   "clock_names", "bind_clocks", "bind_events", "rewind_facts", "rewind_handlers",
                   "marker_inventory", "objective_pings", "marker_drops"):
        if not hasattr(analysis, method):
            missing.append(f"RecoveryAnalysis.{method}")
if missing:
    raise ImportError(
        "The native Galaxy extension is out of date. Run tools/build_native.ps1. "
        "Missing functions: " + ", ".join(missing)
    )


def map_core():
    return core
