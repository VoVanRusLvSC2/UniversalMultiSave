"""Track map-owned visual state and protect trigger entry points."""

from .keys import binding_key
from .native import core
from functools import lru_cache
from .frontend.recovery_ast import _vm
import re
import xml.etree.ElementTree as ET

from .rewind import rewrite_placed_xml
from .source import block, clean, gui_order, trigger_nodes


@lru_cache(maxsize=1)
def _replay_checker():
    return _vm().get("umsReplayOperand")


@lru_cache(maxsize=4096)
def _closed_operands(body):
    return _replay_checker()(body)


def presentation_token(fn, args):
    """Classify visual properties using the active Recovery expression checker."""
    return core.presentation_token(fn, args, _closed_operands)


placed_actions = core.placed_actions


def observe_actions(body, recipes, counts, actors, vision=False, doodads=()):
    """Decorate only top-level statements. Keep argument expressions single-evaluation."""
    body = placed_actions(body)
    # Keep continuation recipes on the original journal functions. Replace
    # only Recovery callee tokens, including in multiline GUI fragments.
    from .analysis.actions import observer_sites
    journal = {
        "DialogControlAddItem":"UMSX_AddItem",
        "DialogControlRemoveItem":"UMSX_RemoveItem",
        "DialogControlRemoveAllItems":"UMSX_RemoveAllItems",
        "DialogControlFadeTransparency":"UMSX_Fade",
        "TimerStart":"UMSX_Start",
        "TimerRestart":"UMSX_Restart",
    }
    parts=[]
    last=0
    for start,end,name in observer_sites(body,targets=journal):
        parts.extend((body[last:start],journal[name]))
        counts[name]=counts.get(name,0)+1
        last=end
    if parts:
        body="".join(parts)+body[last:]
    from .frontend.recovery_ast import action_statements
    ids = [n for n in doodads if type(n) is int and 0 < n <= 2147483647]
    transformed, commands, handles, observations = core.observe_actions(
        body, action_statements(body), bool(vision), ids, _closed_operands
    )
    recipes.update(commands)
    actors.update(handles)
    for name in observations:
        counts[name] = counts.get(name, 0) + 1
    return observed_calls(transformed)


def _patch_source(code, edits):
    """Apply non-overlapping edits once in original Unicode coordinates."""
    parts = []
    cursor = 0
    for start, end, patch in sorted(edits):
        if not cursor <= start <= end <= len(code):
            raise ValueError("Invalid editor action span")
        parts.extend((code[cursor:start], patch))
        cursor = end
    return "".join(parts) + code[cursor:]


