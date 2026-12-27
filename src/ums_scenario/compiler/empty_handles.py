"""One explicit bank marker per proven empty cell, including array holes."""

from ..templates import galaxy


def statement(phase, kind, value):
    sentinel = "0" if kind == "TimerWindow" else "null"
    return (galaxy(f"NullHandle{phase}49").strip()
            .replace("@field", value).replace("@empty", sentinel))


def emit(kind, value, loops, key, checks, save):
    if save:
        for i, size in loops:
            checks.append(f"        {i}=0; while ({i}<{size}) {{")
        checks.extend([key, statement("Check", kind, value)])
        for i, _ in reversed(loops):
            checks.append(f"        {i}+=1; }}")
    return statement("Save" if save else "Load", kind, value)
