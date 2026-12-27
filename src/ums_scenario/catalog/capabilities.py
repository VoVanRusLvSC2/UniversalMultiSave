"""Evidence ledger. A known signature or adapter does not prove a round trip."""
from pathlib import Path
import json
from ..analysis.actions import ACTION_IDS
from ..analysis.state_effects import PROPERTIES, READS, EFFECTS, evidence
from ..analysis.call_graph import functions, NATIVE_WAITS, LIBRARY_WAITS
from ..frontend.calls import calls

DATA = Path(__file__).with_name("signatures.json")
READ = {"UnitGetPosition", "RegionGetCenter", "RegionContainsPoint", "TimerGetRemaining",
        "TimerGetElapsed", "TimerLastStarted", "TimerIsPaused", "TimerGetDuration"}
CREATE = {"TimerCreate", "TimerWindowCreate", "BoardCreate", "DialogCreate", "TriggerCreate"}
DESTROY = {"BoardDestroy", "TimerWindowDestroy", "DialogDestroy", "UnitRemove"}
CHANGE = {"TimerStart", "TimerPause", "UnitSetScale", "UnitSetHeight", "VisFillArea", "VisExploreArea",
          "PlayerSetSkin", "UISetMode", "DialogControlSetPosition"}


def effect(name):
    if name in NATIVE_WAITS or name in LIBRARY_WAITS:
        return "MayWait"
    if name.startswith("TriggerAddEvent"):
        return "Registration"
    if name in READ or name in READS:
        return "Read"
    if name in CREATE:
        return "Create"
    if name in DESTROY:
        return "Destroy"
    if name in CHANGE or (name in PROPERTIES and name!="DialogControlFadeTransparency"):
        return "Mutation"
    if name == "DialogControlFadeTransparency":
        return "VisualTransition"
    return EFFECTS.get(name,"Unclassified")


def generate(editor, sdk, triggerlib=None):
    from audit_actions import signatures
    catalog = {}
    for version, path in [("editor97563",editor), *[("sdk",p) for p in sdk]]:
        for name, signature in signatures(path.read_text("utf-8-sig")).items():
            entry = catalog.setdefault(name, {})
            entry[version] = signature
            entry.setdefault("sources", []).append(path.name)
    if triggerlib:
        import xml.etree.ElementTree as ET
        tree = ET.parse(triggerlib)
        for node in tree.findall(".//Element[@Type='FunctionDef']"):
            name = node.findtext("Identifier")
            if name not in catalog or node.find("FlagNative") is None:
                continue
            entry = catalog[name]
            entry["guiId"] = node.get("Id")
            entry["guiFlags"] = sorted(child.tag[4:] for child in node if child.tag.startswith("Flag"))
            entry["sources"].append(triggerlib.name)
    DATA.write_text(json.dumps(catalog, sort_keys=True, indent=1), encoding="utf-8")


def audit(sources):
    catalog = json.loads(DATA.read_text("utf-8"))
    conflicts = []
    differences = []
    supplemental = json.loads(DATA.with_name("sdk_types.json").read_text("utf-8"))
    for source, entries in supplemental.items():
        for name, signature in entries.items():
            if isinstance(signature, list) and name not in catalog:
                catalog[name] = dict(sdk=signature, sources=[source])
    for name, item in catalog.items():
        flags = item.get("guiFlags",[])
        # Editor flags describe use in the GUI. A value-returning call can mutate state.
        category = next((flag for flag in ("Event","Action","Condition","Call","Operator")
                         if flag in flags), "Declaration")
        item.update(category=category, effect=effect(name), adapter=name in ACTION_IDS,
                    recorded=None, verified=None)
        item["evidence"] = evidence(name, item["effect"], False, True)
        if "sdk" in item and "editor97563" in item and item["sdk"]!=item["editor97563"]:
            conflicts.append(name)
            editor, sdk = item["editor97563"], item["sdk"]
            differences.append(dict(name=name, editor=editor, sdk=sdk,
                reason="return type" if editor[1:]==sdk[1:] else
                       "event trigger parameter" if editor[1:2]==["trigger"] and editor[2:]==sdk[1:] else "parameters",
                confirmedInGame=False))
    bodies = [(file,f) for file,source in sources.items() for f in functions(source)]
    local = {f.name for _,f in bodies}
    waiting = {f.name for _,f in bodies if f.waits}
    while True:
        before = len(waiting)
        waiting.update(f.name for _,f in bodies if any(n in waiting for n,_ in f.calls))
        if before == len(waiting):
            break
    from ..analysis.lifetime import call_chains, observations
    paths = call_chains(bodies)
    sites = []
    for file,f in bodies:
        base = sources[file].count("\n",0,f.body_start)
        nodes = list(calls(f.body))
        warnings = dict(observations(f,nodes))
        for c in nodes:
            if c.name in {"if","for","switch","while","return"}:
                continue
            entry = catalog.get(c.name,{})
            row = dict(file=file, owner=f.name, line=base+c.line, start=f.body_start+c.start,
                       end=f.body_start+c.end, name=c.name, arity=len(c.args),
                       effect="Local" if c.name in local else entry.get("effect",effect(c.name)),
                       adapter=entry.get("adapter",False))
            if entry:
                entry["evidence"]["parsed"] = True
            if c.index in warnings:
                row.update(reason=warnings[c.index],origin="Map",callChain=paths.get(f.name,[f.name]))
            if c.name in conflicts:
                row["signatureConflict"] = True
            if c.name in waiting:
                row["mayWait"] = True
            if c.name not in local and c.name not in catalog and row["effect"]=="Unclassified":
                row["reason"]="No declaration or implementation available"
            sites.append(row)
    return dict(catalog=catalog, conflicts=conflicts, signatureDifferences=differences, sites=sites,
                functions=len(bodies), waitingFunctions=sorted(waiting))


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description="Rebuild the Galaxy declaration ledger")
    parser.add_argument("--editor97563",type=Path,required=True)
    parser.add_argument("--triggerlib",type=Path,required=True)
    parser.add_argument("sdk",type=Path,nargs="+")
    args = parser.parse_args()
    generate(args.editor97563,args.sdk,args.triggerlib)
