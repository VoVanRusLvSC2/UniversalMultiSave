"""Compare generated TSV bindings against the AST inventory from --analyze --audit-all."""
from argparse import ArgumentParser
from collections import Counter, defaultdict
from pathlib import Path
import json
import re


BINDINGS = {"Supported", "Partial", "Unsupported", "ExternalSkipped", "ExternalBank", "Unstable"}
RISKS = {"Blocked", "Unsupported", "ExternalSkipped", "GuardedWait", "Unstable",
         "NativeWait", "RegionFrame", "TypeAuditIncomplete", "CustomRisk"}


def summarize(rows, trees=None):
    properties = defaultdict(Counter)
    roots = set()
    gaps = []
    risks = []
    failures = []
    tables = Counter()
    classes = {}
    counts = Counter()
    for row in rows:
        if len(row) < 3:
            continue
        category, kind, value = row[:3]
        counts[category] += 1
        if category in BINDINGS:
            properties[kind][category] += 1
            roots.add(re.split(r"[\[.]",value)[0])
        if category == "DataClass":
            classes[kind] = {"policy": value, "declarations":row[3]}
        if category == "GalaxyCall":
            call = value.split(" -> ")[-1]
            if call.startswith(("DataTableSet","DataTableInstanceSet")):
                tables[call] += 1
        if category in RISKS:
            risks.append(row)
    for path, tree in (trees or {}).items():
        if tree.get("errors") or "state" not in tree:
            failures.append(path)
            continue
        for name, kind, dims, line in tree["state"]["globals"]:
            if name in roots:
                continue
            # A different subsystem may own a declaration, e.g. a compiler-created
            # callback. Report a candidate for review, never a proven loss.
            gaps.append(dict(source=path, line=line, name=name, type=kind, dimensions=dims))
    return dict(records=counts, byType=properties, dataTableWriters=tables, types=classes,
                risks=risks, inventoryPresent=bool(classes), comparedTrees=len(trees or {}),
                incompleteSources=failures, globalsWithoutDirectReportRow=gaps)


def inspect(report):
    text = report.read_text("utf-8-sig")
    if report.suffix.lower() == ".json":
        data = json.loads(text)
        if "coverage" not in data:
            raise ValueError("Missing coverage, inspect the analysis errors before interpreting counts")
        return summarize(data["coverage"], data.get("syntaxTrees"))
    return summarize(line.split("\t") for line in text.splitlines())


if __name__ == "__main__":
    cli = ArgumentParser(description=__doc__)
    cli.add_argument("report", type=Path)
    args = cli.parse_args()
    print(json.dumps(inspect(args.report), ensure_ascii=False, indent=2))
