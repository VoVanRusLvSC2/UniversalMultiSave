"""Join closed named-region factories to sparse field codecs and readback."""
import json
from ..frontend.query_cache import RecoveryQueries
from ..frontend.recovery_ast import SDK, _parser_input, _sdk_chunks
from ..templates import galaxy
from .vision_release import reject_recipe


def named_grids(source, scripts):
    labels = getattr(scripts, "region_names", ())
    if not labels or "VisRevealerCreate" not in source or "RegionFromName" not in source:
        return {}
    bundle = "\n".join((*_sdk_chunks(), (SDK/"vision_grid.js").read_text(encoding="utf-8")))
    query = RecoveryQueries(bundle, False).get("umsVisionGrid")
    return dict(json.loads(query(_parser_input(source), json.dumps(labels))))


def inventory(rows, proofs, placed=None):
    return tuple((path, tuple((axis, int(size)) for axis, size in axes),
                  (placed or {}).get(path, (0,))[0] or (len(proofs.get(path.split("[", 1)[0], ())) if "." not in path else 0))
                 for path, _, axes in rows)


def describe(entries, report, recipes=None):
    for ordinal, (path, axes, sites) in enumerate(entries):
        if recipes and recipes.get(path)==0:
            report.append(f"VisionEmpty50\t{path}")
        elif recipes and recipes.get(path)==1:
            report.append(f"VisionEntire50\t{path}")
        elif recipes and path in recipes:
            allowed = recipes[path]
            ids = ",".join(map(str, allowed)) if isinstance(allowed, tuple) else str(allowed)
            report.append(f"VisionRetired50\t{path}\t{ids}")
        sizes = ",".join(str(n) for _,n in axes) or "-"
        report.append(f"VisionGrid50\t{path}\t{ordinal}\t{sizes}\t{sites}")
    if entries:
        report.append("Estimated\tVisibility.Exploration\tPlayer fog\t"
                      "Emitter identity is checked separately from terrain exploration.")


def readback(entries, recipes=None):
    # Scan in declaration order. Comparing only the saved cells would miss
    # a previously empty slot that retained a future handle.
    chunks = []
    for ordinal, (path, axes, sites) in enumerate(entries):
        checks = "".join(f' || UMS_LoadInt(key+"{axis}")!={axis}' for axis,_ in axes)
        item = galaxy("VisionAlias50").replace("@field", path).replace("@ordinal",str(ordinal))
        item = item.replace("@begin"," ".join(f"{axis}=0; while ({axis}<{n}) {{" for axis,n in axes))
        item = item.replace("@end"," ".join(f"{axis}+=1; }}" for axis,_ in reversed(axes)))
        item = item.replace("@indices", checks)
        item = item.replace("@placed", galaxy("VisionPlaced50").strip() if sites else "")
        if recipes and path in recipes:
            item = item.replace("recipe<4", reject_recipe("recipe", recipes[path]))
            if recipes[path]==1:
                # The engine can issue a fresh handle for the entire map.
                # Recipe 1 requires the live source created in the staging pass.
                item = item.replace("umsr47Area[slot]!=UMSR47_Placed(recipe)", "umsr47Area[slot]==null")
        chunks.append(item)
    return "\n".join(chunks)


def owner_status(kind, path, reason, scripts):
    if kind=="Ping" and reason.startswith(("Checked permanent marker ", "Checked marker generations.")):
        return "Supported", reason
    if kind=="revealer" and scripts.vision_recipes.get(path)==0:
        return "Supported", "Verified empty vision field. No source or record escape. Null required on capture and load."
    if kind=="revealer" and any(name==path and sites for name,_,sites in scripts.vision_grids):
        if scripts.vision_recipes.get(path)==1:
            return "Supported", "Whole-map region source. Sparse aliases, mapped owner and enabled journal checked."
        label = "Fixed" if path in scripts.vision_recipes else "Named"
        return "Supported", (f"{label} region source. Sparse aliases, placed identity, "
                             "mapped owner and enabled journal checked.")
    return "Partial", reason