def gate_events(root, code, library=""):
    """Match every XML action before editing either the source or its GUI."""
    check, groups = core.presentation_entries(code)
    scopes = [(root, library)]
    if not library:
        scopes.extend(
            (lib, lib.get("Id")) for lib in root.findall("Library")
            if lib.get("Id") not in (None, "", "A55E0401") and lib.find("Root") is not None
        )
    pending = []
    for tree, ident in scopes:
        names, entries = groups.get(ident, ([], []))
        if ident and len(names) != len(gui_order(tree)):
            raise ValueError(f"Unmatched GUI trigger declaration order in library {ident}")
        nodes = trigger_nodes(names, tree, f"lib{ident}_" if ident else "")
        used = {e.get("Id") for e in tree.findall("Element")}
        for name, ordinal, _, _, (offset, _), _, pause, _ in entries:
            node = nodes.get(name)
            if not pause or node is None or node.find("Action") is None:
                continue
            uid = f"{0xAB250000 + ordinal:08X}"
            if uid in used:
                raise ValueError("Pause action ID collision")
            used.add(uid)
            pending.append((offset, tree, node, uid, ident))
    edits = [(offset, offset, "\n    " + check) for offset, *_ in pending]
    code = _patch_source(code, edits)
    for _, tree, node, uid, ident in pending:
        owner = {"Library": ident} if ident else {}
        ref = ET.Element("Action", Type="FunctionCall", Id=uid, **owner)
        node.insert(list(node).index(node.find("Action")), ref)
        action = ET.SubElement(tree, "Element", Type="FunctionCall", Id=uid)
        ET.SubElement(action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        ET.SubElement(action, "ScriptCode").text = block(check)
    return code, len(pending)


def bind_caption_leaves(root, node, actions, after):
    """Patch individual GUI leaves so native campaign references survive export."""
    if "lib" not in actions or len(actions.splitlines()) != len(after.splitlines()):
        return False
    kinds = {
        "TransmissionSendForPlayerSelect": ("00B542C6", "UMSX_TransmissionSendForPlayerSelect"),
        "UnitGroupIssueOrder": ("00000108", "UMSX_GroupOrderAtUnit"),
        "TriggerStop": ("698FE891", "UMSX_TriggerStop"),
        "TriggerDestroy": ("F97DA2B8", "UMSX_TriggerDestroy"),
    }
    pending = {}
    for before, changed in zip(actions.splitlines(), after.splitlines()):
        if before == changed:
            continue
        match = re.fullmatch(r"    (\w+)\(.*\);", before)
        if not match or match[1] not in kinds:
            return False
        key, wrapper = kinds[match[1]]
        if not changed.startswith("    " + wrapper + "(") or not changed.endswith(");"):
            return False
        pending.setdefault(key, []).append(changed.strip())
    if not pending:
        return False
    calls, lines = [], []
    for key, edits in pending.items():
        targets = []
        for ref in node.findall("Action[@Type='FunctionCall']"):
            uid = ref.get("Id")
            call = root.find(f"Element[@Type='FunctionCall'][@Id='{uid}']")
            if call is None or call.find(f"FunctionDef[@Library='Ntve'][@Id='{key}']") is None:
                continue
            if len(root.findall(f"Element/Action[@Id='{uid}']")) != 1:
                return False
            targets.append(call)
        if len(targets) != len(edits):
            return False
        if key == "00B542C6":
            for call, line in zip(targets, edits):
                ids = set(re.findall(r'StringExternal\("Param/Value/(\w+)"\)', line))
                if not ids or not ids.issubset({p.get("Id") for p in call.findall("Parameter")}):
                    return False
        calls.extend(targets)
        lines.extend(edits)
    for call, line in zip(calls, lines):
        for child in list(call):
            call.remove(child)
        ET.SubElement(call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        ET.SubElement(call, "ScriptCode").text = block(line)
    return True


def visual_bindings(root, code, runtime, cinema, vision=False, doodads=()):
    """Preserve GUI event definitions and conditions. Touch only selected actions in the copy."""
    recipes = {}
    actors = {}
    counts = {}
    report = []
    runtime = observe_actions(runtime, recipes, counts, actors, vision, doodads)
    _, groups = core.presentation_entries(code)
    names, entries = groups.get("", ([], []))
    nodes = trigger_nodes(names, root)
    patches = []
    extra = []
    used = {e.get("Id") for e in root.findall("Element")}
    for name, index, locals_span, marker, (start, end), bookmarks, _, visual in entries:
        if name not in nodes or not visual:
            continue
        actions = code[start:end]
        prefix = code[slice(*locals_span)]
        after = observe_actions(actions, recipes, counts, actors, vision, doodads)
        if bookmarks and cinema:
            after = (
                "\n    if (!UMS_FilmEvent("
                + str(index)
                + ",EventCutsceneId(),EventCutsceneBookmark(),EventPlayer())) { return true; }\n"
                + after
            )
            report.append(f"BookmarkGuard\t{bookmarks}\t{name}")
        if after == actions:
            continue
        uid = f"{0xAB230000 + index:08X}"
        if uid in used:
            raise ValueError("Observation action ID collision")
        worker = "UMSX_Action" + str(index)
        node = nodes[name]
        # Campaign includes come from GUI references. Preserve those nodes when
        # only their unit arguments or top-level transmissions need a binding.
        original = actions
        if re.search(r"\blib\w+_gf_", clean(actions)):
            actions = placed_actions(actions)
            if actions != original:
                rewrite_placed_xml(root, node.findall("Action"))
        if after == actions or bind_caption_leaves(root, node, actions, after):
            patches.append((start, end, after))
            continue
        # The editor discovers external library includes through native GUI actions.
        # Keep a straight-line block intact when we only need to record its visual writes.
        # Never move observations past a branch, a suspended action or an early return.
        observed = re.findall(r'(?m)^    UMSX_Observe\("[0-9a-f]{16}","[0-9a-f]{16}"\);\n', after)
        plain = re.sub(r'(?m)^    UMSX_Observe\("[0-9a-f]{16}","[0-9a-f]{16}"\);\n', "", after)
        tail = re.search(r"(?m)^    return true;\s*\Z", actions)
        # Preserve native dependency discovery when a straight-line block also
        # contains catalog writes. Replace only matching, unshared action nodes.
        if observed and plain != actions and tail and plain == observed_calls(actions):
            raw = [line.strip() for line in actions[: tail.start()].splitlines() if line.strip()]
            gui = node.findall("Action")
            if len(raw) == len(gui) and all(re.fullmatch(r"\w+\(.*\);", line) for line in raw):
                edits = [
                    (item.get("Id"), observed_calls(line))
                    for item, line in zip(gui, raw)
                    if observed_calls(line) != line
                ]
                if all(
                    len(root.findall(f"Element/Action[@Id='{idx}']")) == 1
                    and root.find(
                        f"Element[@Type='FunctionCall'][@Id='{idx}']/FunctionDef[@Library='Ntve']"
                    )
                    is not None
                    for idx, _ in edits
                ):
                    for idx, line in edits:
                        action = root.find(f"Element[@Type='FunctionCall'][@Id='{idx}']")
                        for child in list(action):
                            action.remove(child)
                        ET.SubElement(
                            action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123"
                        )
                        ET.SubElement(action, "ScriptCode").text = block(line)
                    plain = actions
        if (
            observed
            and plain == actions
            and tail
            and not re.search(
                r"[{}]|\b(?:return|if|else|while|for|switch|break|continue|Wait\w*|TriggerExecute)\b",
                clean(actions[: tail.start()]),
            )
        ):
            record = "".join(observed)
            ET.SubElement(node, "Action", Type="FunctionCall", Id=uid)
            call = ET.SubElement(root, "Element", Type="FunctionCall", Id=uid)
            ET.SubElement(call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
            ET.SubElement(call, "ScriptCode").text = block(record.strip())
            merged = actions[: tail.start()] + record + actions[tail.start() :]
            patches.append((start, end, merged))
            continue
        for act in node.findall("Action"):
            node.remove(act)
        ET.SubElement(node, "Action", Type="FunctionCall", Id=uid)
        call = ET.SubElement(root, "Element", Type="FunctionCall", Id=uid)
        ET.SubElement(call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        ET.SubElement(call, "ScriptCode").text = block(worker + "();")
        extra.append(
            "// Observe reversible presentation changes in this map handler.\nbool "
            + worker
            + "() {"
            + prefix
            + after
            + "}"
        )
        patches.append(
            (
                marker,
                end,
                "// Actions\n    if (!runActions) { return true; }\n    "
                + worker
                + "();\n    return true;\n",
            )
        )
    code = _patch_source(code, patches)
    for name, count in sorted(counts.items()):
        report.append(f"Observed\t{count}\t{name}")
    repaint = core.repaint_actions(list(actors), list(recipes.items()))
    return code, runtime + "\n" + "\n".join(extra), repaint, "\n".join(report) + "\n"


# Only rename the callee token. Arguments, comments and string offsets are preserved.
from .analysis.actions import SCRIPT_ACTIONS

OBSERVERS = frozenset(SCRIPT_ACTIONS)


unit_animations = core.unit_animations
index_table_names = core.index_table_names


def observed_adapter(source):
    """Keep the generated inherited-alpha reset out of the map fade journal."""
    from .templates import galaxy

    reset = galaxy("TransparentLayout49").strip()
    if "void UMSF49_RestoreTransparent(" not in source:
        return observed_calls(source)
    if source.count(reset) != 1:
        raise ValueError("Missing or ambiguous transparent layout restore helper")
    before, after = source.split(reset)
    return observed_calls(before) + reset + observed_calls(after)


def observed_calls(source):
    """Use typed call arguments before routing the remaining Recovery observers."""
    from .analysis.actions import route_observers
    return route_observers(core.presentation_actions(source))
