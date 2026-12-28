"""Shared native archive validation for the wizard and the compiler."""
from ums_scenario.native import map_core
from ums_scenario.pack import ADAPTER


def stage_map(source, folder):
    map_core().stage_map(source, folder, ADAPTER)


def has_runtime(path):
    return map_core().has_runtime(path, ADAPTER)
