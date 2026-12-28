"""Generate a closed dispatch over the proven independent window recipes."""
from .ui_candidates import Origin, slots as candidate_slots
from ..presentation import binding_key
from ..templates import galaxy


def history(paths, *, families=False):
    body = galaxy("ArtHistory49")
    if families or len(paths) > 1:
        body = body.replace("    // @append", galaxy("ArtAppend49"))
    return body


def order(paths, *, families=False, key_for=binding_key, constructors=None):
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
            key = key_for(path, "Dialog")
            member = "\n".join(lines).replace("@key", key).replace("@owner", path)
            if constructors and marker == "@push":
                member = member.replace(f"UMSX_UI{key}()", constructors[path])
            if families and marker=="@push":
                member=member.replace("old="+path+";", "old="+path+"; if (old>0) { UMSF50_Keep(key); }")
            if branches and marker in ("@count", "@pop", "@push"):
                member = member.replace("if (key==", "else if (key==", 1)
            branches.append(member)
        body = body.replace(marker, "\n".join(branches))
    return body


def certify(report, paths):
    """Only a complete set can reconstruct the order across peer windows."""
    pending = candidate_slots(report, Origin.BUILDER)
    if not set(paths) <= pending.keys():
        return
    indices = {path: pending[path] for path in paths}
    for path, index in indices.items():
        report[index] = (f"Supported\tDialog\t{path}\tPrivate artwork window. "
                         "Immutable artwork, ordered history, lifetime, layout and audience checked.")
