"""Intersect registered include constructors with their complete AST use sets."""
from collections import Counter
from dataclasses import dataclass
import re
import json

from ..source import shape
from .control_plan import ControlPlan, registered_operations
from .pointer_events import wildcard_subscriptions


@dataclass
class PointerFamily:
    """The packed verifier must find every event and operand orientation."""
    tests: Counter
    listeners: dict

    @classmethod
    def collect(cls, facts, name, callbacks):
        listeners = wildcard_subscriptions(facts)
        tests = Counter()
        # Forward scalar predicates are stored separately from indexed
        # and reverse predicates in the Recovery AST.
        if "[" not in name:
            for fn, target, slot in facts.get("clicks", ((), ()))[1]:
                if fn in callbacks and target == name and not slot:
                    tests[fn, target, "Forward"] += 1
        for key, direction in (("indexedClicks","Forward"),("reverseClicks","Reverse")):
            for fn, target in facts.get(key, ()):
                if fn in callbacks and shape(target)==name:
                    if not re.fullmatch(r"[\w.]+(?:\[(?:\d+|[A-Za-z_]\w*)\])?",target):
                        return None
                    tests[fn,target,direction] += 1
        if not listeners or {fn for fn,_,_ in tests} != set(callbacks):
            return None
        return cls(tests, listeners)

    def resolve(self, path, triggers, *, loop=False, control=None):
        """Emit only after every relevant comparison has an exact owner."""
        routes = []
        simple = control == "Button" and "[" not in path
        for (fn, target, direction), count in sorted(self.tests.items()):
            # A dynamic comparison witnesses the entire bounded family.
            # It cannot certify any one independently expanded literal cell.
            if loop:
                if shape(path) != shape(target):
                    return []
            elif not re.fullmatch(r"[\w.]+(?:\[\d+\])?", target):
                return []
            elif path != target:
                continue
            owners = [t for t, callback in triggers.items() if callback == fn]
            if len(owners) != 1 or owners[0] not in self.listeners:
                return []
            owner = owners[0]
            event = self.listeners[owner]
            simple = simple and event == "Click" and direction == "Forward"
            routes.append((f"Control\t{path}\t{owner}\t{fn}\t{target}\t{count}", event, direction))
        if not routes:
            return []
        # Preserve the report format for existing click-only scalar buttons.
        if simple:
            return ["RegisteredClick49\t" + row for row, _, _ in routes]
        return [f"RegisteredPointer49\t{row}\t{event}\t{direction}"
                for row, event, direction in routes]

    def profile(self, path, triggers, control, report, *, loop=False):
        routes = self.resolve(path, triggers, loop=loop, control=control)
        if not routes:
            return None
        report.extend(routes)
        return f"pointer:{len(routes)}:" if routes[0].startswith("RegisteredPointer49\t") else ""


@dataclass
class ListFamily:
    routes: dict
    listeners: Counter
    labels: list
    selected: int
    publication: int = 0
    placement: list | None = None
    writers: list | None = None


def isolated_effects(facts, others, clicks=None, *, remember=None):
    from .object_registry import ObjectRegistry
    outside = "\n".join(others)
    registry = ObjectRegistry.registered(facts, outside)
    if remember is not None:
        remember(registry)
    lists = registry.list_values
    _, comparisons = facts.get("clicks", ((), ()))
    tests = Counter(tuple(row) for row in comparisons)
    result = {}
    for name, (makers, writes, events, escapes, baseline) in registry.effects.items():
        root = name.split("[")[0].split(".")[0]
        obj = registry.controls.get(name)
        if (not root or root in outside or escapes or len(makers) != 1 or not obj
                or obj.type_gap()):
            continue
        native, = obj.kinds
        kind = native.removeprefix("c_triggerControlType")
        if kind in {"Pulldown","ListBox"} and makers==["DialogControlCreate"] and "[" not in name:
            if (clicks is None or name in clicks or len(obj.sites)!=1 or name not in lists
                    or name in facts.get("invalidWrites", ())):
                continue
            # Immediate choices require a selection listener. Empty lists use
            # the explicit named writer proof and must not hide an event.
            if bool(events) != bool(lists[name][0]):
                continue
            routes = {fn:tests[fn,name,""] for fn in events}
            listeners_for_list = Counter(facts.get("selectionChanged", ()))
            if events and (not all(routes.values()) or not listeners_for_list):
                continue
            clicks[name]=ListFamily(routes,listeners_for_list,*lists[name])
            result[name]=(native,writes,baseline)
            continue
        if kind=="EditBox" and makers==["DialogControlCreate"] and "[" not in name:
            if "libNtve_gf_SetDialogItemEditorValue" not in baseline:
                continue
            if events:
                family=PointerFamily.collect(facts,name,events)
                if clicks is None or not family or name in clicks:
                    continue
                clicks[name]=family
            result[name]=(native,writes,baseline)
            continue
        if kind=="Button" and events and makers==["libNtve_gf_CreateDialogItemButton"]:
            family=PointerFamily.collect(facts,name,events)
            if clicks is not None and family and name not in clicks:
                clicks[name]=family
                result[name]=(native,writes,baseline)
            continue
        if kind=="CheckBox" and makers==["libNtve_gf_CreateDialogItemCheckBox"]:
            if clicks is None or not events or name in clicks or not name.endswith("[]") or name.count("[")!=1:
                continue
            indexed=Counter((fn,target) for fn,target in facts.get("indexedClicks", ())
                            if fn in events and shape(target)==name)
            checked=Counter(facts.get("checkedListeners", ()))
            if not checked or {fn for fn,_ in indexed}!=set(events):
                continue
            clicks[name]=(indexed,checked)
            result[name]=(native,writes,baseline)
            continue
        if kind in {"Label", "Button", "Image"} and makers == ["libNtve_gf_CreateDialogItem"+kind]:
            if events:
                continue
            result[name] = (native, writes, baseline)
    return result


