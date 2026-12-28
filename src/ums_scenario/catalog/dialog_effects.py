"""SDK calls that preserve the last created window during ownership tracing.

These signatures grant no permission to replay the call. Arguments must be
visited independently, including any expression nested in a player loop.
"""

_WINDOW_PRESERVING = {
    "PlayerGroupActive": "playergroup",
    "PlayerGroupCount": "int playergroup",
    "PlayerGroupNextPlayer": "int playergroup int",
    "PlayerGroupPlayer": "int playergroup int",
    "FixedToInt": "int fixed",
    "IntToFixed": "fixed int",
    "IntToString": "string int",
    "FixedToString": "string fixed int",
    "UnitTypeFromString": "string string",
    "UnitGetName": "text unit",
    "GameAttributeGameValue": "string string",
    # Scalar queries consume a dialog ID without changing LastCreated.
    # This never permits emitting a property read during restoration.
    "DialogGetAnchor": "int int",
    "DialogGetChannel": "int int",
    "DialogGetHeight": "int int",
    "DialogGetImage": "string int",
    "DialogGetOffsetX": "int int",
    "DialogGetOffsetY": "int int",
    "DialogGetRelativeAnchor": "int int",
    "DialogGetRelativeDialog": "int int",
    "DialogGetRenderPriority": "int int",
    "DialogGetTitle": "text int",
    "DialogGetTransparency": "fixed int",
    "DialogGetWidth": "int int",
    "DialogSetPosition": "void int int int int",
    "DialogSetTitle": "void int text",
    "DialogSetPositionRelative": "void int int int int int int",
}


# These calls may mutate other objects. They preserve only the
# window cursor. Never admit them as replayable constructor arguments.
_OWNER_ONLY = {
    # These update an existing window. Their arguments are inspected for
    # allocations independently. Do not replay them as constructor inputs.
    "DialogSetRenderPriority": "void int int",
    "DialogSetChannel": "void int int",
    "DialogSetEnabled": "void int bool",
    "DialogSetOffscreen": "void int bool",
    # Querying a scalar bank value does not publish a window. Unit
    # restoration can dispatch events and is deliberately absent.
    "BankExists": "bool string int",
    "BankKeyExists": "bool bank string string",
    "BankSectionExists": "bool bank string",
    "BankKeyCount": "int bank string",
    "BankKeyName": "string bank string int",
    "BankSectionCount": "int bank",
    "BankSectionName": "string bank int",
    "BankValueGetAsFixed": "fixed bank string string",
    "BankValueGetAsInt": "int bank string string",
    "BankValueGetAsFlag": "bool bank string string",
    "BankValueGetAsPoint": "point bank string string",
    "BankValueGetAsString": "string bank string string",
    "BankValueGetAsText": "text bank string string",
    "PlayerHandle": "string int",
    "PlayerGroupLoopBegin": "void playergroup",
    "PlayerGroupLoopCurrent": "int",
    "PlayerGroupLoopDone": "bool",
    "PlayerGroupLoopEnd": "void",
    "PlayerGroupLoopStep": "void",
    "PortraitSetTeamColor": "void int color",
    "PortraitSetTintColor": "void int color",
    "BankLastCreated": "bank",
    "BankLoad": "bank string int",
    "BankSave": "void bank",
    "BankValueSetFromFixed": "void bank string string fixed",
    "BankValueSetFromInt": "void bank string string int",
    "BankValueSetFromString": "void bank string string string",
    "StringSub": "string string int int",
    "StringLength": "int string",
    "StringFind": "int string string bool",
    "StringCase": "string string bool",
    "StringReplace": "string string string int int",
    "StringToInt": "int string",
    "StringToFixed": "fixed string",
    "ModI": "int int int",
    # Reading a portrait or retiring a child does not allocate or destroy
    # its window. Neither operation preserves the child cursor for replay.
    "PortraitGetTriggerControl": "int int",
    "PortraitLastCreated": "int",
    "PortraitSetBorderVisible": "void int bool",
    "PortraitSetModel": "void int string bool",
    "PlayerName": "text int",
    "PlayerGetColorIndex": "int int bool",
    "PlayerType": "int int",
    "PlayerStatus": "int int",
    "TextWithColor": "text text color",
    "DialogControlDestroy": "void int",
    "PortraitSetRenderType": "void int int",
    "BoolToInt": "int bool",
    "PlayerGroupLoopCurrentDeprecated": "int",
    "StringWord": "string string int",
    "TriggerEnable": "void trigger bool",
    "DialogControlAddItem": "void int playergroup text",
    "DialogControlSelectItem": "void int playergroup int",
}


