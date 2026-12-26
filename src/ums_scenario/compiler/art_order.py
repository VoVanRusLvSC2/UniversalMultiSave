"""Generate a closed dispatch over the proven independent window recipes."""
from ..presentation import binding_key
from ..templates import galaxy


def history(paths):
    body = galaxy("ArtHistory49")
    if len(paths) > 1:
        body = body.replace("    // @append", galaxy("ArtAppend49"))
    return body


def order(paths):
    sections = {}
    for line in galaxy("ArtOrderMember49").splitlines():
        if line.startswith("@"):
            section = sections.setdefault(line, [])
        else:
            section.append(line)
    body = galaxy("ArtOrder49")
    for marker, lines in sections.items():
        branches = []
        for path in sorted(paths):
            member = "\n".join(lines).replace("@key", binding_key(path, "Dialog")).replace("@owner", path)
            if branches and marker in ("@count", "@pop", "@push"):
                member = member.replace("if (key==", "else if (key==", 1)
            branches.append(member)
        body = body.replace(marker, "\n".join(branches))
    return body
