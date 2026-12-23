"""Inventory generated continuation functions in a packed, local test revision."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys
import tempfile

sys.path.insert(0,str(Path(__file__).resolve().parents[1] / "src"))
from map_io.archive import stage_map
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key


def dialog_callbacks(rows):
    callbacks=set()
    for line in rows:
        kind, *fields = line.split("\t")
        prefix={"DialogLifetime":"UMSX_Retire", "ChildRebind":"UMSX_Child"}.get(kind)
        if not prefix:
            continue
        if len(fields)<2 or fields[0] != ("Control" if kind=="ChildRebind" else "Dialog"):
            raise ValueError(f"Malformed {kind} report")
        name=prefix+binding_key(fields[1],fields[0])
        if name in callbacks:
            raise ValueError(f"Duplicate dialog binding {name}")
        callbacks.add(name)
    return callbacks


def verify_dialogs(stream, ends, callbacks):
    # A different callback, comment, prototype, string or duplicate body must
    # never satisfy a report row. Require a call from the generated prepare pass.
    bodies=Counter()
    calls=Counter()
    prepare_end=-1
    for i, t in enumerate(stream[:-3]):
        if i and t.text=="UMS_AutoPrepareFields" and stream[i-1].text=="void" and stream[i+1].text=="(":
            brace=ends[i+1]+1
            if stream[brace].text=="{":
                prepare_end=ends[brace]
        if t.text not in callbacks or stream[i+1].text!="(" or stream[i+2].text!=")":
            continue
        if i and stream[i-1].text=="void" and stream[i+3].text=="{":
            if ends[i+3]==i+4:
                raise ValueError(f"Empty dialog callback {t.text}")
            bodies[t.text]+=1
        elif i<prepare_end and stream[i+3].text==";" and stream[i-1].text!="void":
            calls[t.text]+=1
    for name in sorted(callbacks):
        if bodies[name]!=1 or calls[name]!=1:
            raise ValueError(f"Dialog binding {name} has {bodies[name]} definitions and {calls[name]} prepare calls")


def verify(script, callbacks=()):
    stream = list(tokens(script))
    ends = pairs(stream)
    if callbacks:
        verify_dialogs(stream, ends, callbacks)
    workers = set()
    for i, t in enumerate(stream[:-4]):
        if not (t.text == "bool" and stream[i+1].text.startswith("UMSW_Run")
                and stream[i+2].text == "("):
            continue
        brace = ends[i+2]+1
        if stream[brace].text != "{":
            continue
        name = stream[i+1].text
        if name in workers:
            raise ValueError(f"Duplicate worker {name}")
        try:
            verify_worker(script[t.start:stream[ends[brace]].end])
        except ValueError as exc:
            raise ValueError(f"{name}, line {t.line}: {exc}") from exc
        workers.add(name)
    return workers


def inspect(archive, tsv):
    rows=tsv.read_text(encoding="utf-8-sig").splitlines()
    callbacks=dialog_callbacks(rows)
    counts = Counter(line.partition("\t")[0] for line in rows)
    with tempfile.TemporaryDirectory() as work:
        root = Path(work) / "components"
        stage_map(archive,root)
        workers = verify((root / "MapScript.galaxy").read_text(encoding="utf-8-sig"), callbacks)
    if len(workers) < counts["ResumableWait"] + counts["CustomWait"]:
        raise ValueError("Missing compiled callbacks")
    return dict(workers=len(workers), dialogCallbacks=len(callbacks), **{key:counts[key] for key in
        ("GalaxyCall","ResumableWait","CustomWait","PrivateCallback","Blocked","Unsupported","Partial")})


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("archive", type=Path)
    cli.add_argument("report", type=Path)
    args = cli.parse_args()
    print(json.dumps(inspect(args.archive,args.report)))
