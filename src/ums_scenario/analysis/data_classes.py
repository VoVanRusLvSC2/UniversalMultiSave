"""Per-project Galaxy declaration inventory and UI ownership proofs."""
from collections import Counter, defaultdict
from functools import lru_cache
import json
from pathlib import Path
import re

from ..frontend.recovery_ast import index
from ..source import TYPES, LIVE, PARTIAL


@lru_cache(maxsize=1)
def native_classes():
    folder = Path(__file__).parents[1] / "catalog"
    catalog = json.loads((folder/"signatures.json").read_text("utf8"))
    sdk = json.loads((folder/"sdk_types.json").read_text("utf8"))
    sources = defaultdict(set)
    for row in catalog.values():
        for key in ("editor97563","sdk"):
            for name in row.get(key) or []:
                sources[name].add(key)
    for library in sdk.values():
        for signature in library.values():
            if isinstance(signature, list):
                for name in signature:
                    if isinstance(name,str):
                        sources[name.partition("[")[0]].add("library")
    sources.pop("void", None)
    return {k: sorted(v) for k,v in sorted(sources.items())}


def class_policy(name):
    if name in PARTIAL or name in LIVE:
        return "Conditional"
    if name in TYPES or name in {"playergroup", "bitmask"}:
        return "ValueCodec"
    if name in ("bank", "generichandle", "funcref", "arrayref", "structref"):
        return "ExternalOrReference"
    return "NoGenericCodec"


def gui_catalog():
    filename = Path(__file__).parents[1] / "catalog/gui_types.json"
    return json.loads(filename.read_text("utf8"))


def initialization_event_warnings(trees):
    """Trace direct calls only. A registered callback does not run in its creator's context."""
    from collections import deque
    definitions = Counter(name for tree in trees.values() for _, _, name in tree["functions"])
    if definitions["InitMap"] != 1:
        return
    edges = defaultdict(set)
    uses = []
    for path, tree in trees.items():
        if tree["errors"]:
            continue
        owners = tree["functions"]
        for start, _, owner, name, argc in tree["calls"]:
            if owner < 0:
                continue
            caller = owners[owner][2]
            if definitions[name] == 1:
                edges[caller].add(name)
            elif not definitions[name] and not argc and name in {
                "EventUnit", "EventPlayer", "EventTimer", "EventDialogControl"
            }:
                uses.append((path, start, caller, name))
    parent = {"InitMap": None}
    todo = deque(parent)
    while todo:
        current = todo.popleft()
        for child in sorted(edges[current]):
            if child not in parent:
                parent[child] = current
                todo.append(child)
    for path, start, caller, name in uses:
        if caller not in parent:
            continue
        chain = [name]
        while caller:
            chain.append(caller)
            caller = parent[caller]
        yield path, start, " -> ".join(reversed(chain))


def data_inventory(sources):
    """Report source types separately from actual generated property bindings."""
    catalog = native_classes()
    counts = defaultdict(Counter)
    notices = [f"EditorClass\t{kind}\t{','.join(values) or 'Unknown'}\tNative representation only"
               for kind,values in gui_catalog().items()]
    trees = {}
    for path, text in sources.items():
        tree = index(text)
        if tree["errors"]:
            notices.append(f"TypeAuditIncomplete\t{path}\tRecovery syntax diagnostics")
            continue
        trees[path] = {key:tree[key] for key in ("functions","calls","errors")}
        state = tree["state"]
        for owner, factory, line, action in tree.get("conditionalLast", ()):
            notices.append(f"ConditionalHandle\t{path}:{line}\t{owner} -> {action}\tDialogCreate on line {factory} may be skipped. DialogLastCreated can be stale or empty.")
        for name, kind, dims, line in state["globals"]:
            counts[kind]["global"] += 1
        for record, members in state["records"]:
            counts[record]["struct"] += 1
            for name, kind, dims, line in members:
                counts[kind]["member"] += 1
        for alias, kind, dims, line in state["aliases"]:
            counts[alias]["alias"] += 1
            notices.append(f"TypeAlias\t{alias}\t{kind}\t{path}:{line}")
        for kind,n in state["locals"].items():
            counts[kind]["local"] += n
    for path, start, chain in initialization_event_warnings(trees):
        line = sources[path].count("\n", 0, start) + 1
        notices.append(f"EventContextRisk\t{path}:{line}\t{chain}\tMap initialization may have no triggering event. Check the original script before relying on this value.")
    for kind in sorted(set(catalog) | set(counts)):
        c = counts[kind]
        policy = "Aggregate" if c["struct"] else "Alias" if c["alias"] else class_policy(kind)
        notices.append(f"DataClass\t{kind}\t{policy}\tglobal={c['global']} member={c['member']} localOrParameter={c['local']} sources={','.join(catalog.get(kind,['project']))}")
    return "".join(line+"\n" for line in notices)


