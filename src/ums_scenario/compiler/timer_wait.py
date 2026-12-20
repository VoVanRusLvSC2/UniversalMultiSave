"""Lower simple NativeLib timer thresholds while preserving single evaluation."""

import re

from ..source import clean

WAIT = re.compile(
    r"(?m)^[ \t]*libNtve_gf_WaitForTimer\s*\(\s*(\w+)\s*,\s*"
    r"(\d+(?:\.\d+)?)\s*,\s*(true|false)\s*\)\s*;"
)


def lower_timer_waits(body, source):
    """Only a persistent, never reassigned timer may be reread on each poll."""
    if "libNtve_gf_WaitForTimer" not in body:
        return body, 0
    code = clean(source)
    count = 0
    for hit in reversed(list(WAIT.finditer(clean(body)))):
        timer, limit, elapsed = hit.groups()
        if not re.search(
            r"(?m)^timer\s+" + timer + r"\s*(?:;|=\s*TimerCreate\(\)\s*;)", code
        ):
            continue
        if re.search(r"\btimer\s+" + timer + r"\b", clean(body)):
            continue
        writes = re.findall(r"\b" + timer + r"\s*=(?!=)", code)
        if len(writes) != 1 or (
            writes and not re.search(r"\b" + timer + r"\s*=\s*TimerCreate\(\)", code)
        ):
            continue
        test = (
            f"TimerGetElapsed({timer}) < {limit}"
            if elapsed == "true"
            else f"TimerGetRemaining({timer}) > {limit}"
        )
        body = (
            body[: hit.start()]
            + f"    while ({test}) {{\n        Wait(0.05, c_timeGame);\n    }}"
            + body[hit.end() :]
        )
        count += 1
    return body, count
