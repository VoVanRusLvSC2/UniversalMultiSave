"""Private stock artwork sharing a dialog inferred from all of its children."""
from ..presentation import binding_key
from ..templates import galaxy


def _kind(name, info, effects, uses):
    # A scalar caption has a static localized constructor. Only its audience
    # changes. The image is an immutable full-window layer with a snap fade.
    if info.get("before") or info.get("caption"):
        return
    ctor = info["create"]
    if info.get("single") and ctor == "libNtve_gf_CreateDialogItemLabel":
        if name not in effects:
            return
        makers, writes, reads, opaque, _ = effects[name]
        if (makers == [ctor] and not reads and not opaque
                and set(writes) <= {"DialogControlSetVisible"}
                and info["arguments"][-2] == "false"
                and all(op == "DialogControlSetVisible" and args[0] == "PlayerGroupAll()"
                        for op, args in info["setters"])):
            return "Label"
    elif (not info.get("single") and ctor == "libNtve_gf_CreateDialogItemImage"
          and name in uses and set(uses[name]) <= {"initialize"}):
        setters = info["setters"]
        if (len(setters) == 2 and setters[0] == ["DialogControlSetFullDialog", ["PlayerGroupAll()", "true"]]
                and setters[1][0] == "DialogControlFadeTransparency"
                and setters[1][1][:2] == ["PlayerGroupAll()", "0.0"]):
            return "Image"


def bind_derived(tree, recipes, registry, startup, source, excluded, report):
    if not recipes.hosts:
        return
    uses = dict(tree["sharedUses"])
    for key, window in tree["sharedFactories"]:
        callback = window.get("closedCursor")
        if (not key.startswith("#") or window.get("field") or callback not in startup
                or any(op not in {"DialogSetVisible","DialogSetImageVisible","DialogSetFullscreen"}
                       for op, _ in window["setters"])):
            continue
        path = "umsHost47" + binding_key(key[1:]+"[i0]", "Control") + "[i0]"
        if path not in recipes.hosts:
            continue
        children = [(n,v) for n,v in tree["sharedFactories"] if v["parent"] == key]
        roster = [n if v.get("single") else n+"[i0]" for n,v in children]
        buttons = set(roster) & recipes.broadcast_buttons
        host_key = binding_key(path, "Dialog")
        future = "umsFuture"+host_key
        if (not buttons or len(roster) != len(set(roster)) or future in source or future in excluded
                or any(registry.broadcasts[b[:-4]][0]["chain"][0] != callback for b in buttons)):
            continue
        artwork = {}
        for (name, info), field in zip(children, roster, strict=True):
            if field in buttons:
                continue
            if "initialize" in uses.get(name, ()) and not tree.get("sharedStartup"):
                break
            kind = _kind(name, info, registry.effects, uses)
            if not kind or field not in recipes or name in excluded or field in recipes.stock:
                break
            artwork[field] = kind
        else:
            if not artwork:
                continue
            # Only commit after proving the whole family. A hidden sibling
            # left outside the roster would be invalidated by parent removal.
            recipes.windows.add(path)
            recipes.retired[path] = future
            report.append(f"SharedWindow49\tDialog\t{path}\t1")
            report.append(f"SharedRetire49\tDialog\t{path}\t{callback}\t{len(roster)}")
            for field, kind in artwork.items():
                body, dependency, count = recipes[field]
                body += galaxy("SharedUIOwner").replace("@key", binding_key(field,"Control")).replace(
                    "@count", "1").replace("@handle", f"UMSF47_Probe{host_key}()")
                dependency += f' || (mask==0 && UMS_LoadInt("{host_key}Slots47")>1)'
                recipes[field] = body, dependency, count
                recipes.owner_checks.add(field)
                recipes.artwork[field] = kind
                recipes.derived_art[field] = path
                report.append(f"SharedOwnerCheck\tControl\t{field}\t{path}")
                report.append(f"DerivedArt50\tControl\t{field}\t{path}\t{kind}")
