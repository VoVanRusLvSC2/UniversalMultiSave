"""Find persistent map-owned Galaxy variables without assuming GUI name prefixes."""

import re
from dataclasses import dataclass, field

from ..parser.lexer import pairs, tokens
from ..source import clean, discover


def declarations(source):
    """Walk top-level declarations. Skip whole bodies, prototypes and initializers."""
    stream = list(tokens(source))
    match = pairs(stream)
    i = 0
    while i < len(stream):
        if stream[i].text == "include" and i + 1 < len(stream):
            i += 2
            continue
        if stream[i].text == ";":
            i += 1
            continue
        start = i
        while i < len(stream) and stream[i].text not in (";", "{"):
            i = match.get(i, i) + 1
        if i >= len(stream):
            return
        if stream[i].text == "{":
            if stream[start].text == "struct" and i == start + 2:
                yield (
                    "struct",
                    stream[start + 1].text,
                    source[stream[i].end : stream[match[i]].start],
                    None,
                )
            i = match[i] + 1
            continue
        end = i
        i += 1
        if stream[start].text == "const":
            if (
                start + 4 < end
                and stream[start + 1].text == "int"
                and stream[start + 3].text == "="
            ):
                yield (
                    "const",
                    stream[start + 2].text,
                    (),
                    [t.text for t in stream[start + 4 : end]],
                )
            continue
        if stream[start].text in ("native", "typedef", "return"):
            continue
        kind = stream[start].text
        j = start + 1
        # References are not plain values. Preserve the declaration in the
        # report rather than silently dropping the whole field.
        if (
            kind in {"funcref", "structref", "arrayref"}
            and j < end
            and stream[j].text == "<"
        ):
            while j < end and stream[j].text != ">":
                j += 1
            j += 1
        dimensions = []
        while j < end and stream[j].text == "[":
            dimensions.append([t.text for t in stream[j + 1 : match[j]]])
            j = match[j] + 1
        if j >= end or stream[j].kind != "name":
            continue
        if j + 1 < end and stream[j + 1].text == "(":
            continue
        while j < end and stream[j].kind == "name":
            yield kind, stream[j].text, dimensions, None
            j += 1
            while j < end and stream[j].text != ",":
                j = match.get(j, j) + 1
            j += 1


def extent(expr, constants):
    """Accept positive literal sizes and checked sums of named integer constants."""
    if len(expr) % 2 == 0:
        return None
    size = 0
    for i in range(0, len(expr), 2):
        atom = expr[i]
        n = int(atom) if atom.isdecimal() and len(atom) < 10 else constants.get(atom)
        if n is None or (i and expr[i - 1] not in ("+", "-")):
            return None
        size += -n if i and expr[i - 1] == "-" else n
    return size if 0 < size <= 2147483647 else None


@dataclass
class ScriptState:
    rows: list = field(default_factory=list)
    hints: dict = field(default_factory=dict)
    roots: set = field(default_factory=set)
    handles: set = field(default_factory=set)
    warnings: list = field(default_factory=list)
    scripts: set = field(default_factory=set)
    aliases: dict = field(default_factory=dict)
    widgets: dict = field(default_factory=dict)
    guarded_widgets: dict = field(default_factory=dict)

    def visit(self, declaration, records, constants, prefix="", loops=(), stack=()):
        """Flatten nested records with the same keys and loops used for GUI values."""
        from .data_classes import resolve_type
        kind, name, dimensions, _ = declaration
        kind, dimensions = resolve_type(kind, dimensions, self.aliases)
        path = prefix + name
        for expr in dimensions:
            size = extent(expr, constants)
            if size is None:
                self.rows.append((path, "DynamicArray", list(loops)))
                return
            index = "i" + str(len(loops))
            path += f"[{index}]"
            loops += ((index, str(size)),)
        if kind in records and kind not in stack:
            for member in records[kind]:
                self.visit(
                    member, records, constants, path + ".", loops, stack + (kind,)
                )
        else:
            self.rows.append((path, kind, list(loops)))


