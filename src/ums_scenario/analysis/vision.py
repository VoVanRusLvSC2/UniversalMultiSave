"""Match compact per-player vision factories and check presentation owners."""
import re

from ..frontend.recovery_ast import _parser_input
from ..native import core
from ..source import clean, shape
from ..frontend.storage import storage


def regions(source, *, require_complete=False):
    """Use the same Recovery reference walk as the sparse revealer registry."""
    if "VisRevealerCreate" not in source:
        return {}
    from .vision_release import _query

    def factories(keys):
        return _query()(_parser_input(source), keys, False, False, False, True)

    # A user script can declare globals without the editor naming convention.
    # A mixed static/dynamic family must use the shared registry as a whole.
    rows = storage(source, all_globals=True) or ()
    recipes = core.vision_fixed(rows, factories)
    if require_complete and any(kind == "revealer" and path not in recipes for path, kind, _ in rows):
        return {}
    return recipes


def emit(recipes, transformed, lifecycle):
    source, owners = core.fixed_vision_workers(recipes, transformed)
    if owners:
        lifecycle.capture.append("UMSR_SaveVision();")
        lifecycle.restore.append("UMSR_LoadVision();")
    return source, owners


def presentation_owners(original, transformed, repaint, markers, marker_source="", excluded=(), *, clocks=None, workers="", verified=None):
    """Credit a handle family only if all actual slots have matching lifetime hooks."""
    # Collect evidence for this exact worker build. A later pass may omit
    # a factory or a readback, invalidating a former success.
    if verified is not None:
        verified.clear()
    source = clean(original)
    final = clean(transformed)
    actors = set(
        re.findall(
            r"(gv_\w+(?:\.\w+|\[\d+\])*)\s*=\s*(?:libNtve_gf_)?ActorLastCreated\(\)",
            clean(repaint),
        )
    )
    result = {}
    for kind, slots in (("actor", actors), ("Ping", set(markers))):
        for family in {shape(s) for s in slots}:
            path = re.escape(family).replace(r"\[\]", r"\[[^\]\n]+\]")
            uses = re.findall(r"\b" + path + r"(?!\w)", source)
            # Ignore the editor's invalid-id array initializer, never a dynamic use.
            if kind == "Ping":
                source_mask = re.sub(
                    r"\b" + path + r"\s*=\s*c_invalidPingId\s*;", "", source
                )
                uses = re.findall(r"\b" + path + r"(?!\w)", source_mask)
            covered=set(uses).issubset(slots)
            if not covered and kind=="Ping" and re.fullmatch(r"gv_\w+\[\]",family):
                base=family[:-2]
                size=re.findall(r"\bint\[(\d+)\]\s+"+base+r"\s*;",source)
                # A dynamic read is covered only when the recipe table is
                # exhaustive for the actual declared dimension.
                covered=len(size)==1 and 1<=int(size[0])<=64 and all(
                    f"{base}[{i}]" in slots for i in range(int(size[0]))
                )
            if not uses or not covered:
                continue
            if kind == "Ping":
                drops = re.findall(r"PingDestroy\(\s*(" + path + r")\s*\)", source)
                # Worker event getters are lowered to captured frame variables.
                def releases(value):
                    n=final.count(f"PingDestroy({value}); {value}=0;")
                    match=re.fullmatch(r"(gv_\w+)\[(.+)\]",value)
                    if match:
                        base,cursor=match.groups()
                        captured=re.sub(r"\b(EventPlayer|EventUnit(?:TargetUnit)?)\(\)",r"uw\1",cursor)
                        for expr in {cursor,captured}:
                            n+=final.count(f"UMSR47_Drop_{base}({expr});")
                    return n
                if any(releases(v)<drops.count(v) for v in set(drops)):
                    continue
                import hashlib
                key="Marker"+hashlib.sha256(family.encode()).hexdigest()[:16]
                members={field for field in slots if shape(field)==family}
                strict=family.split("[")[0].split(".")[0] not in excluded
                for field in members:
                    token="Marker"+hashlib.sha256(field.encode()).hexdigest()[:16]
                    if (f'"Persistent marker mismatch {token}"' not in marker_source
                            or f'UMS_PingState("{token}",{field},false);' not in marker_source
                            or f'UMS_PingState("{token}",{field},true);' not in marker_source):
                        strict=False
                        break
                if family in slots and f'"Timed marker mismatch {key}"' in marker_source:
                    spec=(clocks or {}).get(family,())
                    if len(spec)==3 and family not in excluded:
                        from ..compiler.marker_clocks import render
                        if (all(render(t,family,spec) in workers for t in ("MarkerSeries50","MarkerClock50"))
                                and all(render(t,family,spec) in marker_source for t in
                                        ("MarkerClockSave50","MarkerClockRestore50","MarkerSeriesIO50","MarkerSeriesCheck50"))
                                and f"UMSM50_Resolve{key}(uwMarkerSerial,{family})" in workers
                                and f"UMSM50_Valid{key}()" in marker_source
                                and f"UMSM50_History{key}(true)" in marker_source
                                and f"UMSM50_History{key}(false)" in marker_source):
                            if verified is not None:
                                verified.add(family)
                            result[family] = ("Checked marker generations. Active and displaced slots, "
                                              "remaining game time, worker identities and position readback.")
                            continue
                    result[family] = ("Timed marker properties checked. Earlier generations unverified" if spec else
                                      "Timed marker properties checked. Remaining expiry clock unverified")
                    continue
                if strict and verified is not None:
                    verified.add(family)
                result[family] = ("Checked permanent marker with static model and scoped destruction"
                                  if strict else "Persistent objective marker factories and tracked destruction")
            elif all(f"{v}=null;" in final for v in uses):
                result[family] = (
                    "Observed actor templates and destruction. Animation phase is estimated."
                )
    return result
