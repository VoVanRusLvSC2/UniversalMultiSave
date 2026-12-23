"""Retire only complete, unaliased dialog families proven by the Recovery AST."""

from ..presentation import binding_key
from ..templates import galaxy


def retirement(lines, report, private, children, include_names):
    # Includes can take an implicit alias without mentioning the global.
    if include_names.intersection({"DialogDestroy", "DialogDestroyAll", "DialogControlDestroy",
                                   "DialogControlDestroyAll", "DialogLastCreated", "DialogControlLastCreated",
                                   "EventDialogControl", "DialogControlGetDialog"}):
        return set()
    eligible = set()
    for parent, members in private.items():
        if parent in include_names or any(child not in children or child in include_names for child in members):
            continue
        key = binding_key(parent, "Dialog")
        verify, release = [], []
        for child in members:
            identity = binding_key(child, "Control")
            for part, output in (("Check", verify), ("Release", release)):
                output.append(galaxy("DialogChild" + part).strip().replace("@child", child)
                              .replace("@owner", parent).replace("@id", identity))
        lines.append(galaxy("RetireDialog").replace("@key", key).replace("@owner", parent)
                     .replace("@checks", "\n    ".join(verify)).replace("@release", "\n    ".join(release)))
        eligible.add(parent)
        report.append(f"DialogLifetime\tDialog\t{parent}\tPrivate constructor, {len(members)} children, explicit absence")
    return eligible
