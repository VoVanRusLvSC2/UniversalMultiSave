"""Apply the Rust compiler's XML changes to retained ElementTree objects."""
import xml.etree.ElementTree as ET


def snapshot(root):
    return ET.tostring(root, encoding="unicode")


def apply(root, patches):
    # Resolve all old addresses and parse every addition before mutating the
    # document. Rust uses element indices (comments are not elements).
    cache = {}

    def children(node):
        if node not in cache:
            cache[node] = [child for child in node if isinstance(child.tag, str)]
        return cache[node]

    edits = []
    for path, remove, before, fragment in patches:
        target = root
        for index in path:
            target = children(target)[index]
        drop = [children(target)[i] for i in remove]
        anchor = children(target)[before] if before is not None else None
        added = list(ET.fromstring("<Edits>" + fragment + "</Edits>"))
        edits.append((target, drop, anchor, added))

    for target, drop, anchor, added in edits:
        for node in drop:
            target.remove(node)
        if anchor is None:
            target.extend(added)
        else:
            pos = list(target).index(anchor)
            target[pos:pos] = added