def scan_scripts(root, exported, files, folder=None, dependencies=()):
    """Only bind reachable includes and GUI blocks present in the runnable export."""
    from .data_classes import aliases_for, guard_widgets, resolve_type
    sources = [exported, *files.values()]
    result = ScriptState(aliases=aliases_for(sources))
    if any("DialogDestroy" in s or "DialogControlDestroy" in s for s in sources):
        guard_widgets(exported, files, result)
    items = []
    for path, source in sorted(files.items()):
        items.extend(declarations(source))
    # Local GUI libraries own their balances and progress even if they have no includes.
    prefixes=tuple("lib"+lib.get("Id")+"_" for lib in root.findall("Library")
                   if lib.get("Id") and lib.get("Id")!="A55E0401")
    if prefixes:
        for declaration in declarations(exported):
            kind,name,_,_=declaration
            if not name.startswith(prefixes):
                continue
            if kind in ("struct","const"):
                items.append(declaration)
            elif re.match(r"lib\w+_gv_",name):
                if kind=="bank":
                    result.warnings.append(f"ExternalBank\tbank\t{name}\tHandle only. Never rewind external files")
                else:
                    items.append(declaration)
    if folder is not None:
        from .external_state import external_state
        local = {item[1] for item in items}
        items.extend(d for d in external_state(folder, exported, dependencies, result.warnings)
                     if d[1] not in local)
    nodes = root.findall("Element[@Type='CustomScript']")
    for lib in root.findall("Library"):
        if lib.get("Id")!="A55E0401":
            nodes.extend(lib.findall("Element[@Type='CustomScript']"))
    if nodes:
        exported_vars = {(t, n) for t, n, _, _ in declarations(exported)}
        for node in nodes:
            if node.find("Disabled") is not None:
                continue
            text = node.findtext("ScriptCode") or ""
            try:
                contents = list(declarations(text))
            except ValueError:
                result.warnings.append(
                    "Unsupported\tCustomScript\t"
                    + node.get("Id", "?")
                    + "\tIncomplete declaration block"
                )
                continue
            if (files and re.search(r'(?m)^\s*include\s+"', text)) or contents:
                result.scripts.add(node.get("Id"))
            items.extend(d for d in contents if (d[0], d[1]) in exported_vars and
                         not (d[1].startswith(prefixes) and (d[0] in ("const","struct") or "_gv_" in d[1])))
    constants = {}
    records = {}
    for kind, name, detail, value in items:
        if kind == "const":
            constants[name] = extent(value, constants)
        elif kind == "struct":
            records[name] = list(declarations(detail))
    for decl in items:
        kind, name, _, _ = decl
        if kind in ("struct", "const"):
            continue
        if name in result.roots:
            raise ValueError(f"Ambiguous script global {name}")
        result.roots.add(name)
        resolved, dimensions = resolve_type(kind, decl[2], result.aliases)
        if resolved == "trigger" and not dimensions:
            result.handles.add(name)
        result.visit(decl, records, constants)
    if result.roots:
        # Reuse the GUI handle inference on an analysis-only copy. Code, comments,
        # literals and the actual names in both the editor and export stay intact.
        roots = sorted(result.roots)
        names = {n: f"gv_UMSShadow{j}" for j, n in enumerate(roots)}
        mask = clean("\n".join([exported, *files.values()]))
        marked = re.sub(r"(?<!\.)\b\w+\b", lambda m: names.get(m[0], m[0]), mask)
        for key, hint in discover(marked).items():
            match = re.match(r"gv_UMSShadow(\d+)\b", key)
            if match:
                result.hints[roots[int(match[1])] + key[match.end() :]] = hint
    return result


def after_scripts(root, ids):
    """Find the last owning root item even for scripts inside GUI folders."""
    if not ids:
        return 0
    categories = {n.get("Id"): n for n in root.findall("Element[@Type='Category']")}

    def contains(item, seen):
        uid = item.get("Id")
        if item.get("Type") == "CustomScript":
            return uid in ids
        if item.get("Type") == "Category" and uid in categories and uid not in seen:
            return any(
                contains(child, seen | {uid})
                for child in categories[uid].findall("Item")
            )
        return False

    return max(
        (i + 1 for i, item in enumerate(root.find("Root")) if contains(item, set())),
        default=0,
    )
