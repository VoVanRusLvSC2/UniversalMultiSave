"""Redirect native GUI calls without changing arguments, evaluation order or owners."""

import re
import zlib

from ..source import clean

ACTION_IDS = {
    "TimerStart": "00000042",
    "TimerRestart": "00000043",
    "libNtve_gf_StopTimer": "5C9399D4",
    "TimerPause": "00000044",
    "TimerGetElapsed": "00000045",
    "TimerGetRemaining": "00000046",
    "TimerGetDuration": "00000047",
    "TimerIsPaused": "00000194",
    "DialogControlFadeTransparency": "C609209E",
    "DialogControlAddItem": "35C389F3",
    "DialogControlRemoveItem": "4555558B",
    "DialogControlRemoveAllItems": "E4F31187",
    "DialogDestroyAll": "A87DDC9C",
    "DialogDestroy": "F4B5BEE7",
    "DialogSetPosition": "00E1B2D9",
    "DialogSetPositionRelative": "7A5DF994",
    "DialogSetPositionRelativeToUnit": "CF27B0C8",
    "DialogSetPositionRelativeToUnitWithAnchor": "1692203C",
    "TimerWindowShowBorder": "F8CE3E4B",
    "TimerWindowCreate": "3FCF7471",
    "TimerWindowSetTitle": "00000473",
    "TechTreeSetProduceCap": "5FA21D64",
    "TechTreeAbilityAllow": "0F7C3248",
    "TechTreeUnitAllow": "51A273F5",
    "TechTreeUpgradeAllow": "0B0A4FBE",
    "TechTreeBehaviorAllow": "00000171",
    "TechTreeSpecificRequirementEnable": "FF56BC56",
    "TechTreeRequirementsEnable": "00000227",
    "TechTreeRestrictionsEnable": "12A2BFA8",
    "DialogControlSetPropertyAsFixed": "0F43A72A",
    "DialogControlSetPropertyAsInt": "5DEFD2A0",
    "libNtve_gf_SetDialogItemFillColor": "0BE35026",
    "libNtve_gf_SetDialogItemHotkey": "405648E4",
    "libNtve_gf_SetDialogItemAllowedMouseButtons": "DD656F90",
    "libNtve_gf_SetDialogItemUnitLink": "D5C6C608",
    "libNtve_gf_SetDialogItemRenderType": "B4E65256",
    "libNtve_gf_SetDialogItemTeamColor": "5FEFE214",
    "libNtve_gf_SetDialogItemTintColor": "53D6FB68",
    "libNtve_gf_SetDialogItemAcceptMouse": "E48A04F2",
    "libNtve_gf_SetDialogItemBackgroundVisible": "30122AF8",
    "libNtve_gf_SetDialogItemCamera": "33761368",
    "libNtve_gf_SetDialogItemModel": "C8CCD88A",
    "libNtve_gf_SetDialogItemDesaturationColor": "66FCC01F",
    "libNtve_gf_SetDialogItemTextWriteout": "DA95549D",
    "libNtve_gf_SetDialogItemTextWriteoutDuration": "29F59B61",
    "libNtve_gf_SetDialogItemClickOnDown": "8B9F65D1",
    "libNtve_gf_SetDialogItemRenderPriority": "62157B3C",
    "libNtve_gf_SetDialogItemImageType2": "C55E1E32",
    "libNtve_gf_SetDialogItemBlendMode": "B20C9535",
    "libNtve_gf_SetDialogItemImageType": "2B97DDF4",
    "libNtve_gf_SetDialogItemImage2": "8BE6BD8F",
    "libNtve_gf_SetDialogItemTooltip": "E786CA75",
    "libNtve_gf_SetDialogItemStyle": "3C8304BE",
    "libNtve_gf_SetDialogItemColor": "976E02E6",
    "libNtve_gf_SetDialogItemEditorValue": "F73FDB4C",
    "libNtve_gf_SetDialogItemChecked": "45EF1251",
    "libNtve_gf_SetDialogItemMaximumValue": "F2E12806",
    "libNtve_gf_SetDialogItemMinimumValue": "C5C8712D",
    "libNtve_gf_SetDialogItemCurrentValue": "934CE3DF",
    "libNtve_gf_SetDialogItemRotation": "F5FF70C2",
    "libNtve_gf_CreateDialogItemLabel": "613EA67B",
    "libNtve_gf_CreateDialogItemButton": "096ADF1D",
    "libNtve_gf_CreateDialogItemCheckBox": "536FF98E",
    "libNtve_gf_SetDialogItemText": "BA583993",
    "CameraApplyInfo": "A1037B3E",
    "UIShowTextCrawl": "CCA8EC70",
    "UIHideTextCrawl": "2DFC944D",
    "CameraLockInput": "00000326",
    "CameraPan": "DC635AEF",
    "libNtve_gf_CatalogFieldValueSetAsReal": "22AACFEE",
    "libNtve_gf_CatalogFieldValueModifyBasedOnDefaultValue": "16F885F6",
    "libNtve_gf_CatalogReferenceSetAsReal": "804105E9",
    "libNtve_gf_CatalogReferenceModifyBasedOnDefaultValue": "7261B967",
    "CatalogFieldValueModify": "56331453",
    "CatalogFieldValueSet": "03D7A0F2",
    "CatalogLinkReplace": "D0BCDC98",
    "CatalogReferenceModify": "CC1B23D8",
    "CatalogReferenceSet": "02E83924",
    "DialogControlCreate": "1005DE91",
    "DialogControlCreateInPanel": "570478C9",
    "DialogControlCreateInPanelFromTemplate": "7319128A",
    "DialogControlCreateFromTemplate": "5C08CD1C",
    "DialogControlHookup": "397B15D6",
    "DialogControlHookupStandard": "CC29332F",
    "DialogControlSetPropertyAsBool": "BC8EE8F6",
    "libNtve_gf_SetDialogItemDesaturated": "E997B568",
    "DialogControlSetPropertyAsColor": "BB078836",
    "DialogControlSetPropertyAsText": "6D32EA83",
    "GamePauseAllCharges": "38D102EB",
    "GamePauseAllCooldowns": "344B7296",
    "GameSetLighting": "BB08B228",
    "RegionPlayableMapSet": "9AD8B4CA",
    "SoundChannelPause": "43EB1F65",
    "SoundPause": "9BA6D89A",
    "SoundSetOffset": "5CF85ABA",
    "SoundSetPosition": "00000185",
    "SoundSetVolume": "00000184",
    "SoundPlayOnUnit": "2E34DB85",
    "SoundPlayOnUnitForPlayer": "63857CE2",
    "SoundPlayAtPoint": "BBBDE723",
    "SoundPlayAtPointForPlayer": "37EFFD14",
    "SoundPlay": "8457B54F",
    "SoundPlayForPlayer": "651D9322",
    "SoundtrackPause": "5A41C578",
    "SoundtrackPlay": "9D67F076",
    "SoundtrackStop": "BF972A93",
    "SoundtrackStopCurrent": "29E51225",
    "TransmissionSendForPlayerSelect": "00B542C6",
    "TriggerAddEventUnitRegion": "00000041",
    "TriggerAddEventUnitRangePoint": "E267A52A",
    "TriggerAddEventPlayerPropChange": "B83E0A67",
    "TriggerAddEventDialogControl": "B5222B7D",
    "TriggerStop": "698FE891",
    "TriggerDestroy": "F97DA2B8",
    "TriggerGetExecCount": "00000114",
    "TriggerGetEvalCount": "00000113",
    "UIDisplayMessage": "0366EE04",
    "BoardCreate": "503B2E7F",
    "BoardDestroy": "00000448",
    "BoardShowAll": "00000449",
    "BoardSetAnchor": "49934F8F",
    "BoardItemSetText": "00000457",
    "BoardItemSetTextColor": "00000458",
    "BoardItemSetIcon": "00000460",
    "BoardSetName": "00000450",
    "BoardItemSetBackgroundColor": "00000459",
    "BoardSetState": "00000451",
    "libNtve_gf_ShowHideLeaderboard": "42E3909E",
    "BoardMinimizeSetState": "7D06D8AB",
    "BoardItemSetSortValue": "00000462",
    "BoardSort": "00000463",
    "BoardItemSetFontSize": "23BAB430",
    "DialogControlSetPropertyAsString": "532D2F6A",
    "libNtve_gf_SetDialogItemImage": "D5F9189A",
    "libNtve_gf_CreateDialogItemImage": "CFF28424",
    "DialogControlSetVisible": "E37ACA0E",
    "DialogControlSetEnabled": "CF9D5789",
    "DialogControlSetPosition": "A2C9BF0F",
    "DialogControlSetPositionRelative": "A36F87CD",
    "DialogControlSetFullDialog": "96B15E03",
    "DialogControlSetSize": "B71342F4",
    "PlayerSetSkin": "D3BCC3BA",
    "UISetMode": "8EDD3557",
    "UnitSetScale": "00000228",
    "UnitSetHeight": "5B98BEAA",
    "VisFillArea": "9A321718",
    "VisExploreArea": "D463A836",
}
API = "A55E0401"
# Some natives have no matching function definition in NativeLib.TriggerLib.
SCRIPT_ACTIONS = tuple(ACTION_IDS) + ("SoundAttachUnit",)


