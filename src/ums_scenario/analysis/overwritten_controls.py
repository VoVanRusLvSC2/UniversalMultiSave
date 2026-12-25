"""Give a discarded stock control its own stable storage in the game copy."""
from hashlib import sha256

from ..frontend.recovery_ast import index


def anchor_edits(tree, sources, path):
    """Keep local anchors reachable after their map-init callback returns.

    Leave the local declaration and sentinel intact. Redirect its single
    constructor result and all proven relative uses to a persistent slot.
    """
    text = sources[path]
    for chain, local, decl, positions in tree["widgets"].get("startupAnchors", ()):
        key = "gv_umsAnchor48_" + sha256((chain[0]+"."+local).encode()).hexdigest()[:16]
        if any(key in src or (other != path and any(name in src for name in chain))
               for other, src in sources.items()):
            continue
        if not (positions and 0 < decl < min(positions) and text[decl-1] == ";"
                and all(text.startswith(local, offset) for offset in positions)):
            raise ValueError(f"Bad startup control span for {local}")
        yield decl, decl, f" int {key};"
        for offset in positions:
            yield offset, offset + len(local), key


def retain_controls(files, main):
    """Split only dead stores proved by Recovery in one local script.

    Keep both constructor calls intact. The original field continues to
    receive the final control. The synthetic field goes through the same
    ownership, lifetime and binding checks as an author field.
    """
    sources = {None: main, **files}
    for path, text in sources.items():
        if text.count("DialogControlLastCreated") < 2 and "DialogControlSetPositionRelative" not in text:
            continue
        tree = index(text)
        if tree["errors"]:
            continue
        edits = list(anchor_edits(tree, sources, path))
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
