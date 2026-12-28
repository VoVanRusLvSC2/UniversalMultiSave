"""Native operations that cannot consume the implicit dialog-control cursor.

This table is for forward data flow only. It never authorizes replay, or
promises that changes to a group, string, point or region are reversible.
"""

# Pin the reviewed operations rather than trusting a name prefix, which
# would admit callbacks and waits such as UnitGroupWaitUntilIdle.
_FAMILIES = {
    "Actor": "Send From FromActor FromScope ScopeFromUnit",
    # Primitive reads do not implicitly select a control. Handle lookups
    # require a separate alias proof and are deliberately outside this set.
    "DataTable": "ValueExists",
    "DataTableGet": "Bool Byte Fixed Int String Text",
    "Preload": "Sound",
    "HelpPanel": "AddTip",
    "UI": "SetCursorVisible SetFrameVisible SetGameMenuItemVisible MessageLogPanelSetVisible FlyerHelperOverride FlyerHelperClearOverride SetDragSelectEnabled DisplayMessage ClearMessages",
    "BankValueSetFrom": "Fixed Flag Int Point String Text Unit",
    "Bank": "Save ValueGetAsFixed ValueGetAsFlag ValueGetAsInt ValueGetAsPoint ValueGetAsString ValueGetAsText",
    "Sound": "ChannelMute ChannelSetVolume SetReverbForPlayers PlayOnUnitForPlayer PlayAtPointForPlayer SetVolume PlayForPlayer PlayAtPoint Link Play Stop StopAllTriggerSounds",
    "Camera": "Shake SetMouseRotates SetVerticalFieldOfView ApplyInfo InfoFromId Save FollowUnitGroup GetTarget ShakeStart ShakeStop LockInput Pan SetData SetValue Restore SetBounds InfoGetValue InfoDefault",
    "VisRevealer": "Create LastCreated Destroy Enable Update",
    "Water": "SetState",
    "Trigger": "IsEnabled Stop ActiveCount Destroy",
    "Player": "StartLocation OptionOverride Status Type Name GetColorIndex ScoreValueGetAsInt",
    "Environment": "Show",
    "Game": "SetSpeedLocked SetSpeedValue SetMissionTimePaused SetSeed AttributeGameValue SetBackground SetLighting",
    "Soundtrack": "Play Pause",
    "RegionPlayableMap": "Set",
    "Terrain": "ShowRegion",
    "": "RandomFixed AbsF AbsI Ceiling CeilingI Floor FloorI MaxF MaxI MinF MinI ModF ModI "
        "Pow Pow2 Pow2I PowI Round RoundI Tan Trunc TruncI Order OrderTargetingUnit OrderTargetingPoint AbilityCommand Sin Cos SquareRoot AngleBetweenPoints DistanceBetweenPoints",
    "TextTag": "AttachToUnit Create Destroy LastCreated SetColor SetFadedTransparency SetTextAlignment SetTime SetVelocity Show",
    "UnitAbility": "Show Reset AddChargeUsed",
    "Objective": "CreateForPlayers",
    "TimerWindow": "Create LastCreated ShowBorder Show",
    "Ping": "LastCreated SetTooltip",
    "UnitOrder": "Count",
    "UnitWeapon": "Count Get Add Remove",
    "AbilityCommandGet": "Ability",
    "EventUnit": "Ability Behavior TargetUnit TargetPoint DamageSourcePlayer Cargo CreatedUnit "
                 "DamageSourceUnit DamageAbsorbed DamageAmount RangeUnit PropertyChangeFixed "
                 "DamageEffect PropertyChangeInt",
    "EventPlayerEffectUsed": "Unit UnitOwner Point AmountInt AmountFixed",
    "UnitBehavior": "CountAll Get Enabled DurationTotal EffectUnit GetChargeRegen GetChargeRegenFull "
                    "GetChargeUsed GetCooldown HasFlag DamageModifyLimit DamageModifyRemaining",
    "Unit": "BehaviorRemovePlayer FromId Create ControlGroupAddUnit AbilityCheck BehaviorDuration BehaviorEffectPlayer FlashSelection AbilityAddCooldown Count Filter GetType GetOwner GetFacing GetHeight GetPosition GetCustomValue HasBehavior2 "
            "IsSelected LastCreatedGroup TypeTestAttribute SetTeamColorIndex StatusBarClearOverride IsAlive GetPropertyFixed SetPropertyFixed Kill Remove SetHeight LastCreated SetCustomValue "
            "BehaviorAdd BehaviorRemove BehaviorCount HasBehavior IssueOrder SetFacing AbilityEnable Select SetCursor SetPosition SetScale SetState",
    "String": "Case Compare Contains Equal External ExternalAsset ExternalHotkey Find Length Replace ReplaceWord Sub ToAbilCmd ToDateTime ToFixed ToInt ToText Word",
    "BoolTo": "Int",
    "IntTo": "DateTime Fixed String Text",
    "FixedTo": "Int String Text TextAdvanced",
    "Text": "Case ReplaceWord WithColor",
    "Color": "255FromFixed FromIndex GetComponent WithAlpha",
    "Point": "FromId FromName GetFacing GetHeight GetX GetY Interpolate PathingCliffLevel PathingCost PathingIsConnected PathingPassable Reflect Set SetFacing SetHeight WithOffset WithOffsetPolar",
    "Region": "AttachToUnit Circle ContainsPoint Empty EntireMap PlayableMap FromId FromName GetAttachUnit GetBoundsMax GetBoundsMin GetCenter GetOffset RandomPoint Rect",
    "PlayerGroup": "Active Add All Alliance Clear Copy Count Empty HasPlayer NextPlayer Player Remove Single",
    "UnitGroup": "Select Add AddUnitGroup Alliance CenterOfGroup Clear ClosestToPoint Copy Count Empty Filter FilterAlliance FilterPlane FilterPlayer FilterRegion FilterThreat FromId HasUnit Idle NearestUnit RandomUnit Remove RemoveUnitGroup Search Selected TestPlane Unit UnitFromEnd",
    "Catalog": "EntryScope",
    "CatalogField": "ValueSet ValueGet ValueGetAsInt ValueGetAsFixed ValueGetAsText ValueGetAsBool",
    "TimerGet": "Duration Elapsed Remaining",
}


