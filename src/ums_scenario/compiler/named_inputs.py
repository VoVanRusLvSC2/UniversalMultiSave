"""Observe startup region lookups whose editor names cannot prove identity."""
from hashlib import sha256

from ..frontend.recovery_ast import _analysis
from ..templates import galaxy

EVENT = "TriggerAddEventUnitRegion"


def template(name, number, field, size):
    return (galaxy(name).replace("@id", str(number)).replace("@field", field)
            .replace("@size", str(size)))


def resolver(ids):
    row = galaxy("NamedAreaRow50").rstrip()
    return galaxy("NamedAreas50").replace("@ids", "\n".join(
        row.replace("@index", str(i)).replace("@code", str(i+2)) for i in ids))


def inventory(items):
    return sha256(repr(tuple(items)).encode()).hexdigest()


def observe(original, code, runtime, libraries, scripts):
    code, runtime, entries = _analysis().named_selectors(
        original, code, runtime, list(libraries.values()),
        (list(scripts.region_ids), list(scripts.region_names)),
    )
    scripts.named_inputs.update(entries)
    return code, runtime
