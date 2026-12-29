"""Attach validated decoration batches to their original local includes."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def observe_batches(files, runtime, code, scripts, lifecycle):
    owners = {}
    if not files:
        return runtime, owners
    paths = tuple(files)
    batches = core.actor_batches(_analysis(), list(files.values()), runtime, code, scripts.rows)
    for i, script, module, name, field in batches:
        files[paths[i]] = script
        runtime += "\n" + module
        lifecycle.before_load.append(name + "Prepare();")
        lifecycle.capture.append(name + "IO(true);")
        lifecycle.restore.append(name + "IO(false);")
        owners[field] = "Literal actor batch order and counts. Animation phase estimated."
    return runtime, owners
