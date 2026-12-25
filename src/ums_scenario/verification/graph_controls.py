"""Certify a field only if every observed use has a rollback strategy."""
from ..frontend.recovery_ast import index
from ..source import shape

_LAYOUT = {"DialogControl" + op for op in (
    "SetSize", "SetPosition", "SetVisible", "SetEnabled", "IsVisible", "Destroy", "FadeTransparency")}
_JOURNAL = {"libNtve_gf_SetDialogItem" + op for op in (
    "Image", "Image2", "ImageType2", "Text", "Tooltip", "Color", "Desaturated")}


def covered_operations(kind, makers, baseline):
    allowed = _LAYOUT | _JOURNAL | {"DialogControlSetFullDialog"}
    if kind == "Image":
        allowed.discard("libNtve_gf_SetDialogItemText")
    if kind == "Label" and "libNtve_gf_SetDialogItemColor" not in baseline:
        allowed.discard("libNtve_gf_SetDialogItemColor")
    if kind == "Label":
        allowed -= {"libNtve_gf_SetDialogItemImage", "libNtve_gf_SetDialogItemImage2"}
    if kind != "Button":
        allowed.discard("libNtve_gf_SetDialogItemImage2")
    # No safe getter exists for inherited overrides. Accept them only
    # when every constructor establishes an explicit all-seat baseline.
    allowed.update(set(baseline) & {"libNtve_gf_SetDialogItem" + op for op in (
        "ImageType", "Style", "DesaturationColor", "AcceptMouse", "Image2", "BackgroundVisible")})
    if makers == ["libNtve_gf_CreateDialogItemImage"]:
        allowed.add("libNtve_gf_SetDialogItemImageType")
    return allowed


def describe(source, report, graph, raw, displaced, includes):
    if not graph.edges:
        return
    widgets = index(source)["widgets"]
    graph.bind_layout(widgets)
    facts = widgets.get("controlEffects", ())
    uses = {ref: rest for ref, *rest in facts}
    routes = {(r[2], r[4]) for r in (line.split("\t") for line in report)
              if r[0] in {"ClickRoute48", "IndexedClick49"}}
    for i, line in enumerate(report.copy()):
        parts = line.split("\t", 3)
        if parts[:2] != ["Partial", "Control"]:
            continue
        path = parts[2]
        edge = graph.edges.get(path)
        if not edge or any(
                ref.split("[")[0].split(".")[0] in includes for ref in (path, edge.declaration)):
            continue
        fact = uses.get(shape(path))
        if not fact:
            report.append(f"GraphGap49\tControl\t{path}\tNo closed use set")
            continue
        makers, writes, events, escapes, baseline = fact
        kind = raw[path].removeprefix("c_triggerControlType")
        if kind not in {"Image", "Label", "Button"} or len(makers) != 1 or escapes:
            report.append(f"GraphGap49\tControl\t{path}\t{kind} origins={makers} escapes={escapes}")
            continue
        if any((path, fn) not in routes for fn in events):
            report.append(f"GraphGap49\tControl\t{path}\tUnverified listener {events}")
            continue
        allowed = covered_operations(kind, makers, baseline)
        if path in graph.anchors:
            allowed.add("DialogControlSetPositionRelative")
        if not set(writes) <= allowed:
            report.append(f"GraphGap49\tControl\t{path}\tUnproven effects {sorted(set(writes)-allowed)}")
            continue
        graph.profiles.add(path)
        for anchor in sorted(graph.anchors.get(path, ())):
            report.append(f"GraphAnchor49\tControl\t{path}\t{anchor}")
        report.append("\t".join(("GraphControl49", "Control", path, edge.expression, kind,
                                 makers[0], ",".join(writes) or "-", ",".join(events) or "-")))
        fade = " Fade sample, target and duration checked. Interpolation approximate." if "DialogControlFadeTransparency" in writes else ""
        report[i] = ("Supported\tControl\t" + path + "\tProjected stock control with window factory. "
                     "Seat flags, placement, journal and declared click routes checked. "
                     "Localized text verified by payload presence only." + fade)
