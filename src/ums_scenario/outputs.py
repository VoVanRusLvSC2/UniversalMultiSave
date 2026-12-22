"""Keep private recovery data outside the directory shared with players."""
from pathlib import Path
import os
import shutil
import tempfile

from .undo import digest, undo_path


def storage():
    return Path(os.getenv("LOCALAPPDATA") or Path.home()) / "UniversalMultiSave"


def records(game):
    return storage() / "builds" / digest(game)


def recovery(game):
    if game.is_file():
        cached = records(game) / "recovery.zip"
        if cached.is_file():
            return cached
    return undo_path(game)


def store_file(source, destination):
    destination.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as temp:
        copy = Path(temp) / destination.name
        shutil.copyfile(source, copy)
        copy.replace(destination)


def publish(game, target, backup, report):
    # The digest also finds the backup after a rename. Never put private
    # scripts inside the MPQ or replace a different existing map.
    cache = records(game)
    if backup.is_file():
        store_file(backup, cache / "recovery.zip")
    if report.is_file():
        store_file(report, cache / "report.tsv")
    candidate = target
    number = 1
    while candidate.exists():
        if candidate.is_file() and not candidate.is_symlink() and digest(candidate) == cache.name:
            return candidate
        number += 1
        candidate = target.with_name(f"{target.stem}_{number}.SC2Map")
    game.rename(candidate)
    return candidate
