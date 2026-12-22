"""Run every offline regression from the source directory."""
from pathlib import Path
import subprocess
import sys

base = Path(__file__).resolve().parent
for source in base.rglob("*.py"):
    if any(part in {"build","dist",".venv"} for part in source.relative_to(base).parts):
        continue
    size = len(source.read_text("utf-8-sig").splitlines())
    if size >= 1500:
        raise ValueError(f"{source.name} reached {size} lines. Split it before release.")
subprocess.run([sys.executable, "-B", "test-tree.py"], cwd=base, check=True)
subprocess.run([sys.executable, "-B", "test-bind.py"], cwd=base, check=True)
for suite in sorted(base.glob("test-*.mjs")):
    subprocess.run(["node", suite.name], cwd=base, check=True)
