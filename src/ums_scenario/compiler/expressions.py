"""Project standalone expression queries onto native helper signatures."""
from ..native import core


def first_result(line, helpers, temp, local_indices=()):
    kinds = {name: data[0] for name, data in helpers.items()}
    return core.first_result(line, kinds, temp, set(local_indices))
