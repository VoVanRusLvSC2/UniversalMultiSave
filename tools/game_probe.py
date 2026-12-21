"""Run a trusted probe map via Game Toolkit's Galaxy bridge and stock SC2Switcher.

Windows only. Requires pywin32 and SC2_GAME_TOOLKIT_HOME. This is a windowed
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


def run(args):
    import win32job
    import win32process
    home = Path(os.environ["SC2_GAME_TOOLKIT_HOME"]).resolve(strict=True)
    sys.path.insert(0, str(home / "app"))
    from prepare import prepare_map

    output = args.output.resolve()
    bank = args.bank.resolve()
    if bank.exists() or bank.suffix.lower() != ".sc2bank":
        raise ValueError("Provide a new, dedicated .SC2Bank path")
    switcher = args.install / "Support64" / "SC2Switcher_x64.exe"
    source = args.map.resolve(strict=True)
    before = hashlib.sha256(source.read_bytes()).digest()
    output.mkdir(parents=True, exist_ok=False)
    info = prepare_map(source, output, secrets.token_hex(16), home / "tools/mpqcli/mpqcli.exe")
    if not info["sourceUnchanged"] or before != hashlib.sha256(source.read_bytes()).digest():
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
    start = time.monotonic()
    report = {"backend": "windowed", "source": before.hex(), "status": "incomplete", "sections": []}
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
        while time.monotonic() - start < args.timeout:
            if bank.is_file():
                try:
                    data = bank.read_bytes()
                    tree = ET.fromstring(data)
                except (OSError, ET.ParseError):
                    time.sleep(0.25)
                    continue
                names = [s.get("name") for s in tree.findall("Section")]
                if names != report["sections"]:
                    report["sections"] = names
                    (output / "evidence.SC2Bank").write_bytes(data)
                    print(names, flush=True)
                if args.finish in names:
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
    cli.add_argument("--finish", default="Final")
    cli.add_argument("--install", type=Path, default=Path(os.environ["ProgramFiles(x86)"]) / "StarCraft II")
    cli.add_argument("--timeout", type=int, default=360)
    run(cli.parse_args())