def aliases_for(sources):
    aliases = {}
    for source in sources:
        if "typedef" not in source:
            continue
        tree = index(source)
        if tree["errors"]:
            continue
        for name, kind, dims, line in tree["state"]["aliases"]:
            value = (kind, dims)
            if aliases.setdefault(name, value) != value:
                raise ValueError(f"Ambiguous type alias {name}")
    return aliases


def resolve_type(kind, dimensions, aliases):
    from ..parser.lexer import tokens
    seen = set()
    while kind in aliases:
        if kind in seen:
            raise ValueError(f"Recursive Galaxy alias {kind}")
        seen.add(kind)
        kind, dims = aliases[kind]
        dimensions = list(dimensions) + [[t.text for t in tokens(d)] for d in dims]
    return kind, dimensions


def durable_widgets(sources, guards=None):
    """Allow only non-escaping paths with a single creation site and living parent.

    Array elements share one lifetime proof. An escape of the containing record
    invalidates its descendants, including all indexed variants.
    """
    factories = defaultdict(list)
    unsafe = set()
    for file_id,source in enumerate(sources):
        tree = index(source)
        if tree["errors"]:
            return {}
        facts = tree.get("widgets")
        if not facts:
            continue
        if facts["all"]:
            return {}
        if facts["late"]:
            if guards is None or file_id == 0:
                return {}
            guards[file_id] = facts["late"]
        unsafe.update(facts["destroyed"])
        unsafe.update(facts["escaped"])
        for path, kind, parent in facts["made"]:
            factories[path].append((kind,parent))
    def safe(path):
        return ("?" not in path and len(factories[path]) == 1 and
                not any(path[:m.start()] in unsafe for m in re.finditer(r"\.|\[|$", path)))
    dialogs = {path:"Dialog" for path, items in factories.items()
               if safe(path) and items[0][0]=="Dialog"}
    controls = {path:"Control" for path, items in factories.items()
                if safe(path) and items[0][0]=="Control" and items[0][1] in dialogs}
    if guards:
        # A late destruction can target the current value of any dialog.
        # Only scalar parents can be checked unambiguously at read time.
        return {**{k:k for k in dialogs if "[]" not in k},
                **{k:factories[k][0][1] for k in controls if "[]" not in factories[k][0][1]}}
    return {**dialogs, **controls}


def guard_widgets(exported, files, state):
    from ..templates import galaxy
    guards = {}
    paths = list(files)
    widgets = durable_widgets([exported, *files.values()], guards)
    if not guards:
        state.widgets = widgets
        return
    if not widgets:
        return
    # Add a tombstone only at a complete statement in an owned local script.
    # Neither a condition nor the user-supplied argument is executed twice.
    marker = galaxy("DialogTombstone").strip()
    for i, offsets in guards.items():
        key = paths[i-1]
        source = files[key]
        for pos in sorted(offsets, reverse=True):
            if not source.startswith("DialogDestroy", pos):
                raise ValueError("Unexpected dialog lifetime AST span")
            source = source[:pos] + marker + " " + source[pos:]
        files[key] = source
    state.guarded_widgets = widgets
