"""Keep private recovery data outside the directory shared with players."""
from pathlib import Path
import os
from .native import map_core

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
    map_core().store_file(source, destination)


def publish(game, target, backup, report):
    return Path(map_core().publish_map(game, target, backup, report, storage()))
