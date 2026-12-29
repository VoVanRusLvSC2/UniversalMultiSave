"""Read the source evidence once, then audit the exact emitted script set."""
from .actions import action_report
from .data_classes import data_inventory
from .dependencies import effect_report
from .widget_lifetime import helper_diagnostics
from ..compiler.regions import region_diagnostics, startup_event_diagnostics
from ..frontend.recovery_ast import index as syntax_index


def library_diagnostics(audit_sources, scripts, observed_source):
    parts = []
    for path, text in audit_sources.items():
        tree = syntax_index(text)
        parts.append(helper_diagnostics(path, text, tree, scripts.anonymous_widgets.values()))
        parts.append(region_diagnostics(path, text, tree, scripts.region_ids, scripts.region_names))
        parts.append(startup_event_diagnostics(path, text, tree))
        for site in tree["triggers"]:
            if site["name"] == "TriggerCreate" and site["callback"] is None:
                parts.append(f"DynamicCallback\t{path}\tline {site['line']}\tRuntime target unknown\n")
        if tree["errors"]:
            parts.append(f"RecoveryPartial\t{path}\t{tree['errors'][0]}\n")
        else:
            parts.append(f"RecoveryAST\t{path}\t{len(tree['functions'])} functions, {len(tree['calls'])} calls\n")
    parts.append(data_inventory(audit_sources))
    parts.append(effect_report(observed_source))
    parts.append(action_report(observed_source))
    return "".join(parts)
