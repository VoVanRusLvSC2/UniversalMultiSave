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