def worker_profiles(facts, others):
    """Reuse the ordinary typed registry only for closed private transfers."""
    from .control_plan import covered_operations
    fields = set(facts.get("borrowedOnly", ()))
    fields.difference_update(facts.get("invalidWrites", ()))
    fields.difference_update(facts.get("destroyed", ()))
    records = [row for row in facts.get("workerEffects", ()) if row[0] in fields]
    if not records:
        return {}
    sites = facts.get("widgetOwners", ())
    kinds = {"libNtve_gf_CreateDialogItem"+k: "c_triggerControlType"+k
             for k in ("Label", "Image", "Button")}
    extra = list(facts.get("registeredEdits", ()))
    for name, makers, *_ in records:
        owners = [i for i, (n, role, _) in enumerate(sites) if role=="Control" and n==name]
        if len(owners)==1 and len(makers)==1 and makers[0] in kinds:
            extra.append((owners[0], kinds[makers[0]]))
    effects = isolated_effects(dict(facts, controlEffects=records, registeredEdits=extra), others)
    return {name: (native, writes, baseline)
            for name, (native, writes, baseline) in effects.items()
            if set(writes) <= registered_operations(
                native.removeprefix("c_triggerControlType"), writes, baseline, covered_operations)}


def registered_profiles(rows, scripts, scalar, rebuild, positioned, allowed, triggers=None, report=None, *, loop_children=None, samples=None):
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
        operations = registered_operations(control, writes, baseline, allowed)
        if control in {"Pulldown","ListBox"}:
            family = getattr(scripts, "registered_clicks", {}).get(shape(path))
            if isinstance(family,ListFamily) and family.writers:
                operations = operations | {"DialogControlRemoveAllItems"}
            if "DialogControlAddItem" not in writes or not getattr(scripts, "registered_clicks", {}).get(shape(path)):
                continue
        mask = 0
        if not set(writes) <= operations:
            # Only a single owned stock factory may read inherited colors.
            # Indexed and borrowed handles need independent ownership proofs.
            if (samples is None or path not in scalar or "[" in path or control not in {"Label", "Image"}
                    or (loop_children and path in loop_children)
                    or getattr(scripts, "registered_clicks", {}).get(shape(path))):
                continue
            maker = "libNtve_gf_CreateDialogItem" + control
            plan = ControlPlan.from_effects(path, native, ([maker], writes, (), (), baseline))
            mask = plan.sample_mask(operations)
            if not mask:
                continue
        if loop_children and path in loop_children:
            parent = loop_children[path][0]
            if parent not in scalar or scalar[parent][0] or control not in {"Image","Label","Button"}:
                continue
            evidence=scripts.registered_clicks.get(shape(path))
            prefix=""
            if evidence:
                if not isinstance(evidence,PointerFamily) or report is None or not triggers:
                    continue
                prefix = evidence.profile(path, triggers, control, report, loop=True)
                if prefix is None:
                    continue
            profiles[path]=(native,parent,prefix+(",".join(writes) or "constructor"))
            continue
        factory = scalar if path in scalar else rebuild
        if path not in factory:
            continue
        parent = factory[path][0]
        if not parent or parent not in factory or factory[parent][0]:
            continue
        evidence = getattr(scripts, "registered_clicks", {}).get(shape(path))
        if evidence:
            if (not triggers and not (isinstance(evidence,ListFamily) and evidence.writers)) or report is None:
                continue
            if isinstance(evidence,PointerFamily):
                indexed = path in rebuild and path.endswith("[i0]") and parent.endswith("[i0]")
                prefix = evidence.profile(path, triggers, control, report, loop=indexed)
                if prefix is not None:
                    profiles[path] = (native, parent, prefix + (",".join(writes) or "constructor"))
                continue
            if isinstance(evidence,ListFamily):
                routes, listeners = evidence.routes, evidence.listeners
            else:
                routes, listeners = evidence
            functions = {fn for fn,_ in routes} if control=="CheckBox" else routes
            owners = {fn:[t for t, callback in triggers.items() if callback==fn] for fn in functions}
            if any(len(ids)!=1 or listeners[ids[0]]!=1 for ids in owners.values()):
                continue
            if control=="CheckBox":
                for (fn,target),count in sorted(routes.items()):
                    report.append(f"RegisteredChecked49\tControl\t{path}\t{owners[fn][0]}\t{fn}\t{target}\t{count}")
                profiles[path]=(native,parent,",".join(writes) or "constructor")
                continue
            route = "RegisteredClick49"
            if isinstance(evidence,ListFamily):
                route = "RegisteredSelection50"
                labels = json.dumps(evidence.labels,ensure_ascii=True,separators=(",",":"))
                from .list_plan import write_list_proof
                write_list_proof(report, path, evidence.placement, evidence.writers)
                position = f"\t{evidence.publication}" if evidence.publication else ""
                report.append(f"RegisteredRows50\tControl\t{path}\t{evidence.selected}\t{labels}{position}")
            for fn, count in sorted(routes.items()):
                report.append(f"{route}\tControl\t{path}\t{owners[fn][0]}\t{fn}\t{path}\t{count}")
        if mask:
            samples[path] = mask
        profiles[path] = (native, parent, ",".join(writes) or "constructor")
    return profiles


WINDOW_SURFACE = {
    "EventDialogOwnerRead",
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
