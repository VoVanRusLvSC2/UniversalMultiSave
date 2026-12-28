"""Keep private recovery data outside the directory shared with players."""
from pathlib import Path
import os
from .native import map_core

from .undo import digest


def storage():
    return Path(os.getenv("LOCALAPPDATA") or Path.home()) / "UniversalMultiSave"


def records(game):
    return storage() / "builds" / digest(game)


def recovery(game):
    return Path(map_core().recovery_path(game, storage()))


def store_file(source, destination):
    map_core().store_file(source, destination)


def publish(game, target, backup, report):
    return Path(map_core().publish_map(game, target, backup, report, storage()))
