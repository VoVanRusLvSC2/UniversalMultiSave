"""Generate one independent Expanded trigger per inferred library action, without running game code."""

import argparse
import csv
import json
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path

from ums_scenario.analysis.call_graph import functions
from ums_scenario.analysis.dependencies import (
    dependency_scope,
    library_cinema,
    library_helpers,
)
from ums_scenario.source import arguments
from ums_scenario.parser.lexer import pairs, tokens
from ums_scenario.waits import expand_waits


def child_calls(code):
    """Distinguish a generated join from proof of a managed target in a map."""
    stream = list(tokens(code))
    ends = pairs(stream)
    for i, t in enumerate(stream[:-1]):
        if t.text != "UMSW_Call" or stream[i + 1].text != "(":
            continue
        args = arguments(code[stream[i + 1].end:stream[ends[i + 1]].start])
        if len(args) != 4 or args[0] != "uwSlot":
            continue
        target, flag = args[1].strip(), args[3].strip()
        if target.startswith("uwMap[") and target[6:-1].isdigit():
            kind = "Generated entry"
        elif target.isidentifier():
            kind = "Resolve trigger in map"
        else:
            kind = "Resolve expression at runtime"
        # Do not export arbitrary source expressions from private dependencies.
        yield kind, target if target.isidentifier() else "", flag if flag in ("true", "false") else "computed"


def probe(symbol, signature, scripts, children):
    """Use symbolic arguments, except for adapters that require a fixed invocation form."""
    root = ET.fromstring(
        '<T><Root><Item Type="Trigger" Id="T"/></Root><Element Type="Trigger" Id="T"/></T>'
    )
    actual = ", ".join(f"probe{i}" for i, _ in enumerate(arguments(signature)))
    if symbol == "libNtve_gf_WaitForTimer":
        actual = "attack, 17.0, false"
    code = f"""timer attack=TimerCreate();
trigger gt_Test;
bool gt_Test_Func (bool testConds, bool runActions) {{
    // Actions
    if (!runActions) {{ return true; }}
    {symbol}({actual});
    AfterProbe();
    return true;
}}
"""
    _, workers, report = expand_waits(root, code, library_cinema(code))
    if "Blocked\t" in report or "AfterProbe();" not in workers:
        return "Review", 0, report.strip().replace("\n", " | ")
    if scripts:
        (scripts / (symbol + ".galaxy")).write_text(workers, encoding="utf-8")
    names = {fn.name for fn in functions(workers)}
    if "UMSW_Run1" not in names or "UMSW_Validate" not in names:
        raise ValueError(f"Incomplete worker for {symbol}")
    joins = workers.count("UMSW_Call(uwSlot,")
    if joins:
        targets = list(child_calls(workers))
        if joins != len(targets):
            raise ValueError(f"Unaccounted child calls in {symbol}")
        for site, details in enumerate(targets, 1):
            children.append((symbol, site, *details))
    total = workers.count("uwSlot=UMSW_Park(")
    assert total > 0 and workers.count("AfterProbe();") == 1
    flags = []
    if joins:
        flags.append("Managed child required")
    if "RecursiveEntry\t" in report:
        flags.append("Recursive entry")
    if "EstimatedAudio\t" in report:
        flags.append("Estimated audio")
    if "FilmContinuation\t" in report:
        flags.append("Tracked film required")
    if "LoadBarrier\t" in report:
        flags.append("Resource barrier")
    if "TimerCondition\t" in report:
        flags.append("Fixed timer threshold")
    return "Conditional" if flags else "Timed", total, ", ".join(flags)


@dependency_scope
def check(folder, baseline, dependencies, scripts=None):
    """Keep the original action population separate from newly resolved actions."""
    previous = set(json.loads(baseline.read_text("utf-8-sig"))["action_library_wait"])
    current = set(
        json.loads((folder / "audit.json").read_text("utf-8-sig"))[
            "action_library_wait"
        ]
    )
    if scripts:
        scripts.mkdir(exist_ok=True, parents=True)
    counts = Counter()
    children = []
    with (folder / "Continuations.csv").open(
        "w", encoding="utf-8-sig", newline=""
    ) as file:
        writer = csv.writer(file, delimiter=";")
        writer.writerow(["Symbol", "Group", "Generation only", "Sites", "Requirements"])
        for name in sorted(current | previous):
            group = "Baseline" if name in previous else "Added"
            if name in library_helpers():
                status, count, details = probe(
                    name, library_helpers()[name][1], scripts, children
                )
            else:
                status, count, details = "Review", 0, "No unambiguous source"
            writer.writerow([name, group, status, count, details])
            counts[group, status] += 1
    with (folder / "Children.csv").open("w", encoding="utf-8-sig", newline="") as file:
        writer = csv.writer(file, delimiter=";")
        writer.writerow(["Symbol", "Site", "Binding required", "Identifier", "Blocking"])
        writer.writerows(children)
    print(counts)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("audit", type=Path)
    cli.add_argument("baseline", type=Path)
    cli.add_argument("dependencies", nargs="+", type=Path)
    cli.add_argument("--scripts", type=Path, help="Local directory for syntax checks")
    args = cli.parse_args()
    check(args.audit, args.baseline, args.dependencies, args.scripts)
