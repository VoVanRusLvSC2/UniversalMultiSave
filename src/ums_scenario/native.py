"""One backend selection for the entire compiler process."""
from importlib import import_module
import os

_MODULE = __package__ + ".parser._ums_native"
try:
    core = import_module(_MODULE)
except ModuleNotFoundError as error:
    # A missing optional module is allowed in a source checkout. Never hide
    # a failed dependency, a broken binary or an incomplete packaged build.
    import sys
    if (error.name != _MODULE or os.getenv("UMS_REQUIRE_RUST") == "1"
            or getattr(sys, "frozen", False)):
        raise
    core = None

if core is not None:
    required = (
        "LIBRARY_WAITS", "NATIVE_WAITS", "expose_script",
        "startup_actions", "preload_actions",
        "prepare_map", "edit_manifest", "author_folder", "prepared_folder",
        "script_snapshot", "script_record",
        "runtime_library", "embed_runtime", "link_local_mods",
        "stage_map", "has_runtime", "remove_ums", "recovery_path",
        "default_id", "game_revision", "local_sources",
        "digest", "component_key", "component_index", "component_hashes", "write_undo",
        "restore_components", "store_file", "publish_map", "pack_components",
        "Token", "scan", "pairs", "call_sites", "statements", "mask_source",
        "binding_chunks", "expand_fields", "resolve_owner", "resolve_owners",
        "layout_anchors", "schedule", "binding_key", "fingerprint", "bank_names",
        "decode_entry", "human_slots", "Effects", "suspending", "custom_entries",
    )
    missing = [name for name in required if not hasattr(core, name)]
    if missing:
        raise ImportError(
            "The native Galaxy extension is out of date. Run tools/build_native.ps1. "
            "Missing functions: " + ", ".join(missing)
        )


def map_core():
    """Only the native map pipeline can publish or reverse a build."""
    if core is None:
        raise RuntimeError("Build the Rust map components with tools/build_native.ps1 before preparing maps.")
    return core
