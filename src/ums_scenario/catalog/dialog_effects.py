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
