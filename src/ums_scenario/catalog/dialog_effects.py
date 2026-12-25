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
    "DialogSetPosition": "void int int int int",
    "DialogSetTitle": "void int text",
    "DialogSetPositionRelative": "void int int int int int int",
}


def owner_arities(core):
    """Exclude missing or changed SDK entries even when the arity matches."""
    return [[name, len(core[name]) - 1] for name, signature in _WINDOW_PRESERVING.items()
            if core.get(name) == signature.split()]


# A constructor evaluates arguments before it replaces the previous
# control. These SDK calls cannot observe or export that control ID.
_CONTROL_ARGUMENTS = {
    "DialogLastCreated": "int",
    "EventPlayer": "int",
    "EventUnitPropertyChangeInt": "int",
    "IntLoopCurrent": "int",
    "IntLoopCurrentDeprecated": "int",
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


def control_argument_arities(core):
    signatures = {**_WINDOW_PRESERVING, **_CONTROL_ARGUMENTS}
    return [[name, len(core[name]) - 1] for name, signature in signatures.items()
            if core.get(name) == signature.split()]
