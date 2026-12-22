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
import os
env = os.environ.copy()
env["PYTHONPATH"] = os.pathsep.join(filter(None,(str(base),env.get("PYTHONPATH"))))
for ext, command in (("py",[sys.executable,"-B"]),("mjs",["node"])):
    for suite in sorted((base/"tests").glob(f"test-*.{ext}")):
        subprocess.run([*command,str(suite)], cwd=base, env=env, check=True)
