"""Run every offline regression from the source directory."""
import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from time import perf_counter

BASE = Path(__file__).resolve().parent


def discover():
    for source in BASE.rglob("*.py"):
        if any(part in {"build", "dist", ".venv"} for part in source.relative_to(BASE).parts):
            continue
        size = len(source.read_text("utf-8-sig").splitlines())
        if size >= 1500:
            raise ValueError(f"{source.name} reached {size} lines. Split it before release.")
    suites = []
    for ext in ("py", "mjs"):
        group = sorted((BASE / "tests").glob(f"test-*.{ext}"))
        if not group:
            raise ValueError(f"No .{ext} suites found")
        suites.extend(group)
    return suites


def command(suite):
    runner = [sys.executable, "-B"] if suite.suffix == ".py" else ["node"]
    return [*runner, str(suite)]


def run(suite, env, logs):
    started = perf_counter()
    # Test fixtures use the same project files for input. Keep all scratch
    # files local to a suite, including temporary files made by child tools.
    with tempfile.TemporaryDirectory(prefix="ums-") as work:
        child = dict(env, TMP=work, TEMP=work, TMPDIR=work)
        result = subprocess.run(command(suite), cwd=BASE, env=child,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    seconds = round(perf_counter() - started, 3)
    if logs:
        (logs / (suite.name + ".log")).write_bytes(result.stdout)
    return dict(name=suite.name, seconds=seconds, code=result.returncode), result.stdout


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--jobs", type=int, choices=(1, 2, 3), default=1)
    cli.add_argument("--out", type=Path, help="New directory for suite logs and summary.json")
    cli.add_argument("--previous", type=Path, help="Previous summary.json for scheduling only")
    args = cli.parse_args()
    start = perf_counter()
    suites = discover()
    if args.previous:
        previous = json.loads(args.previous.read_text("utf-8"))
        seconds = {row["name"]: row["seconds"] for row in previous["suites"]}
        suites.sort(key=lambda suite: -seconds.get(suite.name, 0))
    elif args.jobs > 1:
        suites.sort(key=lambda suite: -suite.stat().st_size)
    if args.out:
        args.out.mkdir(parents=True, exist_ok=False)
    env = os.environ.copy()
    env["PYTHONPATH"] = os.pathsep.join(filter(None, (str(BASE), env.get("PYTHONPATH"))))
    env.pop("PYTHONOPTIMIZE", None)  # Assertions are part of the regression checks.
    if args.jobs == 1 and not args.out:
        for suite in suites:
            subprocess.run(command(suite), cwd=BASE, env=env, check=True)
        return
    rows = []
    # Each script keeps its own interpreter. Group output by suite even
    # when several finish at once and run the whole batch after a failure.
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        tasks = [pool.submit(run, suite, env, args.out) for suite in suites]
        for task in as_completed(tasks):
            row, output = task.result()
            rows.append(row)
            if args.out:
                print(len(rows), "/", len(suites), row["name"], row["code"], row["seconds"], flush=True)
            if not args.out or row["code"]:
                sys.stdout.buffer.write(output)
                sys.stdout.buffer.flush()
    elapsed = round(perf_counter() - start, 2)
    if args.out:
        summary = dict(jobs=args.jobs, wallSeconds=elapsed, suites=sorted(rows, key=lambda x: x["name"]))
        (args.out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    failed = [row["name"] for row in rows if row["code"]]
    print(f"{len(rows)} suites in {elapsed}s, {len(failed)} failed")
    if failed:
        raise SystemExit("Failed suites: " + ", ".join(sorted(failed)))


if __name__ == "__main__":
    main()
