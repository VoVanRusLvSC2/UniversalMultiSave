"""Check the editor's visible category paths, not just Galaxy declarations."""


def visible_functions(root):
    """Return local function IDs reachable from the library's trigger tree."""
    definitions = {(e.get("Type"), e.get("Id")): e for e in root.findall("Element")}
    paths = {}
    pending = [(root.find("Root"), ())]
    while pending:
        parent, path = pending.pop()
        for item in parent.findall("Item"):
            kind, ident = item.get("Type"), item.get("Id")
            if kind not in {"Category", "FunctionDef"}:
                continue
            node = definitions[kind, ident]
            if node.find("FlagHidden") is not None:
                continue
            if kind == "Category":
                if ident in path:
                    raise ValueError(f"Cyclic editor category {ident}")
                pending.append((node, path + (ident,)))
            elif ident in paths:
                raise ValueError(f"Duplicate editor function {ident}")
            else:
                paths[ident] = path
    return paths


def verify_exports(library, export, names):
    """Compare visible UMS actions and values across the mod and standalone tree."""
    paths, exported = visible_functions(library), visible_functions(export)
    original = {(e.get("Type"), e.get("Id")): e for e in library.findall("Element")}
    standalone = {e.get("Id"): e for e in export.findall("Element[@Type='FunctionDef']")}
    count = 0
    for (kind, ident), name in names.items():
        if kind != "FunctionDef" or not name.startswith(("UMS_", "load_UMS")):
            continue
        node = standalone.get(ident)
        if node is None or node.findtext("Name") != name:
            raise ValueError(f"Missing or renamed trigger definition {name}")
        if ident not in paths or paths[ident] != exported.get(ident):
            raise ValueError(f"Missing or moved trigger action {name}")
        source = original["FunctionDef", ident]
        if source.findtext("Identifier") != node.findtext("Identifier"):
            raise ValueError(f"Changed trigger identifier {name}")
        if [p.get("Id") for p in source.findall("Parameter")] != [p.get("Id") for p in node.findall("Parameter")]:
            raise ValueError(f"Changed parameter order in {name}")
        count += 1
    return count