def observer_sites(source, blocked=(), *, targets=SCRIPT_ACTIONS):
    """Direct Recovery calls in a file, GUI statement list or expression."""
    from ..frontend.recovery_ast import call_sites
    wanted = set(targets).difference(blocked)
    if not any(name in source for name in wanted):
        return []
    def contexts():
        yield "", ""
        yield "void UMSFragment(){\n","\n}"
        yield "void UMSFragment(){\n",";\n}"
        # GUI can put the opening and closing braces in separate script
        # nodes. Complete only block delimiters, never a partial function call.
        from ..parser.lexer import tokens
        depth=missing=0
        for token in tokens(source):
            if token.text=="{":
                depth+=1
            elif token.text=="}":
                if depth:
                    depth-=1
                else:
                    missing+=1
        if missing or depth:
            yield "void UMSFragment(){\n"+"{"*missing+"\n","\n"+"}"*(depth+1)
    for prefix,suffix in contexts():
        sites=call_sites(prefix+source+suffix,wanted,exclude_local=True)
        if sites is None:
            continue
        result=[]
        for start,end,name in sorted(sites):
            start-=len(prefix)
            end-=len(prefix)
            if start<0 or source[start:end]!=name:
                raise ValueError(f"Recovery observer range mismatch for {name}")
            result.append((start,end,name))
        return result
    # Incomplete snippets spanning GUI nodes cannot prove a call in isolation.
    # The complete emitted script is audited separately for residual calls.
    return []


