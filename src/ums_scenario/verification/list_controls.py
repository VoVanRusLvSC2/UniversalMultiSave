"""Check original list publication and replay against packed Galaxy tokens."""
from ..native import core


def verify_rows(words, rows, fields, children=()):
    core.verify_list_rows(words, rows, set(fields), set(children))
