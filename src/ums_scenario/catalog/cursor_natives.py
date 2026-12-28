"""Native operations that cannot consume the implicit dialog-control cursor.

This table is for forward data flow only. It never authorizes replay, or
promises that changes to a group, string, point or region are reversible.
"""

# Pin the reviewed operations rather than trusting a name prefix, which
# would admit callbacks and waits such as UnitGroupWaitUntilIdle.
_FAMILIES = {
    "String": "Case Compare Contains Equal External ExternalAsset ExternalHotkey Find Length Replace ReplaceWord Sub ToAbilCmd ToDateTime ToFixed ToInt ToText Word",
    "IntTo": "DateTime Fixed String Text",
    "FixedTo": "Int String Text TextAdvanced",
    "Text": "Case ReplaceWord WithColor",
    "Color": "255FromFixed FromIndex GetComponent WithAlpha",
    "Point": "FromId FromName GetFacing GetHeight GetX GetY Interpolate PathingCliffLevel PathingCost PathingIsConnected PathingPassable Reflect Set SetFacing SetHeight WithOffset WithOffsetPolar",
    "Region": "Circle ContainsPoint Empty EntireMap FromId FromName GetAttachUnit GetBoundsMax GetBoundsMin GetCenter GetOffset RandomPoint Rect",
    "PlayerGroup": "Active Add All Alliance Clear Copy Count Empty HasPlayer NextPlayer Player Remove Single",
    "UnitGroup": "Add AddUnitGroup Alliance CenterOfGroup Clear ClosestToPoint Copy Count Empty Filter FilterAlliance FilterPlane FilterPlayer FilterRegion FilterThreat FromId HasUnit Idle NearestUnit RandomUnit Remove RemoveUnitGroup Search Selected TestPlane Unit UnitFromEnd",
    "CatalogField": "ValueGet ValueGetAsInt ValueGetAsFixed ValueGetAsText ValueGetAsBool",
    "TimerGet": "Duration Elapsed Remaining",
}


def cursor_native_arities(catalog, core):
    """Require matching native declarations from both inventories."""
    result = []
    for family, members in _FAMILIES.items():
        for suffix in members.split():
            name = family + suffix
            row = catalog.get(name, {})
            signature = row.get("sdk")
            if (signature and "natives.galaxy" in row.get("sources", ())
                    and signature == row.get("editor97563") == core.get(name)):
                result.append([name, len(signature) - 1])
    return result


# Reviewed NativeLib dependency closures. The actor cursor is independent
# of the dialog cursor. Neither world changes nor actor messages are replayed.
_HELPERS = {
    "libNtve_gf_CreateModelAtPoint": {
        "libNtve_gf_CreateModelAtPoint": "actor string point",
        "ActorCreate": "actor actorscope string string string string",
        "ActorSend": "void actor string",
        "libNtve_gf_ActorLastCreated": "actor",
        "ActorFrom": "actor string",
        "libNtve_gf_ActorMsg1": "string string string",
        "libNtve_gf_ConvertXYToString": "string fixed fixed",
        "libNtve_gf_SetHeight": "string fixed",
        "PointGetX": "fixed point",
        "PointGetY": "fixed point",
        "PointGetHeight": "fixed point",
        "FixedToString": "string fixed int",
    },
    "libNtve_gf_SetUpgradeLevelForPlayer": {
        "libNtve_gf_SetUpgradeLevelForPlayer": "void int string int",
        "TechTreeUpgradeCount": "int int string int",
        "TechTreeUpgradeAddLevel": "void int string int",
    },
}


def cursor_helpers(core):
    """Keep transitive dependencies visible to the external symbol linker."""
    return [
        [name, [len(core[name])-1, sorted(dependencies)]]
        for name, dependencies in _HELPERS.items()
        if all(core.get(key) == sig.split() for key, sig in dependencies.items())
    ]