def route_observers(source, blocked=()):
    parts=[]
    last=0
    for start,end,name in observer_sites(source,blocked):
        parts.extend((source[last:start],"UMSX_"+name))
        last=end
    return "".join(parts)+source[last:]


def adapter_id(name):
    """Match the stable IDs in the mod's hidden native function declarations."""
    return "%08X" % (
        zlib.crc32(("UMS:FunctionDefobserve30/" + name).encode()) & 0xFFFFFFFF
    )


def route_xml(root):
    """Keep the original Ntve parameter definitions, including anchors and presets."""
    by_id = {v: k for k, v in ACTION_IDS.items()}
    for owner in [root, *root.findall("Library")]:
        if owner.get("Id") == API:
            continue
        for ref in owner.findall(
            "./Element[@Type='FunctionCall']/FunctionDef[@Library='Ntve']"
        ):
            name = by_id.get(ref.get("Id"))
            if name:
                ref.set("Library", API)
                ref.set("Id", adapter_id(name))


def route_libraries(root, code):
    """Route bodies by author ownership even when they precede the GUI trigger section."""
    from .call_graph import functions

    prefixes = tuple(
        "lib" + node.get("Id") + "_"
        for node in root.findall("Library")
        if node.get("Id") and node.get("Id") != API
    )
    # GUI variable initializers live before the trigger section. They can create
    # a template handle before the first callback or even the first checkpoint.
    owned = {"InitGlobals"}
    for node in root.findall("./Element[@Type='CustomScript']/ScriptCode"):
        if node.text:
            try:
                owned.update(fn.name for fn in functions(node.text))
            except ValueError:
                # A fragment can cross GUI nodes. The residual call audit still runs.
                continue

    bodies=list(functions(code))
    local={fn.name for fn in bodies if fn.name in SCRIPT_ACTIONS}

    def decorate(text):
        return route_observers(text,local)

    for lib in root.findall("Library"):
        if lib.get("Id") != API:
            for node in lib.findall("Element/ScriptCode"):
                if node.text:
                    node.text = decorate(node.text)
    patches = []
    for fn in bodies:
        if fn.name.startswith(("UMSX_", "lib"+API+"_")):
            continue
        if fn.name in owned or fn.name.startswith(prefixes):
            text = decorate(fn.body)
            if text != fn.body:
                patches.append((fn.body_start, fn.body_end, text))
    for start, end, text in reversed(patches):
        code = code[:start] + text + code[end:]
    return code


