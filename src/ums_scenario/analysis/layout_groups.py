"""Materialize temporary layout references only in the generated gameplay copy."""
from hashlib import sha256

from ..parser.lexer import tokens


def group_edits(tree, sources, path, prior):
    text = sources[path]
    for ordinal, group in enumerate(tree["widgets"].get("layoutGroups", ())):
        chain, decl, stop = group["chain"], group["decl"], group["stop"]
        names = set(chain)
        names.update(field.split(".")[0] for _, field, *_ in group["parts"] if field)
        if any(other != path and any(name in content for name in names)
               for other, content in sources.items()):
            continue
        if not (0 < decl < stop <= len(text) and text[decl-1] == text[stop-1] == ";"):
            raise ValueError("Invalid layout group source range")
        prefix = "gv_umsLayout50_" + sha256(f"{chain[0]}#{ordinal}".encode()).hexdigest()[:16]
        if any(prefix in content for content in sources.values()):
            continue
        host = prefix + "_host"
        declarations = [host]
        edits = [(stop, stop, f" {host} = DialogControlLastCreated();")]
        for number, (local, field, start, end, use) in enumerate(group["parts"]):
            if not (decl < start < end < stop <= use and text.startswith(local, use)):
                raise ValueError("Invalid layout group member range")
            segment = text[start:end]
            if [t.text for t in tokens(segment)] != [local, "=", "DialogControlLastCreated", "(", ")", ";"]:
                raise ValueError("Invalid layout group handle")
            if field:
                # The author already publishes the same handle. Only remove
                # the dead local write; preserve inline comments and newlines.
                for token in tokens(segment):
                    edits.append((start+token.start, start+token.end, ""))
            else:
                field = prefix + "_" + str(number)
                declarations.append(field)
                edits.append((start, start+len(local), field))
            edits.append((use, use+len(local), field))
        first = min(p[2] for p in group["parts"])
        last = max(p[4]+len(p[0]) for p in group["parts"])
        if any(first <= pos <= last for pos, _, _ in prior):
            continue
        edits.append((decl, decl, "".join(f" int {name};" for name in declarations)))
        yield from edits