def trigger_subscriptions(catalog, core):
    """Native event registrations borrow the callback without replacing it.

    This registry proves handle identity only. It never schedules a callback
    or authorizes replay of the subscription or its other arguments.
    """
    for name, row in sorted(catalog.items()):
        signature = row.get("sdk")
        if (signature and signature[:2] == ["void", "trigger"] and "trigger" not in signature[2:]
                and name.startswith("TriggerAddEvent")
                and {"Native", "Event"} <= set(row.get("guiFlags", ()))
                and "natives.galaxy" in row.get("sources", ())
                and signature == row.get("editor97563") == core.get(name)):
            yield [name, len(signature) - 1]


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
# Only NativeLib wrappers that read an explicit item and player. This
# certifies cursor independence, never whether a frame accepts a property.
_ITEM_READS = {
    "Text": ("Text", "Tooltip"),
    "String": ("EditValue", "Style", "Image"),
    "Fixed": ("Value", "MaximumValue", "MinimumValue"),
    "Bool": ("IsChecked",),
    "Color": ("Color",),
    "Int": ("ImageType",),
}

_SIGNATURES = {
    **{"DialogControlGetPropertyAs" + kind: kind.lower() + " int int int" for kind in _ITEM_READS},
    "GameMapIsBlizzard": "bool",
    "PlayerGroupSingle": "playergroup int",
    "UIFrameVisible": "bool int int",
    "UISetFrameVisible": "void playergroup int bool",
    "UISetMode": "void playergroup int fixed",
    "StringExternal": "text string",
    "StringToText": "text string",
    "PointWithOffsetPolar": "point point fixed fixed",
    "UnitGroupEmpty": "unitgroup",
    "UnitGroupAdd": "void unitgroup unit",
    "UnitSetState": "void unit int bool",
    "RandomFixed": "fixed fixed fixed",
    "UnitCreate": "unitgroup int string int int point fixed",
    "UnitLastCreatedGroup": "unitgroup",
    "RegionGetBoundsMin": "point region",
    "RegionGetBoundsMax": "point region",
    "AbsF": "fixed fixed",
    "CameraPan": "void int point fixed fixed fixed bool",
    "CameraSetValue": "void int int fixed fixed fixed fixed",
    "IntToString": "string int",
    "Color255FromFixed": "int fixed",
    "ColorGetComponent": "fixed color int",
    "ActorCreate": "actor actorscope string string string string",
    "ActorSend": "void actor string",
    "ActorFrom": "actor string",
    "ActorFromScope": "actor actorscope string",
    "ActorScopeFromUnit": "actorscope unit",
    "ColorFromIndex": "color int int",
    "Point": "point fixed fixed",
    "PointSetHeight": "void point fixed",
    "PointSetFacing": "void point fixed",
    "PingCreate": "int playergroup string point color fixed",
    "PointGetX": "fixed point",
    "PointGetY": "fixed point",
    "PointGetHeight": "fixed point",
    "FixedToString": "string fixed int",
    "UnitBehaviorAdd": "void unit string unit int",
    "UnitBehaviorRemove": "void unit string int",
    "AngleBetweenPoints": "fixed point point",
    "UnitGetPosition": "point unit",
    "UnitSetFacing": "void unit fixed fixed",
    "RegionContainsPoint": "bool region point",
    "PlayerGroupNextPlayer": "int playergroup int",
    "PlayerGroupAdd": "void playergroup int",
    "PlayerGroupRemove": "void playergroup int",
    "PlayerGroupHasPlayer": "bool playergroup int",
    "PlayerGroupCopy": "playergroup playergroup",
    "PlayerGroupEmpty": "playergroup",
    "CameraPan": "void int point fixed fixed fixed bool",
    "CameraSetValue": "void int int fixed fixed fixed fixed",
    "PlayerSetAlliance": "void int int int bool",
    "Cos": "fixed fixed",
    "Sin": "fixed fixed",
    "PointGetFacing": "fixed point",
    "ActorRegionCreate": "actor actorscope string region",
    "ActorScopeKill": "void actorscope",
    "ActorScopeFromActor": "actorscope actor",
    "ActorRegionSend": "void actor int string string string",
    "StringToFixed": "fixed string",
    "CatalogFieldValueGet": "string int string string int",
    "StringLength": "int string",
    "MakeMsgTextureSelectBySlot": "string string int string",
    "StringReplaceWord": "string string string string int bool",
    "TechTreeUpgradeCount": "int int string int",
    "TechTreeUpgradeAddLevel": "void int string int",
}