def action_report(source):
    """Count map sites before inserting control factories, adapters or replay code."""
    from collections import Counter

    from .call_graph import functions

    counts = Counter(
        name
        for fn in functions(source)
        if not fn.name.startswith(("UMS", "libA55E0401_", "ums_"))
        for name, _ in fn.calls
        if name in SCRIPT_ACTIONS
    )
    return "".join(
        f"ActionSite\t{count}\t{name}\tSource sites before expansion\n"
        for name, count in sorted(counts.items())
    )


def call_audit(sources, generated):
    """Report source sites separately from residual raw calls after rewriting.

    A call in a helper may be expanded into several state-machine branches.
    Never equate the number of generated sites with successful restoration.
    """
    from .call_graph import functions, suspending
    from .dependencies import library_helpers

    parsed = [(path, fn) for path, code in sources.items() for fn in functions(code)]
    local = {fn.name for _, fn in parsed}
    waits = suspending([fn for _, fn in parsed])
    libraries = library_helpers()
    rows = []
    for path, fn in parsed:
        for name, line in fn.calls:
            if name in local:
                kind = "MapFunction"
            elif name in SCRIPT_ACTIONS:
                kind = "AdapterTarget"
            elif name in libraries:
                kind = "Dependency"
            else:
                kind = "DirectCall"
            if name in waits or (name, line) in fn.waits:
                kind += " / may suspend"
            if name.startswith("DialogControlGetPropertyAs"):
                kind += " / check property availability"
            if name.startswith(("libNtve_gf_SetDialogItem","DialogControlSet")):
                if name not in SCRIPT_ACTIONS:
                    status = "No dedicated property adapter"
                elif "SetPropertyAs" in name:
                    status = "Typed setter intercepted, coverage depends on property ID"
                else:
                    status = "Adapter target, requires a registered live control"
                rows.append(f"PropertySite\t{path}:{line}\t{fn.name} -> {name}\t{status}\n")
            rows.append(f"GalaxyCall\t{path}:{line}\t{fn.name} -> {name}\t{kind}\n")
    for path, code in generated.items():
        masked = clean(code)
        # A full Galaxy parse is unnecessary for files without raw targets.
        if not re.search(r"\b(?:" + "|".join(SCRIPT_ACTIONS) + r")\s*\(", masked):
            continue
        for fn in functions(code):
            if fn.name.startswith(("UMSX_", "libA55E0401_")):
                continue
            for name, line in fn.calls:
                if name in SCRIPT_ACTIONS:
                    rows.append(f"AdapterBypass\t{path}:{line}\t{fn.name} -> {name}\tRaw call remains in generated Galaxy, review manually\n")
    return "".join(rows)
