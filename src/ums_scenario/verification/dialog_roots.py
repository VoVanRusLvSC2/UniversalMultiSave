"""Standalone access to the same packed proof used by owner verification."""
from ..native import core

verify = core.verify_dialog_roots