# NativeLib helpers refer to each other by short name. Only these reviewed
# bodies may be traversed. A declaration by itself cannot establish safety.
_BODIES = {
    **{"DialogItem" + prop: (kind.lower() + " int int", "DialogControlGetPropertyAs" + kind)
       for kind, properties in _ITEM_READS.items() for prop in properties},
    "PlayerInCinematicMode": ("bool int", "PlayerGroupHasPlayer"),
    "PlayerInStoryMode": ("bool int", "PlayerGroupHasPlayer"),
    "_StoreGameUIVisibleStates": ("void bool playergroup int",
        "GameMapIsBlizzard PlayerGroupNextPlayer PlayerGroupSingle UIFrameVisible UISetFrameVisible"),
    "HideGameUI": ("void bool playergroup",
        "GameMapIsBlizzard PlayerGroupNextPlayer PlayerGroupSingle UISetFrameVisible UISetMode "
        "PlayerInCinematicMode PlayerInStoryMode _StoreGameUIVisibleStates"),
    "FormatTipTitle": ("text text int", "StringExternal StringToText"),
    "PointOffsetTowardsPoint": ("point point fixed point", "PointWithOffsetPolar AngleBetweenPoints"),
    "AttachActorToUnit": ("actor unit string string", "ActorScopeFromUnit ActorCreate ActorLastCreated ActorSend"),
    "ConvertUnitToUnitGroup": ("unitgroup unit", "UnitGroupEmpty UnitGroupAdd"),
    "MakeUnitInvulnerable": ("void unit bool", "UnitSetState"),
    "RandomAngle": ("fixed", "RandomFixed"),
    "ShowHideDoodadsInRegion": ("void bool region string",
        "ActorRegionCreate ActorLastCreated ActorRegionSend ActorScopeKill ActorScopeFromActor"),
    "ShowHideUnit": ("void unit bool", "UnitSetState"),
    "RandomAngle": ("fixed", "RandomFixed"),
    "CreateUnitsWithDefaultFacing": ("void int string int int point",
        "CatalogFieldValueGet RandomAngle StringToFixed UnitCreate"),
    "PointFromXYZ": ("point fixed fixed fixed", "Point PointSetHeight"),
    "PointFacingAngle": ("point point fixed", "PointFromXYZ PointGetX PointGetY PointGetHeight PointSetFacing"),
    "CreatePingFacingAngle": ("void playergroup string point color fixed fixed", "PointFacingAngle PingCreate"),
    "CreateUnitsAtPoint2": ("void int string int int point", "UnitCreate PointGetFacing"),
    "UnitCreateFacingPoint": ("unitgroup int string int int point point", "UnitCreate AngleBetweenPoints UnitLastCreatedGroup"),
    "WidthOfRegion": ("fixed region", "AbsF PointGetX RegionGetBoundsMax RegionGetBoundsMin"),
    "HeightOfRegion": ("fixed region", "AbsF PointGetY RegionGetBoundsMax RegionGetBoundsMin"),
    "Destroy": ("string", ""),
    "SwooshCamera": ("void int fixed fixed point fixed", "CameraPan CameraSetValue"),
    "DialogItemImage": ("string int int", "DialogControlGetPropertyAsString"),
    "ConvertColorToString": ("string color", "IntToString Color255FromFixed ColorGetComponent"),
    "SetTintColor": ("string color fixed fixed", "ActorMsg2 ConvertColorToString FixedToString"),
    "ActorLastCreated": ("actor", "ActorFrom"),
    "MakeUnitUncommandable": ("void unit bool", "UnitBehaviorAdd UnitBehaviorRemove"),
    "ClearAlliance": ("void int int", "PlayerSetAlliance"),
    "MakeAlly": ("void int int", "PlayerSetAlliance"),
    "SetAllianceOneWay": ("void int int int", "PlayerSetAlliance ClearAlliance MakeAlly"),
    "SetAlliance": ("void int int int", "SetAllianceOneWay"),
    "SetPlayerGroupAlliance": ("void playergroup int", "SetAllianceOneWay PlayerGroupNextPlayer"),
    "MakeModelFaceAngle": ("void actor fixed", "ActorSend Cos SetRotation Sin"),
    "CreateModelWithPointFacing": ("void string point",
        "CreateModelAtPoint ActorLastCreated MakeModelFaceAngle PointGetFacing"),
    "SwooshCamera": ("void int fixed fixed point fixed", "CameraPan CameraSetValue"),
    "ArithmeticIntClamp": ("int int int int", ""),
    "ArithmeticRealClamp": ("fixed fixed fixed fixed", ""),
    "AddPlayerGroupToPlayerGroup": ("void playergroup playergroup", "PlayerGroupNextPlayer PlayerGroupAdd"),
    "RemovePlayerGroupFromPlayerGroup": ("void playergroup playergroup", "PlayerGroupNextPlayer PlayerGroupRemove"),
    "UnionOfPlayerGroups": ("playergroup playergroup playergroup", "PlayerGroupCopy AddPlayerGroupToPlayerGroup"),
    "IntersectionOfPlayerGroups": ("playergroup playergroup playergroup",
        "PlayerGroupEmpty PlayerGroupNextPlayer PlayerGroupHasPlayer PlayerGroupAdd"),
    "MakeUnitFacePoint": ("void unit point fixed", "UnitSetFacing AngleBetweenPoints UnitGetPosition"),
    "UnitInRegion": ("bool unit region", "RegionContainsPoint UnitGetPosition"),
    "UnitSetVariation": ("void unit string int string",
        "SendActorMessageToUnit ModelSwap StringLength MakeMsgTextureSelectBySlot"),
    "SendActorMessageToUnit": ("void unit string", "ActorSend MainActorofUnit"),
    "CreateActorAtPoint": ("actor string point",
        "PointGetX PointGetY PointGetHeight ActorCreate ActorLastCreated SetPositionH ActorSend"),
    "CreateExplosionAtPoint": ("void int int point", "CreateActorAtPoint ActorLastCreated ActorSend"),
    "AttachModelToUnit": ("actor unit string string", "ActorScopeFromUnit ActorCreate ActorLastCreated"),
    "PlayAnimation": ("void actor string string int fixed", "StringReplaceWord FixedToString ActorSend"),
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
    from .cursor_messages import MESSAGES
    bodies = {**MESSAGES, **_BODIES}
    for root in bodies:
        pending = [root]
        dependencies = set()
        while pending:
            short = pending.pop()
            if short in bodies:
                name = "libNtve_gf_" + short
                if name in dependencies:
                    continue
                signature, children = bodies[short]
                pending.extend(children.split())
            else:
                name = short
                # A catalog rebuilt against a smaller SDK may omit a
                # generated helper referenced by a manually reviewed body.
                if short not in _SIGNATURES:
                    break
                signature = _SIGNATURES[short]
            if core.get(name) != signature.split():
                break
            dependencies.add(name)
        else:
            entry = "libNtve_gf_" + root
            result.append([entry, [len(core[entry])-1, sorted(dependencies)]])
    return result


# Audited SwarmLib.SC2Lib action closures. The wait belongs to the spawned
# thread, not to the caller. This table says nothing about audio replay.
_SWARM_ACTIONS = {
    "StopSoundLinkCurrentlyPlayingasMusic": (0, "SoundLastPlayed SoundStop"),
    "PlaySoundLinkasMusic": (3, "EventUnit UnitGetOwner PlayerGroupAll SoundtrackPause "
                               "SoundLastPlayed SoundWait SoundPlay SoundStop"),
}


def startup_actions(catalog, core):
    """Inventory changes and group orders can dispatch gameplay events."""
    for name in ("UnitInventoryContainer", "UnitInventoryContainerOpen", "UnitInventoryCreate",
                 "UnitInventoryLastCreated", "UnitInventoryMove", "UnitInventoryRemove",
                 "UnitInventorySlot", "UnitGroupIssueOrder"):
        row = catalog.get(name, {})
        signature = row.get("sdk")
        if (signature and "natives.galaxy" in row.get("sources", ())
                and signature == row.get("editor97563") == core.get(name)):
            yield name, len(signature)-1


def cursor_factories(catalog, core):
    """Imported constructors whose first statement replaces the control cursor.

    CampaignLib.galaxy (SHA-256 1c74ef7ba281008044af108f1a38ef13719f24236b0fa94c6eff759933c5227d)
    calls DialogControlCreate(dialog, type) before its grid and text setters.
    Only the first call matters here. No grid geometry is inferred or replayed.
    """
    native = "DialogControlCreate"
    entry = catalog.get(native, {})
    if not (entry.get("sdk") == entry.get("editor97563") == core.get(native) == ["int", "int", "int"]):
        return []
    return [("libCamp_gf_CreateDialogItemInGrid", ["TriggerLibs/CampaignLib", 8, 1, native])]


def swarm_cursor_actions(catalog, core):
    result = []
    for short, (arity, calls) in _SWARM_ACTIONS.items():
        deps = calls.split()
        # Hidden NativeLib wrapper 8457B54F forwards to SoundPlayForPlayer.
        natives = set(deps)
        if "SoundPlay" in natives:
            if core.get("SoundPlay") != ["void", "soundlink", "playergroup", "fixed", "fixed"]:
                continue
            natives.remove("SoundPlay")
            natives.add("SoundPlayForPlayer")
            deps.append("SoundPlayForPlayer")
        if all(core.get(name) and core[name] == catalog.get(name, {}).get("sdk")
               == catalog[name].get("editor97563") for name in natives):
            name = "libHots_gf_" + short
            result.append([name, [arity, [name, *deps]]])
    return result
