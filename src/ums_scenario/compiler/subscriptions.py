"""Pair each verified subscription capture with a preflight on the same bank key."""
from ..templates import galaxy


def checkpoint(path, field, callback, key_line, checks, ranges, players, areas):
    for sites, name in ((ranges, "RangePoint"), (players, "PlayerEvent"), (areas, "EventRegion")):
        if path not in sites:
            continue
        def emit(phase):
            return (galaxy(name+phase).replace("@field", field).replace("@callback", callback)
                    .replace("@count", str(len(sites[path]))))
        checks.extend([key_line, emit("Check")])
        return "\n" + emit("Save")
    return ""


def describe_binding(path, callback, events, scripts, clock_keys, tick_triggers):
    plan = scripts.library_loops.get(path)
    if plan and plan.owner:
        return (f"Partial\ttrigger\t{path}\tPrivate frame {plan.owner} captures the wait and locals. "
                "External UI and actions dispatched to other callbacks require independent checks")
    reason = scripts.library_waits.get(path)
    if reason:
        return (f"Partial\ttrigger\t{path}\tStartup callback and counters checked. "
                f"External continuation not captured at {reason}")
    details = ", ".join(events) or "no subscriptions"
    if path in scripts.session_modes:
        details += " only when " + scripts.session_modes[path]
    if events==["TriggerAddEventTimePeriodic"] and path not in clock_keys:
        tick_triggers.add(path)
        details += " (native game tick, suspended during checkpoint IO)"
    return (f"Supported\ttrigger\t{path}\tSingle startup binding {callback}, {details}. Callback, enabled and logical counters checked. Execution frames audited separately")
