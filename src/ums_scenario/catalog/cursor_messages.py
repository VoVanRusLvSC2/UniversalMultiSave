"""Compatibility view of NativeLib evidence compiled into Recovery."""
import json
from ..native import core

MESSAGES = {name: tuple(row) for name, row in json.loads(core.SDK_MESSAGES).items()}