def owner_arities(core):
    """Exclude missing or changed SDK entries even when the arity matches."""
    return [[name, len(core[name]) - 1] for name, signature in {**_WINDOW_PRESERVING, **_OWNER_ONLY}.items()
            if core.get(name) == signature.split()]


# A constructor evaluates arguments before it replaces the previous
# control. These SDK calls cannot observe or export that control ID.
_CONTROL_ARGUMENTS = {
    "DialogLastCreated": "int",
    "EventPlayer": "int",
    "EventUnitPropertyChangeInt": "int",
    "IntLoopCurrent": "int",
    "IntLoopCurrentDeprecated": "int",
    "PlayerGroupLoopCurrent": "int",
    "PlayerGroupLoopCurrentDeprecated": "int",
    "StringToText": "text string",
    "StringExternal": "text string",
    "TextWithColor": "text text color",
    "Color": "color fixed fixed fixed",
    "ColorWithAlpha": "color fixed fixed fixed fixed",
    "IntToText": "text int",
    "FixedToText": "text fixed int",
    "PlayerName": "text int",
    "PlayerGetColorIndex": "int int bool",
    "libNtve_gf_ConvertPlayerColorToColor": "color int",
    "PlayerGroupAll": "playergroup",
    "PlayerGroupSingle": "playergroup int",
}


def handoff_read_arities(core):
    """These SDK reads preserve the implicit handle, not the value they return.

    The caller must inspect nested arguments. Never use this as permission
    to repeat a lookup against the post-load world.
    """
    reads = {
        # Inspect scalar payloads without opening, writing or restoring a bank.
        # BankValueRestoreUnit is deliberately outside this set.
        **{name: _OWNER_ONLY[name] for name in (
            "BankKeyExists", "BankSectionExists", "BankValueGetAsFixed",
            "BankValueGetAsInt", "BankValueGetAsFlag", "BankValueGetAsString",
            "BankValueGetAsText",
        )},
        "IntToString": _WINDOW_PRESERVING["IntToString"],
        "PlayerGroupActive": "playergroup",
        "FixedToInt": "int fixed",
        "CatalogFieldValueGet": "string int string string int",
        "UnitBehaviorGet": "string unit int",
    }
    return [[name, len(core[name])-1] for name, signature in reads.items()
            if core.get(name) == signature.split()]


def control_argument_arities(core):
    signatures = {**_WINDOW_PRESERVING, **_CONTROL_ARGUMENTS}
    return [[name, len(core[name]) - 1] for name, signature in signatures.items()
            if core.get(name) == signature.split()]


# These calls may suspend or mutate a bank. They never implicitly read the
# last-created control. Do not treat them as safe constructor arguments.
_CONTROL_TAIL = {
    "PlayerType": "int int",
    "PlayerStatus": "int int",
    "BankKeyExists": "bool bank string string",
    "BankValueGetAsFlag": "bool bank string string",
    "BankValueSetFromFlag": "void bank string string bool",
    "BankValueSetFromInt": "void bank string string int",
    "BankValueSetFromFixed": "void bank string string fixed",
    "BankValueSetFromString": "void bank string string string",
    "BankSave": "void bank",
    "BankWait": "void bank",
    "libNtve_gf_SetDialogItemChecked": "void int bool playergroup",
}


def control_tail_arities(core):
    """Signatures for the last-created read proof after a binding."""
    return [[name, len(core[name]) - 1] for name, signature in _CONTROL_TAIL.items()
            if core.get(name) == signature.split()]


