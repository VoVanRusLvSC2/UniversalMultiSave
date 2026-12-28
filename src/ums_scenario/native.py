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
