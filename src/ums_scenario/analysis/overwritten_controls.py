"""Give a discarded stock control its own stable storage in the game copy."""
from collections import Counter
from hashlib import sha256

from ..frontend.recovery_ast import index


def anchor_edits(tree, sources, path):
    """Keep local anchors reachable after their map-init callback returns.

    Leave the local declaration and sentinel intact. Redirect its single
    constructor result and all proven relative uses to a persistent slot.
    """
    text = sources[path]
    captions = tree["widgets"].get("startupCaptions", ())
    # Separate callbacks can construct the same parent. A single slot would
    # then silently discard one of its children.
    backgrounds = Counter(s["parent"] for s in captions if "reset" in s)
    for site in captions:
        if "reset" in site and backgrounds[site["parent"]] != 1:
            continue
        chain, decl, stop = site["chain"], site["decl"], site["stop"]
        identity = f'{chain[0]}#{site["ordinal"]}'
        prefix = "gv_umsOverlay49_" if site.get("image") else "gv_umsCaption48_"
        key = prefix + sha256(identity.encode()).hexdigest()[:16]
        dependencies = (*chain, *site.get("dependencies", ()))
        if any(key in src or (other != path and any(name in src for name in dependencies))
               for other, src in sources.items()):
            continue
        if not (0 < decl < stop <= len(text) and text[decl-1] == text[stop-1] == ";"):
            raise ValueError(f"Bad startup caption span for {identity}")
        yield decl, decl, f" int {key};"
        if "reset" in site:
            reset = site["reset"]
            if not (decl < reset <= len(text) and text[reset-1] == ";"):
                raise ValueError(f"Bad startup background reset for {identity}")
            yield reset, reset, f" {key} = c_invalidDialogControlId;"
        yield stop, stop, f" {key} = DialogControlLastCreated();"
    ordinals = {}
    for chain, local, decl, positions, *loop in tree["widgets"].get("startupAnchors", ()):
        if loop:
            # Number repeated uses of a scratch variable by source order,
            # independent of comments and whitespace.
            identity = (chain[0], local)
            ordinals[identity] = ordinals.get(identity, 0) + 1
            local += "#" + str(ordinals[identity])
        key = "gv_umsAnchor48_" + sha256((chain[0]+"."+local).encode()).hexdigest()[:16]
        if any(key in src or (other != path and any(name in src for name in chain))
               for other, src in sources.items()):
            continue
        if loop:
            stop, size, cursor = loop[0]
            if not (0 < decl < stop <= len(text) and text[decl-1] == text[stop-1] == ";"
                    and 1 <= size <= 256 and cursor in ("IntLoopCurrent", "IntLoopCurrentDeprecated")):
                raise ValueError(f"Bad startup control loop for {local}")
            yield decl, decl, f" int[{size}] {key};"
            yield stop, stop, f" {key}[{cursor}()] = DialogControlLastCreated();"
            continue
        if not (positions and 0 < decl < min(positions) and text[decl-1] == ";"
                and all(text.startswith(local, offset) for offset in positions)):
            raise ValueError(f"Bad startup control span for {local}")
        yield decl, decl, f" int {key};"
        for offset in positions:
            yield offset, offset + len(local), key


def split_anchors(tree, sources, path):
    """Preserve initialization and all uses when moving a fixed array cell."""
    text = sources[path]
    for name, index_value, decl, spans, clears in tree["widgets"].get("literalCells", ()):
        cell = f"{name}[{index_value}]"
        key = "gv_umsCell49_" + sha256(cell.encode()).hexdigest()[:16]
        if any(key in src or (other != path and name in src) for other, src in sources.items()):
            continue
        if not spans or text[decl-1] != ";" or any(text[a:b] != cell or a < decl for a,b in spans):
            continue
        if any(text[end-1] != ";" for end, _ in clears):
            continue
        yield decl, decl, f" int {key};"
        for a,b in spans:
            yield a,b,key
        for end,cursor in clears:
            yield end,end,f" if ({cursor}=={index_value}) {{ {key}=c_invalidDialogControlId; }}"


def loop_columns(tree, sources, path, edits):
    """Keep write-only player-loop columns in their original creation order."""
    text = sources[path]
    for field, width, decl, positions, clears in tree["widgets"].get("loopPublications", ()):
        prefix = "gv_umsColumn50_" + sha256(field.encode()).hexdigest()[:16] + "_"
        if any(prefix in src or (other != path and field in src) for other, src in sources.items()):
            continue
        if not (positions and 1 <= width <= 256 and 0 <= decl < min(positions)
                and text.startswith("int", decl) and positions == sorted(set(positions))
                and all(text.startswith(field, pos) for pos in positions)
                and all(0 < end <= len(text) and text[end-1] == ";" for end, _ in clears)):
            raise ValueError(f"Bad player-loop control spans for {field}")
        if any(a <= pos <= b for pos in positions for a, b, _ in edits):
            continue
        names = [prefix + str(i) for i in range(len(positions))]
        yield decl, decl, "".join(f"int[{width}] {name}; " for name in names)
        for pos, name in zip(positions, names):
            yield pos, pos + len(field), name
        for end, axis in clears:
            yield end, end, "".join(f" {name}[{axis}]=c_invalidDialogControlId;" for name in names)


def retain_controls(files, main):
    """Retain overwritten controls and private anchored cells in the game copy.

    Keep both constructor calls intact. The original field continues to
    receive the final control. The synthetic field goes through the same
    ownership, lifetime and binding checks as an author field.
    """
    sources = {None: main, **files}
    for path, text in sources.items():
        if (text.count("DialogControlLastCreated") < 2 and "DialogControlSetPositionRelative" not in text
                and not ("DialogControlSetVisible" in text and "libNtve_gf_CreateDialogItem" in text)
                and not ("DialogControlCreate" in text and "DialogSetImageVisible" in text and "Wait" in text)):
            continue
        tree = index(text)
        if tree["errors"]:
            continue
        edits = list(anchor_edits(tree, sources, path))
        edits.extend(split_anchors(tree, sources, path))
        from .layout_groups import group_edits
        edits.extend(list(group_edits(tree, sources, path, edits)))
        edits.extend(list(loop_columns(tree, sources, path, edits)))
        for field, decl, offset in tree.get("widgets", {}).get("overwrittenClaims", ()):
            key = "gv_umsRetained48_" + sha256(field.encode()).hexdigest()[:16]
            if any(key in src or (other != path and field in src) for other, src in sources.items()):
                continue
            if not (0 < decl < offset and text[decl-1] == ";" and text.startswith(field, offset)):
                raise ValueError(f"Bad overwritten control span for {field}")
            edits.append((decl, decl, f" int {key};"))
            edits.append((offset, offset + len(field), key))
        for start, end, value in sorted(edits, reverse=True):
            text = text[:start] + value + text[end:]
        if path is None:
            main = text
        elif edits:
            files[path] = text
    return main
