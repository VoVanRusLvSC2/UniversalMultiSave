"""Check forwarded references against the same codec as the field emitter."""
from ..native import core


def verify_arguments(stream, ends, rows):
    rows = list(rows)
    if any(row.startswith("RegionArgument49\t") or
           (row.startswith("Supported\tregion\t") and "\tStartup argument via " in row)
           for row in rows):
        core.verify_region_arguments([t.text for t in stream], rows)
