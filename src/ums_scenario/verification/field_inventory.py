"""Shared release and compiler check for conflicting per-field verdicts."""
from collections import Counter

STATES = frozenset({"Supported", "Partial", "Blocked", "Unsupported", "Unstable"})


def field_counts(rows):
    counts = Counter()
    seen = {}
    for number, line in enumerate(rows, 1):
        state, _, rest = line.partition("\t")
        if state not in STATES:
            continue
        kind, _, rest = rest.partition("\t")
        path = rest.partition("\t")[0]
        if not kind or not path:
            raise ValueError(f"Missing field identity on report line {number}")
        prior = seen.get((kind, path))
        if prior:
            raise ValueError(f"Duplicate verdict for {kind} {path} on lines {prior} and {number}")
        seen[kind, path] = number
        counts[state] += 1
    return counts
