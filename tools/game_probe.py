"""Run a trusted probe map via Game Toolkit's Galaxy bridge and stock SC2Switcher.

Windows only. Requires pywin32 and either a pre-instrumented map or SC2_GAME_TOOLKIT_HOME. This is a windowed
test, separate from game.attach. A map-authored bank is the completion signal.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import time
import xml.etree.ElementTree as ET


def script_failure(directory, prior):
    """Report only a new script-load failure from an isolated test session."""
    for path in directory.glob("*ScriptError*.txt"):
        if path in prior:
            continue
        try:
            with path.open(encoding="utf-8-sig", errors="replace") as stream:
                for line in stream:
                    if line.startswith("Script load failed:"):
                        return line.strip()[:500]
        except OSError:
            continue
    return None


def graphics_failure(directory, prior, staged):
    """Match only the current probe, even if a separate client starts concurrently."""
    for path in directory.glob("*Graphics.txt"):
        if path in prior:
            continue
        try:
            with path.open(encoding="utf-8-sig", errors="replace") as stream:
                own = False
                adapter = ""
                for line in stream:
                    if "<Parameters>" in line:
                        own = str(staged).casefold() in line.casefold()
                    if own and "Attempting CreateDevice" in line:
                        adapter = line.strip()[:250]
                    if own and "CreateDevice failed:" in line:
                        return (adapter + " " + line.strip()).strip()
        except OSError:
            continue
    return None


def verify_opening(tree):
    """Check the scripted slot-1 rollback protocol, independent of SC2 startup."""
    stages = {}
    for section in tree.findall("Section"):
        name = section.get("name")
        if name in stages:
            raise ValueError(f"Duplicate evidence section {name}")
        stages[name] = {k.get("name"): next(iter(k[0].attrib.values()))
                        for k in section.findall("Key")}
    for name in ("Before", "Saved", "Restored", "Final"):
        values = stages.get(name, {})
        if values.get("error") != "":
            raise ValueError(f"{name} error: {values.get('error', 'missing evidence')}")
        ids = {values[key] for key in ("stage","slot") if key in values}
        if name != "Before" and ids != {"1"}:
            raise ValueError(f"{name} did not reach slot 1")
    times = [float(stages[name]["mission"]) for name in ("Before", "Saved", "Restored", "Final")]
    if not 0 < times[0] == times[1] == times[2] < times[3]:
        raise ValueError(f"Mission clock did not roll back and advance: {times}")
    if "Advanced" in stages:
        after = stages["Advanced"]
        if after.get("error") != "" or not float(after["mission"]) > times[1]:
            raise ValueError("Mission did not progress between save and load")
    return times


def stage_probe(source, output, bank, instrumented=False):
    """Use only a dedicated, literal bank in an already instrumented QA copy."""
    if not instrumented:
        home = Path(os.environ["SC2_GAME_TOOLKIT_HOME"]).resolve(strict=True)
        sys.path.insert(0, str(home / "app"))
        from prepare import prepare_map
        info = prepare_map(source, output, secrets.token_hex(16), home / "tools/mpqcli/mpqcli.exe")
        return info["sourceUnchanged"]

    import io
    import mpyq
    from ums_scenario.parser.lexer import tokens
    if not bank.stem.startswith("Probe") or not bank.stem.isascii() or not bank.stem.isalnum():
        raise ValueError("Instrumented QA needs a dedicated Probe bank")
    data = source.read_bytes()
    archive = mpyq.MPQArchive(io.BytesIO(data), listfile=False)
    script = archive.read_file("MapScript.galaxy")
    if not script:
        raise ValueError("Missing probe script")
    window = []
    for token in tokens(script.decode("utf-8-sig")):
        window.append(token.text)
        if len(window) > 6:
            window.pop(0)
        if window == ["BankLoad", "(", json.dumps(bank.stem), ",", "1", ")"]:
            break
    else:
        raise ValueError("Probe slot 1 bank does not match the requested evidence file")
    target = output / "GameTest.SC2Map"
    with target.open("xb") as file:
        file.write(data)
    return target.read_bytes() == data


def run(args):
    import win32job
    import win32process

    output = args.output.resolve()
    bank = args.bank.resolve()
    if bank.exists() or bank.suffix.lower() != ".sc2bank":
        raise ValueError("Provide a new, dedicated .SC2Bank path")
    switcher = args.install / "Support64" / "SC2Switcher_x64.exe"
    source = args.map.resolve(strict=True)
    before = hashlib.sha256(source.read_bytes()).digest()
    output.mkdir(parents=True, exist_ok=False)
    unchanged = stage_probe(source, output, bank, args.instrumented)
    if not unchanged or before != hashlib.sha256(source.read_bytes()).digest():
        raise RuntimeError("Source changed during preparation")
    command = [str(switcher), "-run", str(output / "GameTest.SC2Map"),
               "-displaymode", "0", "-windowwidth", "1280", "-windowheight", "720", "-preload", "1"]
    job = win32job.CreateJobObject(None, "UMSProbe" + secrets.token_hex(12))
    limit = win32job.JobObjectExtendedLimitInformation
    settings = win32job.QueryInformationJobObject(job, limit)
    settings["BasicLimitInformation"]["LimitFlags"] |= win32job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
    win32job.SetInformationJobObject(job, limit, settings)
    si = win32process.STARTUPINFO()
    si.dwFlags = 1
    si.wShowWindow = 0
    logs = getattr(args, "isolated_logs", None)
    prior = set(logs.glob("*ScriptError*.txt")) if logs else set()
    prior_graphics = set(logs.glob("*Graphics.txt")) if logs else set()
    start = time.monotonic()
    report = {"backend": "windowed", "instrumented": args.instrumented, "source": before.hex(), "status": "incomplete", "sections": []}
    try:
        process, thread, _, _ = win32process.CreateProcess(
            str(switcher), subprocess.list2cmdline(command), None, None, False,
            4, None, str(switcher.parent), si)
        try:
            win32job.AssignProcessToJobObject(job, process)
        except Exception:
            win32process.TerminateProcess(process, 1)
            raise
        win32process.ResumeThread(thread)
        previous = None
        while time.monotonic() - start < args.timeout:
            if logs and previous is None:
                # A crash reporter can keep the Windows job alive after the game exits.
                failure = graphics_failure(logs, prior_graphics, output / "GameTest.SC2Map")
                if failure:
                    report.update(status="graphics_device_failed", error=failure)
                    raise RuntimeError(failure)
                failure = script_failure(logs, prior)
                if failure:
                    report.update(status="script_load_failed", error=failure)
                    raise RuntimeError(failure)
            if bank.is_file():
                try:
                    data = bank.read_bytes()
                    tree = ET.fromstring(data)
                except (OSError, ET.ParseError):
                    time.sleep(0.25)
                    continue
                names = [s.get("name") for s in tree.findall("Section")]
                if previous != data:
                    (output / "evidence.SC2Bank").write_bytes(data)
                    previous = data
                if names != report["sections"]:
                    report["sections"] = names
                    print(names, flush=True)
                if args.finish in names:
                    if args.verify_opening:
                        report["clock"] = verify_opening(tree)
                    report["status"] = "completed"
                    return
            if not win32job.QueryInformationJobObject(job, 1)["ActiveProcesses"]:
                raise RuntimeError("SC2 exited before the final probe section")
            time.sleep(1)
        raise TimeoutError("Probe timeout. Check the game log and evidence bank")
    finally:
        job.Close()
        report["seconds"] = round(time.monotonic() - start, 2)
        (output / "result.json").write_text(json.dumps(report, indent=2), encoding="utf-8")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("map", type=Path)
    cli.add_argument("output", type=Path)
    cli.add_argument("bank", type=Path)
    cli.add_argument("--instrumented", action="store_true",
                     help="Stage a trusted, already instrumented QA map without the toolkit bridge (requires src on PYTHONPATH)")
    cli.add_argument("--finish", default="Final")
    cli.add_argument("--install", type=Path, default=Path(os.environ["ProgramFiles(x86)"]) / "StarCraft II")
    cli.add_argument("--isolated-logs", type=Path,
                     help="Watch new script and graphics failures in an exclusive SC2 GameLogs directory")
    cli.add_argument("--timeout", type=int, default=360)
    cli.add_argument("--verify-opening", action="store_true", help="Require a successful slot-1 rollback and clock advance")
    run(cli.parse_args())
