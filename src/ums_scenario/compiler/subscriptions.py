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
    if path in scripts.circle_events:
        return (f"Partial\ttrigger\t{path}\tRuntime circle registrations, flags and counters replayed. "
                "Event delivery order across callbacks requires engine verification")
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


def binding_report(path, callback, range_points, region_events, player_events, report):
    if path in range_points:
        report.append(f"RangePointBinding\t{path}\t{callback}\t{','.join(range_points[path])}")
    if path in region_events:
        shape_call, entering = region_events[path]
        report.append(f"EventRegionBinding\t{path}\t{callback}\t{shape_call}\t{entering}")
    if path in player_events:
        selectors = ";".join(",".join(row) for row in player_events[path])
        report.append(f"PlayerBinding\t{path}\t{callback}\t{selectors}")
