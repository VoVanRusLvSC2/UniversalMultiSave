"""Compatibility view of NativeLib evidence compiled into Recovery."""
import json
from ..native import core

CONTROL_READS = {name: tuple(row) for name, row in json.loads(core.SDK_CONTROL_READS).items()}
