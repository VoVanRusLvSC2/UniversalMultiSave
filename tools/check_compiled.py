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


def verify(script):
    stream = list(tokens(script))
    ends = pairs(stream)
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
    counts = Counter(line.partition("\t")[0] for line in
                     tsv.read_text(encoding="utf-8-sig").splitlines())
    with tempfile.TemporaryDirectory() as work:
        root = Path(work) / "components"
        stage_map(archive,root)
        workers = verify((root / "MapScript.galaxy").read_text(encoding="utf-8-sig"))
    if len(workers) < counts["ResumableWait"] + counts["CustomWait"]:
        raise ValueError("Missing compiled callbacks")
    return dict(workers=len(workers), **{key:counts[key] for key in
        ("GalaxyCall","ResumableWait","CustomWait","PrivateCallback","Blocked","Unsupported","Partial")})


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("archive", type=Path)
    cli.add_argument("report", type=Path)
    args = cli.parse_args()
    print(json.dumps(inspect(args.archive,args.report)))
