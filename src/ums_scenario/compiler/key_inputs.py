"""Observe a dynamic key only on a proven permanent startup subscription."""
from ..frontend.recovery_ast import _analysis
from ..templates import galaxy

EVENT = "TriggerAddEventKeyPressed"


def template(name, number, field):
    return galaxy(name).replace("@id", str(number)).replace("@field", field)


def observe(original, code, runtime, libraries, scripts):
    code, runtime, keys, units = _analysis().selectors(
        original, code, runtime, list(libraries.values()), list(scripts.region_ids),
    )
    scripts.key_inputs.update(keys)
    scripts.unit_inputs.update(units)
    return code, runtime