# Read-only operands for a sampled window dimension. These calls are never
# repeated during reconstruction, including event-dependent lookups.
def dimension_arities(core):
    signatures = {
        "EventPlayer": ["int"],
        "EventUnit": ["unit"],
        "EventUnitDamageSourcePlayer": ["int"],
        "UnitGetOwner": ["int", "unit"],
        "UnitGetPropertyFixed": ["fixed", "unit", "int", "bool"],
        "FixedToInt": ["int", "fixed"],
    }
    return [[name,len(sig)-1] for name,sig in signatures.items() if core.get(name)==sig]


def unit_tail_arities(core):
    """Unit iteration after a control assignment, never a replay recipe."""
    signatures = {
        "UnitGroup": "unitgroup string int region unitfilter int",
        "UnitFilter": "unitfilter int int int int",
        "RegionFromId": "region int",
        "UnitGroupCount": "int unitgroup int",
        "UnitGroupUnitFromEnd": "unit unitgroup int",
        "UnitGetType": "string unit",
        "UnitGetOwner": "int unit",
        "UnitGetFacing": "fixed unit",
        "UnitGetPosition": "point unit",
        "UnitRemove": "void unit",
    }
    return [[name, len(core[name])-1] for name, signature in signatures.items()
            if core.get(name)==signature.split()]


def dispatch_tail_arities(core):
    """These calls do not read LastCreated. Never replay a trigger change."""
    signatures = {
        "TriggerEnable": ["void", "trigger", "bool"],
        "TriggerGetCurrent": ["trigger"],
        "GameAttributeGameValue": ["string", "string"],
    }
    return [[name, len(sig)-1] for name, sig in signatures.items() if core.get(name)==sig]


