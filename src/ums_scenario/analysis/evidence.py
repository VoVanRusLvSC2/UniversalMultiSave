"""Bind a local UMS report to the script inputs used by the editor."""
import hashlib
import json
from pathlib import Path


def snapshot(folder):
    from scenario_bind import local_sources

    folder = Path(folder)
    scripts, external = local_sources(folder)
    files = set(scripts)
    for name in ("Triggers", "DocumentInfo", "BankList.xml"):
        if (folder / name).is_file():
            files.add(folder / name)
    return {
        "files": {p.relative_to(folder).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
                  for p in sorted(files)},
        "externalIncludes": external,
    }


def record(folder, role):
    return "ScriptSnapshot\t" + role + "\t" + json.dumps(snapshot(folder), sort_keys=True) + "\n"


def verify(folder, report, role):
    prefix = "ScriptSnapshot\t" + role + "\t"
    rows = [line[len(prefix):] for line in Path(report).read_text("utf-8-sig").splitlines()
            if line.startswith(prefix)]
    if len(rows) != 1:
        raise ValueError(f"Expected one {role} snapshot. Rebuild the map and report together.")
    expected = json.loads(rows[0])
    actual = snapshot(folder)
    changed = [p for p in sorted(expected["files"].keys() | actual["files"].keys())
               if expected["files"].get(p) != actual["files"].get(p)]
    if expected["externalIncludes"] != actual["externalIncludes"]:
        changed.append("external include list")
    if changed:
        raise ValueError("Script inputs changed. Rebuild before testing: " + ", ".join(changed))
    return actual
