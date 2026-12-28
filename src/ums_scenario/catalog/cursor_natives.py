"""Native operations that cannot consume the implicit dialog-control cursor.

This table is for forward data flow only. It never authorizes replay, or
promises that changes to a group, string, point or region are reversible.
"""

# Pin the reviewed operations rather than trusting a name prefix, which
# would admit callbacks and waits such as UnitGroupWaitUntilIdle.
_FAMILIES = {
    "Actor": "Send From FromScope ScopeFromUnit",
    "BankValueSetFrom": "Fixed Flag Int Point String Text Unit",
    "Bank": "Save ValueGetAsFixed ValueGetAsFlag ValueGetAsInt ValueGetAsPoint ValueGetAsString ValueGetAsText",
    "Sound": "PlayAtPoint",
    "TextTag": "AttachToUnit Create Destroy LastCreated SetColor SetFadedTransparency SetTextAlignment SetTime SetVelocity Show",
    "Unit": "GetPropertyFixed Remove SetHeight LastCreated SetCustomValue",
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
_SIGNATURES = {
    "DialogControlGetPropertyAsString": "string int int int",
    "IntToString": "string int",
    "Color255FromFixed": "int fixed",
    "ColorGetComponent": "fixed color int",
    "ActorCreate": "actor actorscope string string string string",
    "ActorSend": "void actor string",
    "ActorFrom": "actor string",
    "ActorFromScope": "actor actorscope string",
    "ActorScopeFromUnit": "actorscope unit",
    "ColorFromIndex": "color int int",
    "PointGetX": "fixed point",
    "PointGetY": "fixed point",
    "PointGetHeight": "fixed point",
    "FixedToString": "string fixed int",
    "TechTreeUpgradeCount": "int int string int",
    "TechTreeUpgradeAddLevel": "void int string int",
}

# NativeLib helpers refer to each other by short name. Only these reviewed
# bodies may be traversed. A declaration by itself cannot establish safety.
_BODIES = {
    "DialogItemImage": ("string int int", "DialogControlGetPropertyAsString"),
    "ConvertColorToString": ("string color", "IntToString Color255FromFixed ColorGetComponent"),
    "SetTintColor": ("string color fixed fixed", "ActorMsg2 ConvertColorToString FixedToString"),
    "ActorLastCreated": ("actor", "ActorFrom"),
    "MainActorofUnit": ("actor unit", "ActorFromScope ActorScopeFromUnit"),
    "KillModel": ("void actor", "ActorSend"),
    "ActorMsg1": ("string string string", ""),
    "ActorMsg2": ("string string string string", ""),
    "ConvertPlayerColorToColor": ("color int", "ColorFromIndex"),
    "ConvertXYToString": ("string fixed fixed", "FixedToString"),
    "Convert3DVectorToString": ("string fixed fixed fixed", "FixedToString"),
    "SetZ": ("string fixed", "ActorMsg1 FixedToString"),
    "SetHeight": ("string fixed", "ActorMsg1 FixedToString"),
    "SetScale": ("string fixed fixed fixed fixed", "ActorMsg1 ActorMsg2 Convert3DVectorToString FixedToString"),
    "SetOpacity": ("string fixed fixed", "ActorMsg2 FixedToString"),
    "CreateModelAtPoint": ("actor string point",
        "ActorCreate ActorSend ActorLastCreated ActorMsg1 ConvertXYToString SetHeight PointGetX PointGetY PointGetHeight"),
    "SetUpgradeLevelForPlayer": ("void int string int", "TechTreeUpgradeCount TechTreeUpgradeAddLevel"),
}


def cursor_helpers(core):
    """Expose the complete dependency set to the external symbol linker."""
    result = []
    for root in _BODIES:
        pending = [root]
        dependencies = set()
        while pending:
            short = pending.pop()
            if short in _BODIES:
                name = "libNtve_gf_" + short
                if name in dependencies:
                    continue
                signature, children = _BODIES[short]
                pending.extend(children.split())
            else:
                name = short
                signature = _SIGNATURES[short]
            if core.get(name) != signature.split():
                break
            dependencies.add(name)
        else:
            entry = "libNtve_gf_" + root
            result.append([entry, [len(core[entry])-1, sorted(dependencies)]])
    return result