def flow_arities(core):
    """Effects independent of the UI cursor. Never eligible for replay."""
    signatures = {
        # Floating text uses a separate last-created handle. These calls
        # can preserve a dialog cursor, but never replace it or prove that
        # text tags themselves are restorable.
        "CinematicFade": "void bool fixed int color fixed bool",
        "TextTagAttachToUnit": "void int unit fixed",
        "TextTagAttachToUnitPoint": "void int unit string int int",
        "TextTagCreate": "int text int point fixed bool bool playergroup",
        "TextTagDestroy": "void int",
        "TextTagFogofWar": "void int bool",
        "TextTagLastCreated": "int",
        "TextTagPause": "void int bool",
        "TextTagSetAlignment": "void int int int",
        "TextTagSetBackgroundBorderSize": "void int fixed fixed",
        "TextTagSetBackgroundImage": "void int string bool",
        "TextTagSetBackgroundOffset": "void int fixed fixed",
        "TextTagSetColor": "void int int color",
        "TextTagSetEdgeImage": "void int int string int int",
        "TextTagSetFadedTransparency": "void int int fixed",
        "TextTagSetFogVisibility": "void int int",
        "TextTagSetFontSize": "void int int",
        "TextTagSetGravity": "void int fixed",
        "TextTagSetMaxSize": "void int fixed fixed",
        "TextTagSetPosition": "void int point fixed",
        "TextTagSetText": "void int text",
        "TextTagSetTextAlignment": "void int int int",
        "TextTagSetTextShadow": "void int bool",
        "TextTagSetTime": "void int int fixed",
        "TextTagSetVelocity": "void int fixed fixed",
        "TextTagShow": "void int playergroup bool",
        "TextTagShowBackground": "void int bool",
        "TextTagVisible": "bool int int",
        "TriggerCreate": "trigger string",
        "TriggerExecute": "void trigger bool bool",
        "PlayerGroupLoopBegin": "void playergroup",
        "PlayerGroupHasPlayer": "bool playergroup int",
        "PlayerGroupClear": "void playergroup",
        "PlayerGroupAdd": "void playergroup int",
        "PlayerRace": "string int",
        "PlayerHandle": "string int",
        "PlayerOptionOverride": "void int string string",
        "PlayerModifyPropertyInt": "void int int int int",
        "UnitIsAlive": "bool unit",
        "TextExpressionSetToken": "void string string text",
        "TextExpressionAssemble": "text string",
        "UnitGroupEmpty": "unitgroup",
        "UnitGroupAdd": "void unitgroup unit",
        "UnitGroupRemove": "void unitgroup unit",
        "PlayerGroupEmpty": "playergroup",
        "CameraSetBounds": "void playergroup region bool",
        "UISetWorldVisible": "void playergroup bool",
        "RegionPlayableMapSet": "void region",
        "RegionPlayableMap": "region",
        "DistanceBetweenPoints": "fixed point point",
        # A bank has its own LastCreated cursor. These calls can change
        # persistent data, but cannot read the dialog-control cursor. They
        # are only traced in-place and never replayed as constructors.
        "BankLoad": "bank string int",
        "BankLastCreated": "bank",
        "BankExists": "bool string int",
        "BankVerify": "bool bank",
        "BankSectionExists": "bool bank string",
        "BankValueIsType": "bool bank string string int",
        "BankValueGetAsString": "string bank string string",
        "BankValueGetAsInt": "int bank string string",
        "BankValueGetAsFixed": "fixed bank string string",
        "BankValueGetAsText": "text bank string string",
        "BankValueGetAsPoint": "point bank string string",
        "BankValueSetFromText": "void bank string string text",
        "BankValueSetFromPoint": "void bank string string point",
        "UISetFrameVisible": "void playergroup int bool",
        "PlayerSetLighting": "void int string fixed",
        "UnitGroupRandomUnit": "unit unitgroup int",
        "GameGetMissionTime": "fixed",
        "VisExploreArea": "void int region bool bool",
        "PointGetY": "fixed point",
        "RegionGetBoundsMax": "point region",
        "PointGetX": "fixed point",
        "RegionGetBoundsMin": "point region",
        "AngleBetweenPoints": "fixed point point",
        "TerrainShowRegion": "void region bool",
        "DataTableSetBool": "void bool string bool",
        "UnitBehaviorRemove": "void unit string int",
        "UnitBehaviorRemovePlayer": "void unit string int int",
        "PointFromId": "point int",
        "UnitSetOwner": "void unit int bool",
        "UnitSetCursor": "void unit string",
        "HelpPanelAddTip": "void playergroup text text text string",
        "TechTreeUpgradeAddLevel": "void int string int",
        "UIClearMessages": "void playergroup int",
        "BankOptionSet": "void bank int bool",
        "BankSectionRemove": "void bank string",
        "RegionCircle": "region point fixed",
        "TriggerStop": "void trigger",
        "SoundStop": "void sound bool",
        "DialogControlDestroy": "void int",
        # These calls cannot read the previous control implicitly. They
        # are not recipes and do not establish that the handle survives.
        "DialogDestroy": "void int",
        "RegionContainsPoint": "bool region point",
        "PlayerGroupLoopEnd": "void",
        "PlayerGroupLoopStep": "void",
        "PlayerGroupLoopDone": "bool",
        "PlayerGroupRemove": "void playergroup int",
        "PlayerGroupCopy": "playergroup playergroup",
        "PlayerGetPropertyInt": "int int int",
        "PlayerGetPropertyFixed": "fixed int int",
        "RegionEntireMap": "region",
        "UnitHasBehavior": "bool unit string",
        "UIDisplayMessage": "void playergroup int text",
        "libNtve_gf_RemovePlayerGroupFromPlayerGroup": "void playergroup playergroup",
        "GameSetLighting": "void string fixed",
        "SoundPlayAtPoint": "void soundlink playergroup point fixed fixed fixed",
        "SoundPlay": "void soundlink playergroup fixed fixed",
        "SoundLink": "soundlink string int",
        "SoundLastPlayed": "sound",
        "TimerStart": "void timer fixed bool int",
        "TimerLastStarted": "timer",
        "TimerGetRemaining": "fixed timer",
        "IntToString": "string int",
        "IntToFixed": "fixed int",
        "RandomFixed": "fixed fixed fixed",
        "libNtve_gf_MakeUnitUncommandable": "void unit bool",
    }
    return [[name, len(core[name])-1] for name, signature in signatures.items()
            if core.get(name)==signature.split()]
