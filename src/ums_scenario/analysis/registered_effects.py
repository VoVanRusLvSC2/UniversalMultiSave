"""Intersect registered include constructors with their complete AST use sets."""
from collections import Counter, defaultdict

from ..source import shape


def isolated_effects(facts, others):
    sites = facts["widgetOwners"]
    origins = defaultdict(list)
    for i, kind, *_ in facts.get("rawControls", ()):
        origins[sites[i][0]].append(kind)
    totals = Counter(name for name, kind, _ in sites if kind == "Control")
    outside = "\n".join(others)
    result = {}
    for name, makers, writes, events, escapes, baseline in facts.get("controlEffects", ()):
        root = name.split("[")[0].split(".")[0]
        if (not root or root in outside or events or escapes or len(makers) != 1
                or len(origins[name]) != totals[name] or len(set(origins[name])) != 1):
            continue
        native = origins[name][0]
        kind = native.removeprefix("c_triggerControlType")
        if kind in {"Label", "Button", "Image"} and makers == ["libNtve_gf_CreateDialogItem"+kind]:
            result[name] = (native, writes, baseline)
    return result


def registered_profiles(rows, scripts, scalar, rebuild, positioned, allowed):
    """Claim complete declared fields only. An individual literal factory
    cannot establish that the remaining cells have no writers."""
    profiles = {}
    for path, kind, _ in rows:
        if kind != "Control" or path not in positioned:
            continue
        origin = scripts.registered_effects.get(shape(path))
        if not origin:
            continue
        native, writes, baseline = origin
        control = native.removeprefix("c_triggerControlType")
        operations = allowed(control, ["libNtve_gf_CreateDialogItem"+control], baseline)
        if not set(writes) <= operations:
            continue
        factory = scalar if path in scalar else rebuild
        if path not in factory:
            continue
        parent = factory[path][0]
        if not parent or parent not in factory or factory[parent][0]:
            continue
        profiles[path] = (native, parent, ",".join(writes) or "constructor")
    return profiles


WINDOW_SURFACE = {
    "ClearDestroyedDialog", "DialogIsVisible", "DialogGetWidth", "DialogGetHeight",
    "DialogDestroy", "DialogSetVisible", "DialogSetEnabled", "DialogSetImageVisible",
    "DialogSetPosition", "DialogSetSize", "DialogSetFullscreen", "DialogSetImage",
    "DialogSetTransparency", "DialogSetRenderPriority", "DialogGetOffsetX", "DialogGetOffsetY",
}


def isolated_windows(facts, others, equivalent=None):
    outside = "\n".join(others)
    counts = Counter(n for n, kind, _ in facts["registrations"] + facts["directWidgets"] if kind == "Dialog")
    result = {}
    for name, origins, writes, children, escapes in facts.get("windowEffects", ()):
        root = name.split("[")[0].split(".")[0]
        if (not root or root in outside or root in facts.get("shadows", ()) or escapes
                or origins != (equivalent or {}).get(name, 1) or counts[name] != origins or name in facts["invalidWrites"]
                or not set(writes) <= WINDOW_SURFACE):
            continue
        result[name] = ",".join(writes) or "constructor"
    return result
