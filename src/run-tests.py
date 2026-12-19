"""Run every offline regression from the source directory."""
from pathlib import Path
import subprocess
import sys

base = Path(__file__).resolve().parent
subprocess.run([sys.executable, "-B", "test-bind.py"], cwd=base, check=True)
for suite in sorted(base.glob("test-*.mjs")):
    subprocess.run(["node", suite.name], cwd=base, check=True)
